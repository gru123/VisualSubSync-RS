"""Test Swedish VoxRex ONNX with the vocabulary and clip from run.py."""
import json
from pathlib import Path
import subprocess
from time import perf_counter
import numpy as np

import sys

if not Path(__file__).with_name("voxrex.py").exists():
    sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "speakers"))
from voxrex import RATE, infer, options, runner, model_info


def test():
    import onnxruntime as ort
    from run import CACHE, prepare, fetch
    prepare()
    ffmpeg = "./ffmpeg.exe" if Path("ffmpeg.exe").exists() else "ffmpeg"
    subprocess.run([ffmpeg, "-v", "error", "-y", "-i", "test.wav", "-t", "61",
                    "-ac", "1", "-ar", "16000", "-f", "f32le", "cache/audio.raw"], check=True)
    samples = np.fromfile(CACHE / "audio.raw", dtype="<f4")
    if not RATE // 4 <= len(samples) <= 60 * RATE:
        raise ValueError("Use 0.25 to 60 seconds of audio")
    if "DmlExecutionProvider" not in ort.get_available_providers():
        raise RuntimeError("DirectML missing")
    model = fetch(*model_info())
    opts = options(ort)
    opts.enable_profiling = True
    opts.profile_file_prefix = "cache/dml_profile"
    begin = perf_counter()
    session = ort.InferenceSession(str(model), opts, providers=["DmlExecutionProvider"])
    run = runner(session)
    print("Session:", session.get_providers(), round(perf_counter()-begin, 3), "s")
    begin = perf_counter()
    probs = infer(samples, run)
    print("Network incl. first run and overlap:", round(perf_counter()-begin, 3), "s")
    events = json.loads(Path(session.end_profiling()).read_text(encoding="utf-8"))
    from collections import Counter
    counts = Counter(e["args"]["provider"] for e in events if e.get("args", {}).get("provider"))
    print("Executed kernels:", dict(counts))
    if not counts["DmlExecutionProvider"]:
        raise RuntimeError("DirectML execution not confirmed")
    probs.astype("<f4").tofile(CACHE / "dml.raw")
    subprocess.run(["cargo", "run", "--release", "--", "--directml"], check=True)


if __name__ == "__main__":
    test()
