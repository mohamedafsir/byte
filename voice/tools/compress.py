# Compresses the data that is built into Byte-voice.
#   python -P compress.py <folder with skeleton.onnx, weights.bin, serena.npy> <misaki data folder> <voice folder>
import sys, zlib
from pathlib import Path
import numpy as np

model, words, voice = map(Path, sys.argv[1:4])


def z(data, target):
    small = zlib.compress(data, 9)
    target.write_bytes(small)
    print(target.name, len(data) // 1024, "->", len(small) // 1024, "KB")


z((model / "skeleton.onnx").read_bytes(), voice / "model/skeleton.z")
z((model / "weights.bin").read_bytes(), voice / "model/weights.z")
serena = np.load(model / "serena.npy").reshape(510, 256)
z(serena.astype("<f2").tobytes(), voice / "model/serena.z")
z((words / "us_gold.json").read_bytes(), voice / "misaki/data/us_gold.z")
z((words / "tagger8.bin").read_bytes(), voice / "misaki/data/tagger.z")
