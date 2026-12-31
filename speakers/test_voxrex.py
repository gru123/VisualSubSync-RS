import unittest
import numpy as np
from voxrex import VOCAB, infer, viterbi


class VoxRex(unittest.TestCase):
    def test_ctc(self):
        # A repeated character requires a blank between the two emissions.
        ids = [0, VOCAB["Å"], 0, VOCAB["Å"], 4, VOCAB["Ö"], 0]
        scores = np.full((len(ids), 46), -100., dtype=np.float32)
        scores[np.arange(len(ids)), ids] = 0
        self.assertEqual(viterbi(scores, [(0, 40, " Åå"), (40, 100, " ö!")]),
                         {0: [20, 80], 1: [100, 120]})
        self.assertIsNone(viterbi(scores[:1], [(0, 20, "hej")]))

    def test_overlap(self):
        calls = []
        def run(x):
            self.assertEqual(x.shape, (1, 160000))
            calls.append(1)
            return np.zeros((499, 46), dtype=np.float16)
        result = infer(np.zeros(960000, dtype=np.float32), run)
        self.assertEqual(len(calls), 8)
        self.assertEqual(result.shape, (2999, 46))
        np.testing.assert_allclose(np.exp(result).sum(axis=1), 1, atol=1e-6)
