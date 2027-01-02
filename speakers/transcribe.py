"""Private Whisper worker. All audio stays on the local machine."""
import ctypes as c
import hashlib
from bisect import bisect_left
from difflib import SequenceMatcher
import json
import mmap
import os
import platform
import re
import shutil
import sys
import tempfile
import zipfile
from pathlib import Path
from urllib.request import urlretrieve

ROOT = Path(__file__).parent
VERSION = '1.9.1'
RUNTIME = f'https://api.nuget.org/v3-flatcontainer/whisper.net.runtime.vulkan/{VERSION}/whisper.net.runtime.vulkan.{VERSION}.nupkg'
SHA = '25fbea771d8aaffc4588a1d6aa1345a7bbc74912a8ada895d1695bbacfc1135a'


def status(msg):
    (ROOT / 'status').write_text(msg, encoding='utf8')


def fetch(folder, name, url, digest, size=0):
    path = folder / name
    def valid(p):
        with p.open('rb') as f:
            return hashlib.file_digest(f, 'sha256').hexdigest() == digest
    if path.exists():
        status('Checking ' + name)
        if valid(path):
            return path
        raise ValueError(f'Invalid SHA-256 checksum • move {path} and retry')
    if size and shutil.disk_usage(folder).free < size + 100_000_000:
        raise ValueError('Not enough space for the model')
    def progress(i, block, total):
        if i % 256 == 0:
            status(f'Downloading {name} • {min(100, i*block*100/max(size,total,1)):.0f}%')
    status('Downloading ' + name)
    with tempfile.TemporaryDirectory(dir=folder) as temp:
        tmp = Path(temp) / name
        urlretrieve(url, tmp, progress)
        if not valid(tmp):
            raise ValueError('Download failed • SHA-256 ' + name)
        tmp.replace(path)
    return path


def model_path(cache, model, lang):
    data = json.loads((ROOT / 'models.json').read_bytes())
    if model in data['models']:
        size, digest = data['models'][model]
        name = f'ggml-{model}.bin'
        url = 'https://huggingface.co/ggerganov/whisper.cpp/resolve/'+data['revision']+'/'+name
        path = fetch(cache, name, url, digest, size)
    else:
        path = Path(model)
    with path.open('rb') as f:
        if f.read(4) != b'lmgg':
            raise ValueError('Select a Whisper GGML model (.bin)')
    if '.en' in path.stem.lower() and lang not in ('en','auto'):
        raise ValueError('The .en model only supports English')
    return path


# whisper.cpp f24588a2, Windows x64, pinned DLLs only. Start from runtime defaults.
class Context(c.Structure):
    _fields_ = [('gpu',c.c_bool),('rest',c.c_byte*47)]


class VadParams(c.Structure):
    _fields_ = [('threshold', c.c_float), ('speech_ms', c.c_int),
                ('silence_ms', c.c_int), ('max_s', c.c_float),
                ('pad_ms', c.c_int), ('overlap', c.c_float)]


class Params(c.Structure):
    _fields_ = [('ints',c.c_int*5),('flags',c.c_bool*8),('tokens',c.c_bool),
                ('pad',c.c_byte*11),('length',c.c_int),('split',c.c_bool),
                ('reserved',c.c_byte*59),('language',c.c_char_p),('more',c.c_byte*16),
                ('inc',c.c_float),('thresholds',c.c_float*3),('best',c.c_int),('padding',c.c_byte*28),
                ('progress',c.c_void_p),('tail',c.c_byte*84),
                ('vad',c.c_bool), ('vad_path',c.c_char_p), ('vad_params',VadParams)]


def loop_start(words):
    # Token timestamps may split one word into multiple pieces.
    tokens = normalize(''.join(raw for _, _, raw in words))
    for size in range(1, min(20, len(tokens)//3)+1):
        repeats = max(3, (12+size-1)//size)
        run = 0
        for i in range(size, len(tokens)):
            run = run+1 if tokens[i] == tokens[i-size] else 0
            if run >= size*(repeats-1):
                return i-run+1-size
    return None


def checked_chunk(decode, pcm, start, end, warnings):
    first = decode(start, end)
    if loop_start(first) is None:
        return first
    if end-start >= 4000:
        status('Whisper • repetition detected, retrying')
        retry = []
        pos = start
        while pos < end:
            limit = min(end, pos+18000)
            if end-limit < 2500:
                limit = end
            if pos == start and limit == end:
                limit = (pos+end)//2
            if limit < end:
                limit = min(range(limit-600, limit+600, 20), key=lambda t: energy(pcm,t))
            retry.extend(decode(pos,limit))
            pos = limit
        if retry and loop_start(retry) is None:
            return retry
    warnings.append(start)
    return first


def recognize(dll, path, lang, pcm, vad_path=None, *, gpu=False):
    P, I, S = c.c_void_p, c.c_int, c.c_char_p
    def fn(name, ret, *args):
        f = getattr(dll, 'whisper_'+name)
        f.restype, f.argtypes = ret,args
        return f
    assert c.sizeof(Params)==304 and Params.language.offset==104 and Params.length.offset==40
    assert Params.progress.offset == 176
    assert (Params.vad.offset, Params.vad_path.offset, Params.vad_params.offset) == (268,272,280)
    if lang!='auto' and fn('lang_id',I,S)(lang.encode())<0:
        raise ValueError('Unknown language • enter a code such as sv, en, pl or auto')
    logtype = c.CFUNCTYPE(None,I,S,P)
    logs = []
    @logtype
    def log(level, msg, user):
        logs.append(msg.decode(errors='replace'))
    dll._log_callback=log
    fn('log_set',None,logtype,P)(log,None)
    cp = fn('context_default_params_by_ref',c.POINTER(Context))()
    backend = 'Whisper Vulkan' if gpu else 'Whisper CPU'
    cp.contents.gpu = gpu
    status(backend + ' • loading model')
    ctx = fn('init_from_file_with_params',P,S,Context)(str(path).encode(),cp.contents)
    fn('free_context_params',None,P)(cp)
    if not ctx:
        raise RuntimeError('Failed to load the model • check GPU memory and driver' if gpu else 'Whisper CPU • failed to load the model')
    pp = fn('full_default_params_by_ref',c.POINTER(Params),I)(0)
    try:
        logtext=''.join(logs)
        if gpu and (not re.search('using Vulkan[0-9]* backend',logtext,re.I) or 'failed to initialize Vulkan' in logtext):
            raise RuntimeError('Vulkan failed to start • check the GPU driver')
        p=pp.contents
        p.language, p.inc, p.best = lang.encode(),0,1
        p.flags[:] = [False,True,False,False,False,False,False,False]
        p.tokens,p.length,p.split=True,1,True
        p.vad = vad_path is not None
        if p.vad:
            p.vad_path = str(vad_path).encode()
            p.vad_params.speech_ms = 150
            p.vad_params.pad_ms = 120
        full=fn('full',I,P,Params,P,I)
        count=fn('full_n_segments',I,P)
        text=fn('full_get_segment_text',S,P,I)
        t0=fn('full_get_segment_t0',c.c_int64,P,I)
        t1=fn('full_get_segment_t1',c.c_int64,P,I)
        # whisper.cpp reports progress within each call to whisper_full.
        @c.CFUNCTYPE(None,P,P,I,P)
        def progress(ctx, state, percent, user):
            done = chunk_start + (chunk_end-chunk_start)*percent/100
            try:
                status(f'{backend} • {min(99, int(done*100/total))}%')
            except OSError:
                pass
        p.progress = c.cast(progress,P).value
        chunk_start = chunk_end = 0

        def decode(pos, end):
            nonlocal chunk_start, chunk_end
            chunk_start, chunk_end = pos, end
            result=[]
            samples=(c.c_float*((end-pos)*16)).from_buffer(pcm,pos*64)
            try:
                if full(ctx,p,samples,len(samples)):
                    raise RuntimeError('Whisper processing failed')
            finally:
                del samples
            for i in range(count(ctx)):
                raw=text(ctx,i).decode(errors='replace')
                a=max(pos,pos+10*t0(ctx,i))
                b=min(end,pos+10*t1(ctx,i))
                if raw.strip() and a<end:
                    result.append((a,max(a+1,b),raw))
            return result
        warnings=[]
        words=[]
        pos=0
        total=len(pcm)//64
        while pos<total:
            status('Silero VAD • analyzing speech' if p.vad else backend + ' • transcribing')
            end=min(total,pos+120000)
            if total-end<3000:
                end=total
            else:
                end=min(range(end-2500,end,20),key=lambda t:energy(pcm,t))
            words.extend(checked_chunk(decode, pcm, pos, end, warnings))
            pos=end
        if warnings:
            (ROOT/'loops.json').write_text(json.dumps(warnings), encoding='utf8')
        return words
    finally:
        fn('free_params',None,P)(pp)
        fn('free',None,P)(ctx)
        fn('log_set',None,P,P)(None,None)


def energy(pcm,t):
    samples=memoryview(pcm)[t*64:(t+10)*64].cast('f')
    return sum(abs(x) for x in samples)/max(len(samples),1)


def edge(pcm,t,start):
    # Only adjust nearby boundaries with a clear quiet-to-loud transition.
    times=list(range(max(0,t-350),min(len(pcm)//64-10,t+350),10))
    if len(times)<10:
        return t
    levels=[energy(pcm,x) for x in times]
    ordered=sorted(levels)
    low,high=ordered[len(times)//6],ordered[-len(times)//6]
    if high<max(0.001,low*3):
        return t
    cut=low+(high-low)*0.27
    candidates=[]
    for i in range(4,len(times)-4):
        pre=sum(v>cut for v in levels[i-4:i])
        post=sum(v>cut for v in levels[i:i+4])
        if (pre==0 and post>=3) if start else (post==0 and pre>=3):
            candidates.append(times[i])
    return min(candidates,key=lambda x:abs(x-t),default=t)


def caption_text(raw):
    # Only new transcripts. Preserve negative numbers and internal hyphens.
    return re.sub(r'(?m)^[^\S\n]*[-‐‑‒–—―−]+[^\S\n]*(?=[^\s\d])', '', raw.strip()).strip()


def captions(words,pcm,turns=()):
    blocks=[]
    previous=None
    index=0
    for a,b,raw in words:
        while index<len(turns) and turns[index][1]<=a:
            index+=1
        overlaps={}
        j=index
        while j<len(turns) and turns[j][0]<b:
            start,end,speaker=turns[j]
            duration=min(end,b)-max(start,a)
            if duration>0:
                overlaps[speaker]=overlaps.get(speaker,0)+duration
            j+=1
        who=max(overlaps,key=overlaps.get,default=None)
        change=previous and who and previous!=who
        if who:
            previous=who
        if not blocks or change or a-blocks[-1][1]>450 or b-blocks[-1][0]>6000 or len(blocks[-1][2])+len(raw)>76 or re.search(r'[.!?…]$',blocks[-1][2].rstrip()):
            blocks.append([a,b,raw])
        else:
            blocks[-1][1]=max(b,blocks[-1][1])
            blocks[-1][2]+=raw
    result=[]
    for a,b,raw in blocks:
        left=max(result[-1][1] if result else 0,edge(pcm,a,True))
        right=min(len(pcm)//64,max(left+100,edge(pcm,b,False)))
        text = caption_text(raw)
        if right-left>=10 and text:
            result.append([left,right,text])
    return result


def voice_over(words, pcm, turns):
    """Use speaker turns for outer boundaries, Whisper for sentence breaks."""
    blocks = []
    cursor = 0
    for a, b, raw in words:
        while cursor < len(turns) and turns[cursor][1] <= a:
            cursor += 1
        best, turn = 0, None
        for j in range(cursor, len(turns)):
            start, end, _ = turns[j]
            if start >= b:
                break
            overlap = min(end, b) - max(start, a)
            if overlap > best:
                best, turn = overlap, j
        if blocks:
            prev = blocks[-1]
            gap = a - prev[1]
            # Do not let an unassigned prefix in a pause inherit the last speaker.
            if (turn == prev[3] and gap <= 1500
                    and not re.search(r'[.!?…][”»"’)]*$', prev[2].rstrip())):
                prev[1] = max(prev[1], b)
                prev[2] += raw
                continue
        blocks.append([a, b, raw, turn])

    def continues(left, right):
        text = left[2].rstrip()
        following = right[2].lstrip()
        return (right[0] - left[1] <= 1500 and following
                and not re.search(r'[.!?…][”»"’)]*$', text)
                and not following.startswith(('…', '...', '-', '–', '—'))
                and (following[0].islower() or text.endswith(',')))

    # Reattach short unvoiced fragments only when the sentence indicates
    # which neighbour they belong to. Never cross a known speaker change.
    groups = []
    for i, block in enumerate(blocks):
        a, b, raw, turn = block
        if turn is None and b - a <= 1500 and len(raw.strip()) <= 32:
            left = groups[-1] if groups else None
            right = blocks[i+1] if i+1 < len(blocks) else None
            before = left and left[4] is not None and continues(left, block)
            after = right and right[3] is not None and continues(block, right)
            if after and not before:
                turn = right[3]
            elif before and not after:
                turn = left[4]
            elif before and after and turns[left[4]][2] == turns[right[3]][2]:
                turn = left[4]
        if groups and turn is not None:
            prev = groups[-1]
            last = prev[4]
            if (last is not None and turns[last][2] == turns[turn][2]
                    and (turn == last or turn == last + 1) and continues(prev, block)):
                prev[1] = max(prev[1], b)
                prev[2] = prev[2].rstrip() + ' ' + raw.lstrip()
                prev[4] = turn
                continue
        groups.append([a, b, raw, turn, turn])

    result = []
    total = len(pcm) // 64
    for i, (a, b, raw, first, last) in enumerate(groups):
        # A long turn can contain several sentences. Only its first and last
        # sentence inherit the corresponding external boundary.
        if first is not None and (not i or groups[i-1][4] != first):
            start = turns[first][0]
            if i:
                start = max(start, groups[i-1][1])
        else:
            start = edge(pcm, a, True)
        if last is not None and (i+1 == len(groups) or groups[i+1][3] != last):
            end = turns[last][1]
            if i+1 < len(groups):
                end = min(end, groups[i+1][0])
        else:
            end = edge(pcm, b, False)
        start = max(result[-1][1] if result else 0, start)
        end = min(total, max(start+10, end))
        text = caption_text(raw)
        if text and end > start:
            result.append([start, end, text])
    return result


def normalize(text):
    return re.findall(r'\w+',re.sub(r'\{[^}]*\}|\[[^]]*\]', '', text).casefold())


def align(rows, words, pcm):
    # Prefer locally matching words. With translated cues only refine nearby sound edges.
    tokens=[(a,b,w) for a,b,raw in words for w in normalize(raw)]
    starts=[a for a,_,_ in tokens]
    result=[]
    for i,(a,b,raw) in enumerate(rows):
        if not i%100:
            status(f'Aligning {i+1}/{len(rows)}')
        target=normalize(raw)
        if not target or raw.strip().startswith('(') and raw.strip().endswith(')'):
            result.append([a,b,raw])
            continue
        left,right=a,b
        best=0
        if 2<=len(target)<=60:
            for j in range(bisect_left(starts,a-5000),bisect_left(starts,a+5001)):
                if tokens[j][2]!=target[0]:
                    continue
                for n in range(max(2,len(target)-2),len(target)+3):
                    part=tokens[j:j+n]
                    if len(part)!=n or part[-1][2]!=target[-1] or abs(part[-1][1]-b)>5000:
                        continue
                    score=SequenceMatcher(None,target,[x[2] for x in part]).ratio()
                    rank=score-(abs(part[0][0]-a)+abs(part[-1][1]-b))/100000
                    if score>=0.8 and rank>best:
                        best,left,right=rank,part[0][0],part[-1][1]
        left,right=edge(pcm,left,True),edge(pcm,right,False)
        if (right-left<150 or right>len(pcm)//64 or
                (i and left<result[-1][1]) or
                (i+1<len(rows) and right>rows[i+1][0])):
            left,right=a,b
        result.append([left,right,raw])
    return result


def load_runtime(cache, gpu):
    if gpu:
        archive=fetch(cache,'vulkan-1.9.1.zip',RUNTIME,SHA)
        with zipfile.ZipFile(archive) as z:
            for name in z.namelist():
                if name.startswith('build/win-x64/') and name.endswith('.dll'):
                    z.extract(name,ROOT)
        status('Loading Vulkan • drivers and Visual C++ x64 required')
        # A native crash may terminate Python before it can report an exception.
        (ROOT / 'whisper-gpu.active').touch()
        return c.CDLL(str(ROOT/'build/win-x64/whisper.dll'))

    url = f'https://api.nuget.org/v3-flatcontainer/whisper.net.runtime/{VERSION}/whisper.net.runtime.{VERSION}.nupkg'
    archive = fetch(cache, 'cpu-1.9.1.zip', url, 'b5224f0dad44d5eb8233e5d83f4333a8a3fccadc77095f50f361f06d65e0736b', 18482556)
    if os.name == 'nt':
        status('Loading Whisper CPU')
        # Never mix Vulkan and CPU DLLs in the same directory.
        folder = ROOT / 'cpu'
        with zipfile.ZipFile(archive) as z:
            for name in z.namelist():
                if name.startswith('build/win-x64/') and name.endswith('.dll'):
                    z.extract(name, folder)
        return c.CDLL(str(folder/'build/win-x64/whisper.dll'))

    system = {'linux': 'linux', 'darwin': 'macos'}[sys.platform]
    arch = {'x86_64': 'x64', 'amd64': 'x64', 'arm64': 'arm64', 'aarch64': 'arm64'}[platform.machine().lower()]
    prefix = f'build/{system}-{arch}/'
    ext = '.so' if system == 'linux' else '.dylib'
    # Package names lack the version suffixes from the ELF SONAMEs.
    # Load dependencies in order before resolving libwhisper.
    deps = []
    with zipfile.ZipFile(archive) as z:
        for lib in ['base', 'cpu', 'blas', 'metal', '']:
            name = prefix + 'libggml-' + (lib + '-' if lib else '') + 'whisper' + ext
            if name in z.namelist():
                deps.append(c.CDLL(z.extract(name, ROOT), mode=c.RTLD_GLOBAL))
        runtime = c.CDLL(z.extract(prefix + 'libwhisper' + ext, ROOT))
    runtime._dependencies = deps
    return runtime


def main():
    cache,model,lang=sys.argv[1:4]
    cache=Path(cache)
    cache.mkdir(parents=True,exist_ok=True)
    path=model_path(cache,model,lang)
    if '.en' in path.stem.lower():
        lang='en'
    vad_path = None
    if '--vad' in sys.argv[4:]:
        name = 'ggml-silero-v6.2.0.bin'
        vad_path = fetch(cache, name,
            'https://huggingface.co/ggml-org/whisper-vad/resolve/9ffd54a1e1ee413ddf265af9913beaf518d1639b/'+name,
            '2aa269b785eeb53a82983a20501ddf7c1d9c48e33ab63a41391ac6c9f7fb6987', 885098)
    gpu = os.name == 'nt' and '--cpu' not in sys.argv[4:]
    with (ROOT/'audio.raw').open('rb') as f, mmap.mmap(f.fileno(),0,access=mmap.ACCESS_COPY) as pcm:
        dll = load_runtime(cache, gpu)
        words = recognize(dll, path, lang, pcm, vad_path, gpu=gpu)
        if gpu:
            (ROOT / 'whisper-gpu.active').unlink(missing_ok=True)
        source=ROOT/'align.json'
        if not words:
            raise ValueError('No speech detected')
        if '--voxrex32' in sys.argv:
            import runpy
            refine = runpy.run_path(str(ROOT / 'voxrex.py'))['refine']
            words = refine(words, pcm, cache, fetch, status)
        turns=ROOT/'turns.json'
        if source.exists():
            rows=align(json.loads(source.read_bytes()),words,pcm)
        else:
            segment = voice_over if "--voice-over" in sys.argv[4:] else captions
            rows=segment(words,pcm,json.loads(turns.read_bytes()) if turns.exists() else [])
    if not rows:
        raise ValueError('No speech detected')
    (ROOT/'speech.json').write_text(json.dumps(rows),encoding='utf8')


if __name__=='__main__':
    try:
        main()
    except Exception as e:
        status(f'Whisper • {type(e).__name__} • {str(e)[:170]}')
        sys.exit(1)
