"""Swedish VoxRex CTC, mono 16 kHz. Keep GPU memory independent of film length."""
import numpy as np

REPO = "https://huggingface.co/FredrikKarlssonSpeech/wav2vec2-large-voxrex-swedish-onnx"
REV = "f71aa92d5cebc58399b2fcd612847ac9f295f5d6"
SHA = "4a63b42b203df25999bd9e564422822f393866b0dc225f1421bea35103a71ff1"
RATE = 16000
WINDOW = 10 * RATE
STRIDE = 320


def infer(samples, run):
    # 499 frames per window. Stitch at the midpoint of each 2-second overlap.
    n = len(samples)
    frames = (n - 400) // STRIDE + 1
    audio = (samples - samples.mean()) / np.sqrt(samples.var() + 1e-7)
    result = []
    written = 0
    for start in range(0, n, 8 * RATE):
        chunk = audio[start:start + WINDOW]
        x = np.pad(chunk, (0, WINDOW - len(chunk)))[None, :]
        logits = run(x).astype(np.float32, copy=False)
        last = start + WINDOW >= n
        stop = frames if last else (start + 9 * RATE) // STRIDE
        offset = start // STRIDE
        result.append(logits[written-offset:stop-offset])
        written = stop
        if last:
            break
    y = np.concatenate(result)
    if y.shape != (frames, 46) or not np.isfinite(y).all():
        raise ValueError(f"Invalid VoxRex output {y.shape}")
    y -= y.max(axis=1, keepdims=True)
    return y - np.log(np.exp(y).sum(axis=1, keepdims=True))


def model_info():
    return f"{REPO}/resolve/{REV}/onnx/model.onnx", "voxrex-fp32.onnx", SHA


def options(ort):
    opts = ort.SessionOptions()
    opts.add_free_dimension_override_by_name("batch_size", 1)
    opts.add_free_dimension_override_by_name("sequence_length", WINDOW)
    opts.enable_mem_pattern = False
    opts.execution_mode = ort.ExecutionMode.ORT_SEQUENTIAL
    return opts


def runner(session):
    session.disable_fallback()
    if "DmlExecutionProvider" not in session.get_providers():
        raise RuntimeError("DirectML missing")
    dtype = np.float32
    return lambda x: session.run(None, {"input_values": x.astype(dtype, copy=False)})[0][0]


# KBLab VoxRex vocabulary, IDs 0..3 reserved (blank = 0).
VOCAB = {c: i for i, c in enumerate("|TEANRSILDOMKGUVFHÄÅPÖBJCYXWZÉQ8259167340'", 4)}


def viterbi(scores, words):
    """CPU CTC trellis with blank and repeated-letter transitions."""
    letters = []
    owners = []
    for i, (_, _, text) in enumerate(words):
        chars = [VOCAB[c] for c in text.upper() if c in VOCAB and c != "|"]
        if not chars:
            continue
        if letters:
            letters.append(4)
            owners.append(None)
        letters.extend(chars)
        owners.extend([i] * len(chars))
    if not letters or len(letters) > len(scores):
        return None
    ids = np.zeros(2 * len(letters) + 1, dtype=np.int32)
    ids[1::2] = letters
    skip = (ids[2:] != 0) & (ids[2:] != ids[:-2])
    prev = np.full(len(ids), -np.inf, dtype=np.float32)
    prev[0] = 0
    trace = np.zeros((len(scores), len(ids)), dtype=np.uint8)
    for t, frame in enumerate(scores):
        best = prev.copy()
        step = trace[t]
        step[1:] = prev[:-1] > best[1:]
        np.maximum(best[1:], prev[:-1], out=best[1:])
        jump = skip & (prev[:-2] > best[2:])
        best[2:][jump] = prev[:-2][jump]
        step[2:][jump] = 2
        prev = best + frame[ids]
    state = len(ids) - 2 + int(prev[-1] > prev[-2])
    if not np.isfinite(prev[state]):
        return None
    bounds = {}
    for t in reversed(range(len(scores))):
        if state % 2:
            i = owners[state // 2]
            if i is not None:
                bounds.setdefault(i, [t * 20, (t + 1) * 20])[0] = t * 20
        state -= int(trace[t, state])
    return bounds


def refine(words, pcm, cache, fetch, status):
    import onnxruntime as ort
    if "DmlExecutionProvider" not in ort.get_available_providers():
        raise RuntimeError("Wav2Vec2 requires onnxruntime-directml")
    url, name, sha = model_info()
    path = fetch(cache, name, url, sha, 1262343050)
    status("VoxRex • DirectML")
    session = ort.InferenceSession(str(path), options(ort), providers=["DmlExecutionProvider"])
    run = runner(session)
    result = list(words)
    i = 0
    while i < len(words):
        j = i + 1
        while j < len(words) and words[j][1] - words[i][0] <= 30000 and words[j][0] - words[j-1][1] < 2000:
            j += 1
        status(f"VoxRex • DirectML {j}/{len(words)}")
        left = max(0, words[i][0] - 1200, words[i-1][1] if i else 0)
        right = min(len(pcm)//64, words[j-1][1] + 1200, words[j][0] if j < len(words) else len(pcm)//64)
        if right-left >= 250:
            audio = np.frombuffer(pcm[left*64:right*64], dtype="<f4")
            bounds = viterbi(infer(audio, run), words[i:j])
            if bounds:
                for k, (a, b) in bounds.items():
                    result[i+k] = (left+a, left+b, words[i+k][2])
        i = j
    return result
