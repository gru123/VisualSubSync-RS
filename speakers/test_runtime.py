"""Opt-in real inference using a verified local cache. No test media is uploaded."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
from types import SimpleNamespace
import zipfile


class WindowsFallback(unittest.TestCase):
    def test_native_failure_and_cpu_isolation(self):
        import transcribe as t
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "audio.raw").write_bytes(bytes(64000))
            for backend in ("cpu", "vulkan"):
                with zipfile.ZipFile(root / (backend + "-1.9.1.zip"), "w") as archive:
                    archive.writestr("build/win-x64/whisper.dll", backend)
            args = ["transcribe.py", tmp, "large-v3", "en", "--vad"]
            with (patch.object(t, "ROOT", root),
                  patch.object(t, "os", SimpleNamespace(name="nt")),
                  patch.object(t.sys, "argv", args),
                  patch.object(t, "model_path", return_value=root / "model.bin"),
                  patch.object(t, "fetch", side_effect=lambda cache, name, *_: cache / name),
                  patch.object(t.c, "CDLL", side_effect=lambda path: Path(path).read_text()),
                  patch.object(t, "recognize", side_effect=OSError("access violation")) as decode):
                with self.assertRaises(OSError):
                    t.main()
                self.assertTrue((root / "whisper-gpu.active").exists())
                self.assertTrue(decode.call_args.kwargs["gpu"])
                args.append("--cpu")
                decode.side_effect = None
                decode.return_value = [(0, 900, " Hello")]
                t.main()
                self.assertFalse(decode.call_args.kwargs["gpu"])
                self.assertEqual(decode.call_args.args[0], "cpu")
                self.assertEqual(decode.call_args.args[4].name, "ggml-silero-v6.2.0.bin")
                self.assertEqual((root / "build/win-x64/whisper.dll").read_text(), "vulkan")
                self.assertTrue((root / "speech.json").exists())


@unittest.skipUnless(os.getenv("VSS_WHISPER_TEST_CACHE"), "set VSS_WHISPER_TEST_CACHE")
class RuntimeTest(unittest.TestCase):
    def test_synthetic_speech(self):
        cache = Path(os.environ["VSS_WHISPER_TEST_CACHE"]).resolve()
        source = Path(__file__).parent
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            for name in ("models.json", "transcribe.py"):
                shutil.copyfile(source / name, directory / name)
            subprocess.run([
                "ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
                "flite=text='Hello everyone. This is a test of the subtitle editor. The quick brown fox jumps over the lazy dog.':voice=slt",
                "-ar", "16000", "-ac", "1", "-f", "f32le", directory / "audio.raw",
            ], check=True)
            for flags in ([], ["--vad"]):
                with self.subTest(flags=flags):
                    out = directory / "speech.json"
                    out.unlink(missing_ok=True)
                    subprocess.run([
                        sys.executable, "-I", directory / "transcribe.py",
                        cache, "tiny.en-q5_1", "en", *flags,
                    ], check=True, timeout=180)
                    rows = json.loads(out.read_text(encoding="utf-8"))
                    self.assertTrue(rows)
                    self.assertTrue(all(0 <= a < b and text.strip() for a, b, text in rows))
                    self.assertIn("hello", " ".join(r[2] for r in rows).lower())


if __name__ == "__main__":
    unittest.main()
