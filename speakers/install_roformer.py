"""Install a verified Windows x64 stems.cpp runtime and the Kim model."""
import runpy
import sys
import tempfile
import zipfile
from pathlib import Path

worker = runpy.run_path(str(Path(__file__).with_name('transcribe.py')))
fetch, status = worker['fetch'], worker['status']
VERSION = 'v0.1.10'
BASE = f'https://github.com/betweentwomidnights/stems.cpp/releases/download/{VERSION}'
PACKAGES = {
    'core': (4533043, 'c9035e11236725b55feb0eff0e276fc1a70bc1c695df35113922150b1f622071'),
    'vulkan': (12477416, '23389d0525b042f48c8f58e59158d14d6c93fd155903bcb7caaf4843c6a25fb8'),
}
MODEL = 'mel_band_roformer_kim-0.2B-v1.0-F32.gguf'
URL = 'https://huggingface.co/thepatch/mel-band-roformer-kim-GGUF/resolve/main/' + MODEL
SHA = 'acefa0d21648549e6a2edb4e2757106961672cb0b45a37f4689dc2537a536e57'
REQUIRED = ('stems-split.exe', 'stems.dll', 'stems-ggml.dll', 'stems-ggml-vulkan.dll')


def install(folder, need_model):
    folder.mkdir(parents=True, exist_ok=True)
    runtime = folder / VERSION
    if not all((runtime / f).is_file() for f in REQUIRED):
        with tempfile.TemporaryDirectory(dir=folder) as temp:
            stage = Path(temp)
            for package, (size, sha) in PACKAGES.items():
                name = f'stems-{VERSION}-windows-x64-{package}.zip'
                archive = fetch(stage, name, f'{BASE}/{name}', sha, size)
                with zipfile.ZipFile(archive) as z:
                    for member in z.namelist():
                        if Path(member).name == member and member != 'stems-server.exe':
                            z.extract(member, stage)
            if not all((stage / f).is_file() for f in REQUIRED):
                raise ValueError('Incomplete stems.cpp package')
            runtime.mkdir(exist_ok=True)
            for item in stage.iterdir():
                if item.suffix != '.zip':
                    item.replace(runtime / item.name)
    if need_model:
        models = folder / 'models'
        models.mkdir(exist_ok=True)
        fetch(models, MODEL, URL, SHA, 912856512)
    status('RoFormer • OK')


if __name__ == '__main__':
    try:
        install(Path(sys.argv[1]), sys.argv[2] == 'model')
    except Exception as exc:
        status(f'RoFormer • {type(exc).__name__} • {str(exc)[:180]}')
        sys.exit(1)
