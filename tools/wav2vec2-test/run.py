"""Windows, Python 3.9+, Cargo, FFmpeg. Run from the directory with test.wav and test.txt."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import urllib.request

CACHE = Path("cache")
CRATE = "wav2vec2-rs-0.0.1"
MODEL = "https://huggingface.co/KBLab/wav2vec2-large-voxrex-swedish/resolve/ca70e31c06a2617bf7fe3b4fb5d387d2b19b2983/"


def fetch(url, name, digest=None):
    dst = CACHE / name
    if not dst.exists():
        print("Downloading", name, flush=True)
        tmp = dst.with_suffix(".part")
        with urllib.request.urlopen(url, timeout=120) as src, tmp.open("wb") as out:
            shutil.copyfileobj(src, out, 1024 * 1024)
        if digest:
            h = hashlib.sha256()
            with tmp.open("rb") as f:
                for block in iter(lambda: f.read(1024 * 1024), b""):
                    h.update(block)
            if h.hexdigest() != digest:
                raise ValueError("SHA256 mismatch: " + name)
        tmp.replace(dst)
    return dst


def prepare():
    archive = fetch("https://static.crates.io/crates/wav2vec2-rs/" + CRATE + ".crate",
                    CRATE + ".crate", "91f63ae9df97d61c0457909648db4d7d2f225ecd3799a63cb889952d8b787598")
    # Change only the isolated test copy. The upstream adapter can also be DX12.
    with tarfile.open(archive) as tar:
        for entry in tar:
            if not entry.isfile() or not entry.name.startswith((CRATE + "/src/", CRATE + "/Cargo.toml")):
                continue
            dst = CACHE / entry.name
            if (CACHE / CRATE).resolve() not in dst.resolve().parents:
                raise ValueError(entry.name)
            data = tar.extractfile(entry).read()
            if dst.name == "viterbi_gpu.rs":
                data = data.replace(b" | wgpu::Backends::DX12 | wgpu::Backends::METAL", b"")
                data = data.replace(b"let (device, queue) = adapter",
                                    b'eprintln!("Adapter: {:?}", adapter.get_info()); let (device, queue) = adapter')
            if not dst.exists() or dst.read_bytes() != data:
                dst.parent.mkdir(parents=True, exist_ok=True)
                dst.write_bytes(data)


def main():
    os.chdir(Path(__file__).resolve().parent)
    CACHE.mkdir(exist_ok=True)
    text = Path("test.txt").read_text(encoding="utf-8-sig").strip()
    if not text or "-->" in text:
        raise ValueError("test.txt: use plain Swedish text without timestamps")
    ffmpeg = "./ffmpeg.exe" if Path("ffmpeg.exe").exists() else "ffmpeg"
    subprocess.run([ffmpeg, "-v", "error", "-y", "-i", "test.wav", "-t", "61",
                    "-ac", "1", "-ar", "16000", "-f", "f32le", "cache/audio.raw"], check=True)
    if not 16000 <= (CACHE / "audio.raw").stat().st_size <= 60 * 64000:
        raise ValueError("Use a clip between 0.25 and 60 seconds")
    prepare()
    subprocess.run(["cargo", "build", "--release"], check=True)
    for name in ("config.json", "vocab.json", "model.safetensors"):
        fetch(MODEL + name, name, "d09f24c48fdb07865246e3cf06fc47c881ce911f02a6983bce70595ba417e02b"
              if name.endswith(".safetensors") else None)
    subprocess.run(["cargo", "run", "--release"], check=True)


if __name__ == "__main__":
    main()
