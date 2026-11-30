"""Turns an exported graph into what can be shipped without weights:

    graph.onnx      the network; its large values lie in weights.bin, which is not shipped
    constants.bin   values that are computed, not learned (position tables)
    recipe.json     how to build weights.bin from constants.bin and the original file

The original file is a zip archive; the recipe names its entries, so the program that
assembles needs to read no pickle and runs nothing from the file.

    package.py WEIGHTS.th GRAPH.onnx OUTPUT_DIRECTORY

All three lie below the working directory.
"""
import hashlib
import json
import sys
import zipfile
from fractions import Fraction

import demucs_infer  # noqa: F401 -- resolves the module names the pickle refers to
import numpy
import onnx
import torch
from demucs_infer.htdemucs import HTDemucs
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
    needed = [
        (HTDemucs, "demucs.htdemucs.HTDemucs"),
        Fraction,
        (numpy._core.multiarray.scalar, "numpy.core.multiarray.scalar"),
        numpy.dtype,
        type(numpy.dtype("float64")),
    ]
    with torch.serialization.safe_globals(needed):
        return torch.load(weights, "cpu", weights_only=True)["state"]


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
        assert tensor.dtype == torch.float16, (name, tensor.dtype)
        stored = tensor.contiguous().numpy().tobytes()
        originals[name] = (entries[stored], tensor.float().numpy())

    model = onnx.load(graph)
    pieces, constants, offset = [], bytearray(), 0
    for initializer in model.graph.initializer:
        array = numpy_helper.to_array(initializer)
        if array.nbytes <= SMALL:
            embedded = numpy_helper.from_array(array, initializer.name)
            initializer.CopyFrom(embedded)
            continue
        name = initializer.name.removeprefix("model.")
        candidates = [name] if name in originals else originals
        piece = None
        for other in candidates:
            entry, value = originals[other]
            if value.size != array.size:
                continue
            if numpy.array_equal(value.ravel(), array.ravel()):
                piece = {"entry": entry}
            elif value.ndim == 2 and numpy.array_equal(value.T, array):
                piece = {"entry": entry, "transpose": list(value.shape)}
            if piece:
                break
        if piece is None:
            assert array.dtype == numpy.float32, (initializer.name, array.dtype)
            piece = {"constant": len(constants)}
            constants += array.tobytes()
        assert array.dtype == numpy.float32, (initializer.name, array.dtype)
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

    without_traces(model)
    shipped = model.SerializeToString()
    for trace in (b"site-packages", b"export_demucs", str(graph.parent).encode()):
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
