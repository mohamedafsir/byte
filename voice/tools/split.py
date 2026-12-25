# Splits Byte-voice.exe into the two files that are attached to a release. Byte joins them again.
# python split.py <Byte-voice.exe> <folder>
import sys
from pathlib import Path

data = Path(sys.argv[1]).read_bytes()
half = (len(data) + 1) // 2
for i, part in enumerate((data[:half], data[half:]), 1):
    Path(sys.argv[2], f"Byte-voice.{i}.bin").write_bytes(part)
    print(f"Byte-voice.{i}.bin", len(part))
