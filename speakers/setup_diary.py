"""Run via python -I -c. Never include credentials in arguments or progress."""
import os
import subprocess
import sys
from pathlib import Path
from urllib.error import HTTPError, URLError
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener

MODEL = "pyannote/speaker-diarization-community-1"


class HubRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        redirected = super().redirect_request(req, fp, code, msg, headers, newurl)
        target = urlsplit(newurl)
        auth = req.get_header("Authorization")
        if redirected and auth and target.scheme == "https" and target.netloc == "huggingface.co":
            redirected.add_unredirected_header("Authorization", auth)
        return redirected


def check_access(token):
    if not token or not token.startswith("hf_") or not token.isascii() or any(c.isspace() for c in token):
        return 2
    opener = build_opener(HubRedirect())
    for url, denied in [("api/whoami-v2", 2), (MODEL + "/resolve/main/config.yaml", 3)]:
        req = Request("https://huggingface.co/" + url)
        req.add_unredirected_header("Authorization", "Bearer " + token)
        try:
            with opener.open(req, timeout=20) as response:
                response.read(1)
        except HTTPError as exc:
            return denied if exc.code in (401, 403) else 4
        except (URLError, OSError):
            return 4
    return 0


def prepare(progress, managed, supplied):
    def stage(label):
        progress.write_text(label, encoding="ascii")

    stage("access")
    env = os.getenv("HF_TOKEN") or os.getenv("HUGGING_FACE_HUB_TOKEN") or ""
    if supplied and env.strip() and supplied != env.strip():
        return 8
    token = supplied or env.strip()
    if not token:
        try:
            token = Path(sys.argv[3]).read_text(encoding="utf-8").strip()
        except (OSError, UnicodeError):
            return 2
    error = check_access(token)
    if error:
        return error
    if managed == "install":
        stage("packages")
        pip = [sys.executable, "-I", "-m", "pip", "install", "--no-input", "--only-binary=:all:"]
        if subprocess.call(pip + ["pyannote.audio==4.0.3"]):
            return 5
        if sys.platform == "win32":
            stage("directml")
            subprocess.call(pip + ["onnx", "onnxruntime-directml"])
    stage("imports")
    os.environ.update(PYANNOTE_METRICS_ENABLED="0", HF_HUB_DISABLE_TELEMETRY="1")
    try:
        import torch
        stage("torch")
        from pyannote.audio import Pipeline
        from huggingface_hub import login
    except Exception:
        return 6
    stage("model")
    try:
        if Pipeline.from_pretrained(MODEL, token=token) is None:
            return 7
    except Exception:
        return 7
    if supplied:
        stage("save")
        try:
            login(token=token, add_to_git_credential=False)
        except Exception:
            return 9
    return 0


if __name__ == "__main__":
    sys.exit(prepare(Path(sys.argv[1]), sys.argv[2], sys.stdin.read().strip()))
