"""Turns an exported graph into what can be shipped without weights:

    graph.onnx      the network; its large values lie in weights.bin, which is not shipped
    constants.bin   values that are computed, not learned (position tables)
    recipe.json     how to build weights.bin from constants.bin and the original file

The original file is a zip archive; the recipe names its entries, so the program that
assembles needs to read no pickle and runs nothing from the file.

    package.py WEIGHTS GRAPH.onnx OUTPUT_DIRECTORY

All three lie below the working directory. WEIGHTS is a Demucs file (`.th`) or a RoFormer
checkpoint (`.ckpt`) or a fold of the structure model (`.pth`).
"""
import hashlib
import json
import sys
import zipfile
from fractions import Fraction

import numpy
import onnx
import torch
from onnx import numpy_helper
from work_paths import in_working_directory

# Values up to this size stay in the graph.
SMALL = 4096


def without_traces(model):
    """The exporter notes where each node came from, with the paths of the machine it ran
    on: none of that is part of the network, and it is not published."""
    model.doc_string = ""
    del model.metadata_props[:]
    graphs = [model.graph, *model.functions]
    for graph in graphs:
        graph.doc_string = ""
        parts = [graph]
        for name in ("node", "value_info", "input", "output", "initializer"):
            parts.extend(getattr(graph, name, []))
        for part in parts:
            if hasattr(part, "metadata_props"):
                del part.metadata_props[:]
            if hasattr(part, "doc_string"):
                part.doc_string = ""
        assert not any(a.HasField("g") for n in graph.node for a in n.attribute), "subgraphs"


def state_of(weights):
    """The tensors of the weights file. Only what Meta's files need besides them is built;
    anything else in the file is refused rather than run."""
    if weights.suffix in (".ckpt", ".pth"):
        loaded = torch.load(weights, "cpu", weights_only=True)
        return loaded.get("state_dict", loaded)

    # Also resolves the module names the pickle refers to.
    from demucs_infer.htdemucs import HTDemucs

    needed = [
        (HTDemucs, "demucs.htdemucs.HTDemucs"),
        Fraction,
        (numpy._core.multiarray.scalar, "numpy.core.multiarray.scalar"),
        numpy.dtype,
        type(numpy.dtype("float64")),
    ]
    with torch.serialization.safe_globals(needed):
        return torch.load(weights, "cpu", weights_only=True)["state"]


def moved_axes(array, value):
    """The `[rows, columns]` whose transposition turns `value` into `array`: this is how the
    exporter reorders a table whose first axes move behind the others."""
    rows = 1
    for length in value.shape[:-1]:
        rows *= length
        matrix = value.reshape(rows, -1)
        if numpy.array_equal(matrix.T.ravel(), array.ravel()):
            return list(matrix.shape)
    return None


def learned(name, array, originals):
    """The piece of the recipe that takes `array` from the original file, if it is there."""
    if array.dtype != numpy.float32:
        return None
    name = name.removeprefix("model.").removeprefix("network.")
    # A single number says nothing about where it comes from: only its name does.
    if array.size < 2 and name not in originals:
        return None
    for other in [name] if name in originals else originals:
        source, value = originals[other]
        if value.size != array.size:
            continue
        if numpy.array_equal(value.ravel(), array.ravel()):
            return dict(source)
        transposed = moved_axes(array, value)
        if transposed:
            return {**source, "transpose": transposed}
    return None


def refuse_learned_values(model, constants, originals):
    """Nothing of the weights may be shipped, in whatever order: neither inside the graph
    nor among the constants."""
    in_order = {}
    for _, value in originals.values():
        # Tables of one repeated number, such as zeros, say nothing.
        if value.size >= 2 and value.min() != value.max():
            in_order.setdefault(value.size, []).append(numpy.sort(value.ravel()))
    inside = [t for t in model.graph.initializer if not t.external_data]
    for node in model.graph.node:
        if node.op_type == "Constant":
            inside += [a.t for a in node.attribute if a.HasField("t")]
    shipped = [(t.name, numpy_helper.to_array(t)) for t in inside]
    shipped += [("constants.bin", values) for values in constants]
    for name, array in shipped:
        if array.dtype != numpy.float32:
            continue
        assert learned(name, array, originals) is None, f"learned values shipped: {name}"
        candidates = in_order.get(array.size, [])
        if candidates:
            ordered = numpy.sort(array.ravel())
            same = any(numpy.array_equal(ordered, other) for other in candidates)
            assert not same, f"learned values shipped in another order: {name}"


def main(weights, graph, output):
    weights, graph = in_working_directory(weights), in_working_directory(graph)
    output = in_working_directory(output)
    output.mkdir(parents=True, exist_ok=True)
    state = state_of(weights)
    with zipfile.ZipFile(weights) as archive:
        entries = {
            archive.read(entry): entry for entry in archive.namelist() if "/data/" in entry
        }
    originals = {}
    for name, tensor in state.items():
        assert tensor.dtype in (torch.float16, torch.float32), (name, tensor.dtype)
        stored = tensor.contiguous().numpy().tobytes()
        source = {"entry": entries[stored]}
        # In single precision the analyzer takes the entry as it is.
        if tensor.dtype == torch.float32:
            source["single"] = True
        originals[name] = (source, tensor.float().numpy())

    model = onnx.load(graph)
    pieces, constants, offset = [], bytearray(), 0
    # Equal values are shipped once.
    shipped_at, computed = {}, []
    for initializer in model.graph.initializer:
        array = numpy_helper.to_array(initializer)
        piece = learned(initializer.name, array, originals)
        # Learned values come from the original file whatever their size. Of the others the
        # small ones stay in the graph.
        if piece is None and array.nbytes <= SMALL:
            embedded = numpy_helper.from_array(array, initializer.name)
            initializer.CopyFrom(embedded)
            continue
        if piece is None:
            values = array.tobytes()
            if values not in shipped_at:
                shipped_at[values] = len(constants)
                computed.append(array)
                constants += values
                print(f"constant {initializer.name} {array.dtype} {list(array.shape)}")
            piece = {"constant": shipped_at[values]}
        piece["bytes"] = array.nbytes
        pieces.append(piece)

        initializer.ClearField("raw_data")
        initializer.ClearField("float_data")
        del initializer.external_data[:]
        initializer.data_location = onnx.TensorProto.EXTERNAL
        for key, value in (("location", "weights.bin"), ("offset", offset), ("length", array.nbytes)):
            item = initializer.external_data.add()
            item.key, item.value = key, str(value)
        offset += array.nbytes

    refuse_learned_values(model, computed, originals)
    without_traces(model)
    shipped = model.SerializeToString()
    for trace in (b"site-packages", b"export_demucs", b"export_roformer", str(graph.parent).encode()):
        assert trace not in shipped, f"the graph still names {trace}"
    (output / "graph.onnx").write_bytes(shipped)
    (output / "constants.bin").write_bytes(bytes(constants))
    recipe = {
        "original_sha256": hashlib.sha256(weights.read_bytes()).hexdigest(),
        "pieces": pieces,
    }
    (output / "recipe.json").write_text(json.dumps(recipe, separators=(",", ":")))
    for file in ("graph.onnx", "constants.bin", "recipe.json"):
        print(f"{file:14s} {(output / file).stat().st_size / 1e6:6.2f} MB")
    print(f"weights.bin    {offset / 1e6:6.2f} MB (assembled on the user's machine)")


if __name__ == "__main__":
    main(*sys.argv[1:])
