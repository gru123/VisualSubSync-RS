import unittest
from unittest.mock import patch
from array import array
import transcribe as t


class Timing(unittest.TestCase):
    def setUp(self):
        stub=patch.object(t,"status")
        stub.start()
        self.addCleanup(stub.stop)
        self.pcm = (array('f',[0])*16000 + array('f',[0.25])*16000 + array('f',[0])*32000).tobytes()

    def test_acoustic_edges_translation(self):
        original = [[850,2180,'Witaj świecie']]
        aligned=t.align(original,[(990,2000,'Hello world')],self.pcm)
        self.assertAlmostEqual(aligned[0][0],1000,delta=10)
        self.assertAlmostEqual(aligned[0][1],2000,delta=10)
        self.assertEqual(aligned[0][2],original[0][2])

    def test_text_anchor(self):
        rows=[[2500,3500,'{\\i1}Hello world!']]
        result=t.align(rows,[(1000,1400,' Hello'),(1400,2000,' world')],self.pcm)
        self.assertLessEqual(result[0][0],1010)
        self.assertEqual(result[0][2],rows[0][2])

    def test_no_collision_or_empty_change(self):
        rows=[[0,1100,''],[2400,3300,'Hello world']]
        self.assertEqual(t.align(rows,[(1000,1200,'Hello'),(1300,2000,'world')],self.pcm),rows)

    def test_abi(self):
        self.assertEqual((t.c.sizeof(t.Params),t.Params.language.offset,t.Params.split.offset),(304,104,44))

    def test_speaker_boundary(self):
        words=[(1000,1500," Hello"),(1500,2000," Yes")]
        turns=[(1000,1500,"A"),(1500,2000,"B")]
        self.assertEqual(len(t.captions(words,self.pcm)),1)
        self.assertEqual([x[2] for x in t.captions(words,self.pcm,turns)],["Hello","Yes"])

    def test_vad_layout(self):
        self.assertEqual((t.Params.vad.offset, t.Params.vad_path.offset, t.Params.vad_params.offset,
                          t.c.sizeof(t.VadParams)), (268,272,280,24))

    def test_short_repetition_is_not_a_loop(self):
        self.assertIsNone(t.loop_start([(0,500,"Nej, nej, nej!")]))

    def test_loop_retry(self):
        calls, warnings = [], []
        loop = [(0,3900," Vi är här nu!"*4)]
        def decode(a,b):
            calls.append((a,b))
            return loop if len(calls)==1 else [(a,b," Ja.")]
        rows = t.checked_chunk(decode,self.pcm,0,4000,warnings)
        self.assertEqual(len(rows),2)
        self.assertEqual((calls[1][0],calls[1][1],calls[2][1]),(0,calls[2][0],4000))
        self.assertFalse(warnings)

    def test_persistent_loop_preserved_and_flagged(self):
        warnings = []
        loop = [(0,3900," Jag hör dig."*5)]
        self.assertEqual(t.checked_chunk(lambda a,b:loop,self.pcm,0,4000,warnings),loop)
        self.assertEqual(warnings,[0])

    def test_progress_layout(self):
        self.assertEqual(t.Params.progress.offset, 176)

    def test_caption_prefixes(self):
        for prefix in ("- ", "–", "— ", "− ", " -"):
            rows=t.captions([(1000,1900,prefix+"Hör du?")],self.pcm)
            self.assertEqual(rows[0][2],"Hör du?")
        self.assertEqual(t.caption_text("- Hej!\n– Cześć!"),"Hej!\nCześć!")
        self.assertEqual(t.caption_text("-12°C – północno-zachodni"),"-12°C – północno-zachodni")

    def test_voice_over_early_prefix(self):
        words = [(40, 920, " En snöstorm"),
                 (1000, 5080, " är på väg in över området och det gäller att så snabbt som möjligt få ner"),
                 (5080, 6360, " skoten till dalen.")]
        turns = [(970, 6420, "NARRATOR")]
        pcm = bytes(7000*64)
        self.assertEqual(t.voice_over(words, pcm, turns),
                         [[970, 6420, ''.join(x[2] for x in words).strip()]])
        self.assertGreater(len(t.captions(words, pcm, turns)), 1)

    def test_voice_over_boundaries(self):
        words = [(100, 800, "Hej."), (900, 1550, " En fråga"),
                 (1600, 2400, " från mig.")]
        turns = [(0, 1580, "A"), (1580, 2600, "B")]
        rows = t.voice_over(words, bytes(3000*64), turns)
        self.assertEqual(rows, [[0, 800, "Hej."], [900, 1580, "En fråga"],
                                [1580, 2600, "från mig."]])

    def test_voice_over_no_duration_limit(self):
        words = [(0, 3000, "A"), (3750, 8000, " long sentence.")]
        pcm = bytes(8100*64)
        for turns in ([], [(0, 3100, "A"), (3700, 8000, "A")]):
            self.assertEqual(t.voice_over(words, pcm, turns), [[0, 8000, "A long sentence."]])

    def test_voice_over_interruption(self):
        words = [(0, 800, "Ale…"), (900, 1700, " ja wiem.")]
        self.assertEqual(len(t.voice_over(words, self.pcm, [(0, 2000, "A")])), 2)
