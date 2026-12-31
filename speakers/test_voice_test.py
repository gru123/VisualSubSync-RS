import unittest
import numpy as np
from voice_test import classify


class VoiceTest(unittest.TestCase):
    def test_bounds_and_silence(self):
        pcm = np.zeros(16 * 14000, dtype=np.int16)
        for start, end, reason in [(0, 100, "short"), (0, 13000, "long"),
                                   (0, 15000, "range"), (0, 2000, "quiet")]:
            self.assertEqual(classify(pcm, start, end, None), [reason, None])

    def test_only_cue_samples(self):
        pcm = np.full(32000, 512, dtype=np.int16)
        pcm[:16000] = 0

        def predict(x):
            self.assertEqual(len(x), 16000)
            self.assertTrue(np.all(x == 512 / 32768))
            return [.6, .3, .1]

        self.assertEqual(classify(pcm, 1000, 2000, predict)[0], "review")
        for i, label in enumerate(["female", "male", "child"]):
            self.assertEqual(classify(pcm, 1000, 2000, lambda _: np.eye(3)[i].tolist())[0], label)


if __name__ == "__main__":
    unittest.main()
