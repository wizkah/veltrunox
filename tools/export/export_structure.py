"""Exports one fold of the structure model (all-in-one) to ONNX, for a recording of any
length: from the spectrograms of the four stems, [1, 4, frames, 81], to the logits of beat,
downbeat, section boundary and section label. Also writes `model.json` with the thresholds
the folds were published with, and compares the graph with PyTorch.

    export_structure.py CHECKPOINT_DIRECTORY FOLD OUTPUT_DIRECTORY

Both directories lie below the working directory. CHECKPOINT_DIRECTORY holds the eight
published checkpoints; FOLD is 0 to 7. The graph is the same for every fold; package each
with `package.py` and its own checkpoint.
"""
import json
import sys
import warnings

import numpy
import onnx
import onnxruntime
import torch
from allin1_infer.models import dinat, loaders, neighborhood_attention
from work_paths import in_working_directory

# Values up to this size stay in the graph, as ONNX Runtime needs them to infer the shapes.
SMALL = 4096
OUTPUTS = ("beat", "downbeat", "section", "function")


def neighbours(length, kernel_size, dilation, device):
    """As in neighborhood_attention, without its cache and its check on the length, both of
    which need the length to be a plain number."""
    i = torch.arange(length)
    own, residue = i // dilation, i % dilation
    of_class = (length - residue + dilation - 1) // dilation
    start = (own - (kernel_size - 1) // 2).clamp(min=0)
    start = torch.minimum(start, of_class - kernel_size)
    found = start[:, None] + torch.arange(kernel_size)[None, :]
    return found * dilation + residue[:, None], found - own[:, None] + (kernel_size - 1)


def padded_along_time(layer, hidden, frames):
    """Padding to the window without asking whether it is needed; the layer then cuts the
    result back to the frames."""
    values = (0, 0, 0, torch.sym_max(layer.window_size - frames, 0))
    return torch.nn.functional.pad(hidden, values), values


def padded_instruments(layer, hidden, height, width):
    bottom = max(layer.window_size - height, 0)
    values = (0, 0, 0, torch.sym_max(layer.window_size - width, 0), 0, bottom)
    return torch.nn.functional.pad(hidden, values), values


def cut_forward(self, hidden_states, output_attentions=None):
    """The layer's forward with the cut after attention always made, since whether there was
    padding cannot be asked of a length that is not known."""
    is_2d = hidden_states.dim() > 3
    shape = hidden_states.shape
    shortcut = hidden_states
    hidden = self.layernorm_before(hidden_states)
    if is_2d:
        hidden, _ = self.maybe_pad(hidden, shape[1], shape[2])
    else:
        hidden, _ = self.maybe_pad(hidden, shape[1])
    results = []
    for attention in (self.attention, self.attention2):
        if attention is None:
            continue
        output = attention(hidden)[0]
        output = output[:, : shape[1], : shape[2]] if is_2d else output[:, : shape[1]]
        results.append(shortcut + self.drop_path(output))
    if self.double_attention:
        joined = torch.cat(results, dim=-1)
        shortcut = torch.stack(results).sum(dim=0) / 2.0
    else:
        joined = shortcut = results[-1]
    output = self.output(self.intermediate(self.layernorm_after(joined)))
    return (shortcut + self.drop_path(output),)


class Logits(torch.nn.Module):
    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(self, spectrogram):
        out = self.model(spectrogram)
        return out.logits_beat, out.logits_downbeat, out.logits_section, out.logits_function


def checkpoint_of(directory, fold):
    return directory / loaders.NAME_TO_FILE[f"harmonix-fold{fold}"]


def main(checkpoints, fold, output):
    warnings.filterwarnings("ignore")
    checkpoints, output = in_working_directory(checkpoints), in_working_directory(output)
    output.mkdir(parents=True, exist_ok=True)
    models = [
        loaders._build_model_from_checkpoint(str(checkpoint_of(checkpoints, number)), "cpu")
        for number in range(8)
    ]
    thresholds = [model.cfg.best_threshold_downbeat for model in models]
    settings = {"threshold_downbeat": sum(thresholds) / len(thresholds)}
    (output / "model.json").write_text(json.dumps(settings))

    core = Logits(models[int(fold)]).eval()
    torch.manual_seed(0)
    spectrogram = torch.rand(1, 4, 3_000, 81)
    # What the unchanged code gives; the replacements below are for the export only.
    with torch.inference_mode():
        wanted = [o.numpy() for o in core(spectrogram)]
    neighborhood_attention._na1d_indices = neighbours
    dinat.DinatLayer1d.maybe_pad = padded_along_time
    dinat.DinatLayer2d.maybe_pad = padded_instruments
    dinat._DinatLayerNd.forward = cut_forward

    target = output / "graph.onnx"
    torch.onnx.export(
        core,
        (torch.rand(1, 4, 18_000, 81),),
        target,
        dynamo=True,
        dynamic_shapes=({2: torch.export.Dim("frames", min=2, max=100_000)},),
        input_names=["spectrogram"],
        output_names=list(OUTPUTS),
        external_data=True,
    )
    exported = onnx.load(target)
    (output / "graph.onnx.data").unlink()
    onnx.save_model(
        exported,
        target,
        save_as_external_data=True,
        location="graph.onnx.data",
        size_threshold=SMALL,
    )
    session = onnxruntime.InferenceSession(target, providers=["CPUExecutionProvider"])
    found = session.run(None, {"spectrogram": spectrogram.numpy()})
    largest = max(float(numpy.abs(a - b).max()) for a, b in zip(wanted, found))
    print(f"RESULT fold {fold}: largest difference {largest:.2e}, {settings}")


if __name__ == "__main__":
    main(*sys.argv[1:])
