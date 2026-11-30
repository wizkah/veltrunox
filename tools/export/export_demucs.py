"""Exports Demucs v4 from Meta's weights to ONNX: the network between the transforms, which
the analyzer computes itself, with the inputs and outputs of Intel's OpenVINO conversion.

    export_demucs.py WEIGHTS.th OUTPUT_DIRECTORY

Both lie below the working directory.

The weights file is a Python pickle and can run code when loaded; take it from Meta only and
check it against its sum.
"""
import sys
import time

import numpy
import onnxruntime
import torch
from demucs_infer.states import load_model
from einops import rearrange
from work_paths import in_working_directory


class Core(torch.nn.Module):
    """HTDemucs.forward without the transforms, the normalisation and what follows the
    decoders: (x, xt), both normalised, to (x_out, xt_out)."""

    def __init__(self, model):
        super().__init__()
        self.model = model

    def forward(self, x, xt):
        m = self.model
        batch, _, bins, frames = x.shape
        length = xt.shape[-1]
        saved, saved_t, lengths, lengths_t = [], [], [], []
        for index, encode in enumerate(m.encoder):
            lengths.append(x.shape[-1])
            inject = None
            if index < len(m.tencoder):
                lengths_t.append(xt.shape[-1])
                branch = m.tencoder[index]
                xt = branch(xt)
                if not branch.empty:
                    saved_t.append(xt)
                else:
                    inject = xt
            x = encode(x, inject)
            if index == 0 and m.freq_emb is not None:
                positions = torch.arange(x.shape[-2], device=x.device)
                embedding = m.freq_emb(positions).t()[None, :, :, None].expand_as(x)
                x = x + m.freq_emb_scale * embedding
            saved.append(x)
        if m.crosstransformer:
            if m.bottom_channels:
                f, t = x.shape[2], x.shape[3]
                x = rearrange(x, "b c f t -> b c (f t)")
                x = m.channel_upsampler(x)
                x = rearrange(x, "b c (f t) -> b c f t", f=f)
                xt = m.channel_upsampler_t(xt)
            x, xt = m.crosstransformer(x, xt)
            if m.bottom_channels:
                x = rearrange(x, "b c f t -> b c (f t)")
                x = m.channel_downsampler(x)
                x = rearrange(x, "b c (f t) -> b c f t", f=f)
                xt = m.channel_downsampler_t(xt)
        for index, decode in enumerate(m.decoder):
            x, pre = decode(x, saved.pop(), lengths.pop())
            offset = m.depth - len(m.tdecoder)
            if index >= offset:
                branch = m.tdecoder[index - offset]
                length_t = lengths_t.pop()
                if branch.empty:
                    xt, _ = branch(pre[:, :, 0], None, length_t)
                else:
                    xt, _ = branch(xt, saved_t.pop(), length_t)
        stems = len(m.sources)
        return x.view(batch, stems, -1, bins, frames), xt.view(batch, stems, -1, length)


def normalised(values, dimensions):
    mean = values.mean(dim=dimensions, keepdim=True)
    deviation = values.std(dim=dimensions, keepdim=True)
    return (values - mean) / (1e-5 + deviation), mean, deviation


def main(weights, output):
    weights, output = in_working_directory(weights), in_working_directory(output)
    output.mkdir(parents=True, exist_ok=True)
    torch.backends.mha.set_fastpath_enabled(False)
    model = load_model(weights).eval()
    core = Core(model).eval()

    # A segment of the model, as the program feeds it.
    length = int(model.segment * model.samplerate)
    torch.manual_seed(0)
    mix = 0.2 * torch.randn(1, 2, length)
    with torch.no_grad():
        x, mean, deviation = normalised(model._magnitude(model._spec(mix)), (1, 2, 3))
        xt, mean_t, deviation_t = normalised(mix, (1, 2))
        wanted = core(x, xt)
        # Is the wrapper the model? Put its output through what HTDemucs.forward does next.
        spectra = wanted[0] * deviation[:, None] + mean[:, None]
        waves = model._ispec(model._mask(None, spectra), length)
        waves = waves + wanted[1] * deviation_t[:, None] + mean_t[:, None]
        original = model(mix)
    print(f"RESULT wrapper against HTDemucs.forward: {(waves - original).abs().max():.2e}")

    target = output / "htdemucs.onnx"
    started = time.time()
    torch.onnx.export(
        core,
        (x, xt),
        target,
        dynamo=True,
        input_names=["x", "xt"],
        output_names=["x_out", "xt_out"],
        external_data=True,
    )
    print(f"RESULT exported in {time.time() - started:.0f} s, stems {list(model.sources)}")

    options = onnxruntime.SessionOptions()
    options.enable_cpu_mem_arena = False
    session = onnxruntime.InferenceSession(target, options, providers=["CPUExecutionProvider"])
    started = time.time()
    found = session.run(None, {"x": x.numpy(), "xt": xt.numpy()})
    seconds = time.time() - started
    for name, expected, actual in zip(("x_out", "xt_out"), wanted, found):
        expected = expected.numpy()
        error = float(numpy.sqrt(numpy.mean((expected - actual) ** 2)))
        level = float(numpy.sqrt(numpy.mean(expected**2)))
        print(
            f"RESULT {name}: {20 * numpy.log10(level / (error + 1e-30)):.1f} dB below, "
            f"largest {numpy.abs(expected - actual).max():.2e}"
        )
    print(f"RESULT one segment in onnxruntime: {seconds:.1f} s")


if __name__ == "__main__":
    main(*sys.argv[1:])
