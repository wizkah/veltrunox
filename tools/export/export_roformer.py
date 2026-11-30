"""Exports a RoFormer model (BS-RoFormer or Mel-Band RoFormer) to ONNX: the network between
the transforms, which the analyzer computes itself, for one chunk of fixed length. Writes
the graph and `model.json`, what the analyzer needs to know about the model, and compares
the graph with PyTorch.

    export_roformer.py CHECKPOINT_DIRECTORY OUTPUT_DIRECTORY

Both lie below the working directory. CHECKPOINT_DIRECTORY holds `model.ckpt` and
`config.yaml`. The checkpoint is read as weights only.
"""
import json
import sys
import time
import warnings
from pathlib import Path

import numpy
import onnx
import onnxruntime
import torch
from einops import pack, rearrange, unpack
from work_paths import in_working_directory

# The model code and how the analysis builds a network from a configuration.
sys.path.append(str(Path(__file__).resolve().parents[1] / "analysis"))
import roformer as program  # noqa: E402

# Values up to this size stay in the graph, as ONNX Runtime needs them to infer the shapes.
SMALL = 4096


class Masks(torch.nn.Module):
    """The forward of the network between its stft and istft: the spectrum of a chunk,
    [batch, frequencies * channels, frames, 2], to one mask per stem of the same shape."""

    def __init__(self, network, mel):
        super().__init__()
        self.network = network
        self.mel = mel

    def forward(self, spectrum):
        net = self.network
        x = spectrum[:, net.freq_indices] if self.mel else spectrum
        x = net.band_split(rearrange(x, "b f t c -> b t (f c)"))
        time_residual = frequency_residual = None
        for over_time, over_frequency in net.layers:
            x = rearrange(x, "b t f d -> b f t d")
            x, shape = pack([x], "* t d")
            if self.mel:
                x = over_time(x)
            else:
                x, found = over_time(x, value_residual=time_residual)
                time_residual = found if time_residual is None else time_residual
            (x,) = unpack(x, shape, "* t d")
            x = rearrange(x, "b f t d -> b t f d")
            x, shape = pack([x], "* f d")
            if self.mel:
                x = over_frequency(x)
            else:
                x, found = over_frequency(x, value_residual=frequency_residual)
                frequency_residual = found if frequency_residual is None else frequency_residual
            (x,) = unpack(x, shape, "* f d")
        if not self.mel:
            x = net.final_norm(x)
        masks = torch.stack([estimate(x) for estimate in net.mask_estimators], dim=1)
        masks = rearrange(masks, "b n t (f c) -> b n f t c", c=2)
        if not self.mel:
            return masks
        # Frequencies that several bands cover get the mean of their masks.
        batch, stems, _, frames, parts = masks.shape
        index = net.freq_indices[None, None, :, None, None].expand(masks.shape)
        summed = torch.zeros(batch, stems, spectrum.shape[1], frames, parts)
        summed = summed.scatter_add(2, index, masks)
        bands = net.num_bands_per_freq.repeat_interleave(net.audio_channels)
        return summed / bands.clamp(min=1e-8)[None, None, :, None, None]


def settings_of(config, network, names, checkpoint):
    """What the analyzer needs to know, with the chunk length the analysis always used."""
    model = config["model"]
    hop = model["stft_hop_length"]
    large = checkpoint.stat().st_size > program.LARGE_MODEL_BYTES
    longest = program.LONGEST_CHUNK_OF_A_LARGE_MODEL if large else program.LONGEST_CHUNK
    assert not model.get("stft_normalized", False), "normalised transforms are not supported"
    assert model["stereo"], "only stereo models are supported"
    return {
        "stems": names,
        "chunk": min(config["audio"]["chunk_size"], longest) // hop * hop,
        "n_fft": model["stft_n_fft"],
        "hop": hop,
        "window": model["stft_win_length"],
        # The network clears the lowest frequency of its stems.
        "zero_dc": "num_bands" not in model and bool(getattr(network, "zero_dc", False)),
    }


def main(directory, output):
    warnings.filterwarnings("ignore")
    directory, output = in_working_directory(directory), in_working_directory(output)
    output.mkdir(parents=True, exist_ok=True)

    network, names, config = program.load(directory)
    mel = "num_bands" in config["model"]
    settings = settings_of(config, network, names, directory / "model.ckpt")
    core = Masks(network, mel).eval()

    torch.manual_seed(0)
    audio = 0.1 * torch.randn(2, settings["chunk"])
    transformed = torch.stft(
        audio,
        n_fft=settings["n_fft"],
        hop_length=settings["hop"],
        win_length=settings["window"],
        window=torch.hann_window(settings["window"]),
        return_complex=True,
    )
    real = torch.view_as_real(transformed)[None]
    spectrum = rearrange(real, "b s f t c -> b (f s) t c").contiguous()
    with torch.no_grad():
        wanted = core(spectrum).numpy()

    target = output / "graph.onnx"
    started = time.time()
    torch.onnx.export(
        core,
        (spectrum,),
        target,
        dynamo=True,
        input_names=["spectrum"],
        output_names=["masks"],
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
    del exported, core, network
    print(f"RESULT exported in {time.time() - started:.0f} s")
    (output / "model.json").write_text(json.dumps(settings))
    print(f"RESULT {settings}, masks {list(wanted.shape)}")

    options = onnxruntime.SessionOptions()
    options.enable_cpu_mem_arena = False
    session = onnxruntime.InferenceSession(target, options, providers=["CPUExecutionProvider"])
    found = session.run(None, {"spectrum": spectrum.numpy()})[0]
    error = float(numpy.sqrt(numpy.mean((wanted - found) ** 2)))
    level = float(numpy.sqrt(numpy.mean(wanted**2)))
    print(f"RESULT masks {20 * numpy.log10(level / (error + 1e-30)):.1f} dB below PyTorch")


if __name__ == "__main__":
    main(*sys.argv[1:])
