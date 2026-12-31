"""Private VSS worker. Inputs are temporary mono s16le and settings, never subtitles."""
import json, os, sys, time
from pathlib import Path
os.environ["PYANNOTE_METRICS_ENABLED"] = "0"
os.environ["HF_HUB_DISABLE_TELEMETRY"] = "1"
root = Path(__file__).parent
sys.path.insert(0, str(root))
mode, count = sys.argv[1:3]

def error(kind, value, tb):
    # Avoid recording access tokens, paths or model request headers.
    try:
        stage = (root / "status").read_text(encoding="utf8")
        hint = " • check Community-1 access and the token in speaker setup" if "Community-1" in stage or stage == "diarization_loading_community_1" else ""
        status(f"{stage} • {kind.__name__}{hint}")
    except OSError:
        pass

sys.excepthook = error

def status(text):
    try:
        (root / "status").write_text(text, encoding="utf8")
    except OSError:
        pass

last = ("", 0)
def hook(step_name, step_artifact=None, *args, total=None, completed=None, **kwargs):
    global last
    now = time.monotonic()
    if step_name == last[0] and now - last[1] < .4 and completed != total:
        return
    last = (step_name, now)
    if completed is not None and total:
        status(f"{step_name} {completed}/{total}")
    else:
        status(step_name)

status("diarization_loading_pytorch")
import torch
status("diarization_loading_pyannote_audio")
import numpy as np
from pyannote.audio import Pipeline
from huggingface_hub import get_token
torch.set_num_threads(min(4, os.cpu_count() or 1))
status("diarization_loading_community_1")
pipeline = Pipeline.from_pretrained("pyannote/speaker-diarization-community-1", token=get_token())
if pipeline is None:
    status("Community-1 • check Community-1 access and the token in speaker setup")
    sys.exit(1)
import accelerator
if mode != "cpu":
    status("initializing_directml")
    try:
        accelerator.install(pipeline, force=mode == "dml")
    except Exception:
        if mode == "dml":
            raise

status("loading_audio")
x = torch.from_numpy(np.fromfile(root / "audio.pcm", dtype="<i2").astype("float32"))
x.div_(32768)
opts = {"num_speakers":int(count)} if int(count) else {}
status("analyzing_speech")
result = pipeline({"waveform":x.view(1,-1),"sample_rate":16000}, hook=hook, **opts)
ann = result.speaker_diarization
turns = sorted((round(s.start*1000), round(s.end*1000), str(w))
               for s,_,w in ann.itertracks(yield_label=True) if s.end > s.start >= 0)
vectors = {}
emb = getattr(result, "speaker_embeddings", None)
if emb is not None and len(emb)==len(ann.labels()):
    for w,e in zip(ann.labels(),emb):
        norm = np.linalg.norm(e)
        if np.isfinite(norm) and norm > 0:
            vectors[str(w)] = (e/norm).tolist()
backend = "CPU + DirectML" if accelerator.used else "CPU"
if mode == "dml" and not accelerator.used:
    backend = "CPU (DirectML unavailable)"
(root / "result").write_text(json.dumps([turns,vectors,backend],allow_nan=False),encoding="utf8")
