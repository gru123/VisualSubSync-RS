"""Opt-in real inference using a verified local cache. No test media is uploaded."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest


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
