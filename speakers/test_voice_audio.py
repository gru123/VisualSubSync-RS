"""Integration test for the FFmpeg -> PCM -> model input boundary."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest
from unittest.mock import patch

import numpy as np
import voice_test


@unittest.skipUnless(shutil.which("ffmpeg"), "requires FFmpeg")
class AudioTest(unittest.TestCase):
    def test_second_track_and_relative_times(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            movie = directory / "dwie ścieżki.mkv"
            subprocess.run([
                "ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i",
                "anullsrc=r=16000:cl=mono:d=4", "-f", "lavfi", "-i",
                "sine=frequency=440:sample_rate=16000:duration=4",
                "-filter:a:1", "volume=0:enable='between(t,0,1.9)'",
                "-map", "0:a", "-map", "1:a", "-c:a", "pcm_s16le", movie,
            ], check=True)
            subprocess.run([
                "ffmpeg", "-loglevel", "error", "-ss", "500ms", "-i", movie,
                "-t", "3000ms", "-map", "0:a:1", "-vn", "-sn",
                "-ac", "1", "-ar", "16000", "-f", "s16le", directory / "audio.pcm",
            ], check=True)
            (directory / "cues.json").write_text("[[0,1000],[2000,3000]]")
            with patch.object(voice_test, "load") as loader:
                loader.return_value.return_value = [.2, .5, .3]
                voice_test.main(directory)
                self.assertEqual(loader.return_value.call_count, 1)
                samples = loader.return_value.call_args.args[0]
                self.assertEqual(samples.shape, (16000,))
                self.assertGreater(np.max(samples), .1)
            results = json.loads((directory / "result.json").read_text())
            self.assertEqual(results, [["quiet", None], ["review", [.2, .5, .3]]])


if __name__ == "__main__":
    unittest.main()
