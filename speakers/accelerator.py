import sys
used=set()
"""Optional per-stage ONNX Runtime DirectML benchmark for the embedding CNN."""
from time import perf_counter as clock
from statistics import median
import io

import json
from pathlib import Path
CACHE=Path(sys.argv[3])/"benchmark.json"

def install(pipeline,retest=False,force=False):
    import torch
    import numpy as np
    import onnxruntime as ort
    if "DmlExecutionProvider" not in ort.get_available_providers():
        raise RuntimeError("DmlExecutionProvider unavailable")
    model=pipeline._embedding.model_
    stages=[]
    for name,m in model.named_modules():
        if isinstance(m,torch.nn.Sequential) and sum(isinstance(c,torch.nn.Conv2d) for c in m.modules())>=3:
            if not any(name.startswith(p+".") for p,_ in stages):
                stages.append((name,m))
    if not stages: raise RuntimeError("No compatible CNN stages found")
    key=[torch.__version__,ort.__version__,str(type(model)),[n for n,_ in stages]]
    records={}
    if not retest and not force:
        if CACHE.exists():
            try:
                saved=json.loads(CACHE.read_text(encoding="utf8"))
                if saved["key"]==key: records=saved["layers"]
            except (OSError,ValueError,KeyError,TypeError): pass
    def persist():
        try:
            tmp=CACHE.with_suffix(".tmp")
            tmp.write_text(json.dumps(dict(key=key,layers=records),indent=2),encoding="utf8")
            tmp.replace(CACHE)
        except OSError as e: print("Benchmark cache:",e)
    print("DirectML:", "saved choices + quick check" if records else "benchmark",flush=True)
    persist()

    def wrap(name,m):
        choice=records.get(name,{}).get("device")
        if choice=="CPU":
            print(name,"CPU (saved)")
            return
        original=m.forward
        session=None
        def run(x):
            arr=x.detach().contiguous().numpy()
            return torch.from_numpy(session.run(None,{"x":arr})[0])
        def accelerated(x):
            try:
                value=run(x)
                used.add(name)
                return value
            except Exception as exc:
                print(name,"DirectML stopped, using CPU:",exc)
                m.forward=original
                return original(x)
        def trial(*args,**kwargs):
            nonlocal session
            m.forward=original
            if len(args)!=1 or kwargs: return original(*args,**kwargs)
            x=args[0]
            if x.ndim!=4 or x.shape[0]<2 or x.shape[-1]<3:
                m.forward=trial
                return original(x)
            quick=choice=="GPU"
            sample=x[:1] if quick else x
            baseline=original(sample)
            try:
                print("Checking" if quick else "Benchmarking",name,flush=True)
                buf=io.BytesIO()
                torch.onnx.export(m,x[:1],buf,opset_version=17,dynamo=False,
                    input_names=["x"],output_names=["y"],
                    dynamic_axes={"x":{0:"batch"},"y":{0:"batch"}})
                opt=ort.SessionOptions()
                opt.enable_mem_pattern=False
                opt.intra_op_num_threads=1
                opt.execution_mode=ort.ExecutionMode.ORT_SEQUENTIAL
                opt.add_session_config_entry("session.disable_cpu_ep_fallback","1")
                session=ort.InferenceSession(buf.getvalue(),sess_options=opt,providers=["DmlExecutionProvider"])
                session.disable_fallback()
                if session.get_providers()[0]!="DmlExecutionProvider": raise RuntimeError("CPU fallback")
                y=run(sample)
                if y.shape!=baseline.shape or not torch.isfinite(y).all(): raise ValueError("Invalid GPU result")
                err=float((y-baseline).norm()/baseline.norm().clamp_min(1e-8))
                if not err<0.0005: raise ValueError(f"Relative error {err}")
                if quick:
                    m.forward=accelerated
                    print(name,"GPU (verified)")
                    return accelerated(x)
                def measure(fn):
                    start=clock()
                    fn(x)
                    return clock()-start
                timings=[(measure(original),measure(run)) for _ in range(3)]
                cpu,gpu=map(median,zip(*timings))
                if force or gpu<cpu*.9: m.forward=accelerated
                records[name]=dict(cpu=cpu,gpu=gpu,error=err,device="GPU" if m.forward is accelerated else "CPU")
                if not force: persist()
                print(f"{name}: CPU {cpu:.3f}s | DirectML {gpu:.3f}s | error {err:.2g} |", "GPU" if m.forward is accelerated else "CPU",flush=True)
            except Exception as e:
                print(name,"CPU:",str(e)[:350])
            if m.forward is not accelerated: session=None
            return original(x) if quick else baseline
        m.forward=trial
    for name,m in stages: wrap(name,m)
