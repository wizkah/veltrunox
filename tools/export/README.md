# Export of the network graphs

Needed only to remake the graphs in `crates/analyzer/graphs/`; the product needs no Python.

Use a Python 3.11 environment with `tools/analysis/requirements.txt`, `onnx==1.23.2`,
`onnxscript==0.7.2` and `onnxruntime==1.32.0`. The weights file is a Python pickle and can
run code when loaded: take it from its original source only and check its sum.

Run the scripts in a working directory of your own that holds the weights file; they read and
write below it only.

```sh
python CHECKOUT/tools/export/export_demucs.py WEIGHTS.th WORK
python CHECKOUT/tools/export/package.py WEIGHTS.th WORK/htdemucs.onnx OUTPUT
```

`OUTPUT` then holds `graph.onnx`, `constants.bin` and `recipe.json`. `package.py` removes
everything the exporter notes about the machine it ran on.

A RoFormer model lies in a folder of its own as `model.ckpt` and `config.yaml`:

```sh
python CHECKOUT/tools/export/export_roformer.py MODEL_FOLDER WORK
python CHECKOUT/tools/export/package.py MODEL_FOLDER/model.ckpt WORK/graph.onnx OUTPUT
```

Copy `WORK/model.json` into `OUTPUT` as well.
