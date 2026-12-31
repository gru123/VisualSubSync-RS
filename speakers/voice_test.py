"""Offline inference on subtitle intervals. No diarization or age prediction."""
import json
import math
import os
from pathlib import Path
import sys

MODEL = "audeering/wav2vec2-large-robust-24-ft-age-gender"
REVISION = "bad2737f529168bc3d3fcd97edfaba9583c7d36d"


def load():
    os.environ.update(HF_HUB_DISABLE_TELEMETRY="1", HF_HUB_DISABLE_IMPLICIT_TOKEN="1")
    import torch
    from transformers import Wav2Vec2FeatureExtractor, Wav2Vec2Model, Wav2Vec2PreTrainedModel

    class Classifier(Wav2Vec2PreTrainedModel):
        def __init__(self, config):
            super().__init__(config)
            self.wav2vec2 = Wav2Vec2Model(config)
            self.gender = torch.nn.Module()
            n = config.hidden_size
            self.gender.dense = torch.nn.Linear(n, n)
            self.gender.out_proj = torch.nn.Linear(n, 3)
            self.post_init()

    opts = dict(revision=REVISION, local_files_only=True)
    for local in (True, False):
        opts["local_files_only"] = local
        try:
            prep = Wav2Vec2FeatureExtractor.from_pretrained(MODEL, **opts)
            model, info = Classifier.from_pretrained(
                MODEL, use_safetensors=True, output_loading_info=True, **opts)
            break
        except OSError:
            if not local:
                raise
    if info["missing_keys"] or info["mismatched_keys"]:
        raise ValueError("Incomplete checkpoint")
    labels = model.config.label2id
    order = [labels[k] for k in ("female", "male", "child")]
    model.eval()

    @torch.inference_mode()
    def predict(samples):
        x = prep(samples, sampling_rate=16000, return_tensors="pt").input_values
        pooled = model.wav2vec2(x).last_hidden_state.mean(dim=1)
        head = model.gender
        scores = head.out_proj(torch.tanh(head.dense(pooled[0]))).softmax(-1)
        return scores[order].tolist()

    return predict


def classify(pcm, start, stop, predict):
    # Times in ms, 16 samples/ms. Never borrow speech from neighbouring cues.
    a, b = start * 16, stop * 16
    if a < 0 or b > len(pcm) or b <= a:
        return ["range", None]
    if stop - start < 800:
        return ["short", None]
    if stop - start > 12000:
        return ["long", None]
    x = pcm[a:b].astype("float32") / 32768
    if (x * x).mean() < 1e-6:
        return ["quiet", None]
    scores = predict(x)
    if not all(math.isfinite(p) for p in scores):
        return ["review", None]
    label = ("female", "male", "child")[scores.index(max(scores))]
    if max(scores) < 0.8:
        label = "review"
    return [label, scores]


def main(directory):
    import numpy as np
    pcm = np.memmap(directory / "audio.pcm", dtype="<i2", mode="r")
    cues = json.loads((directory / "cues.json").read_text())
    predict = load()
    results = []
    for i, (start, stop) in enumerate(cues, 1):
        (directory / "status").write_text(f"{i} / {len(cues)}")
        results.append(classify(pcm, start, stop, predict))
    (directory / "result.json").write_text(json.dumps(results, allow_nan=False))


if __name__ == "__main__":
    directory = Path(sys.argv[1])
    try:
        main(directory)
    except Exception as exc:
        (directory / "status").write_text("audEERING: " + type(exc).__name__)
        raise
