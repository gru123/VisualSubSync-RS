"""Record a fingerprint of runtime dependencies and the executable's ZIP range."""
import hashlib
import json
from pathlib import Path
import struct
import sys
import zipfile

def fingerprint(root):
    digest = hashlib.sha256()
    for path in sorted(root.rglob("*"), key=lambda p: p.as_posix()):
        name = path.relative_to(root).as_posix()
        if (not path.is_file() or name.startswith(("docs/", "licenses/"))
                or name in {"vss-dark.exe", "REVISION.txt", "runtime.sha256"}
                or name.endswith(".md")):
            continue
        digest.update(name.encode() + b"\0")
        with path.open("rb") as f:
            digest.update(hashlib.file_digest(f, "sha256").digest())
    return digest.hexdigest()

def manifest(path):
    with zipfile.ZipFile(path) as z, path.open("rb") as f:
        exe = z.getinfo("vss-dark.exe")
        if exe.compress_type != zipfile.ZIP_DEFLATED:
            raise ValueError("Expected Deflate")
        f.seek(exe.header_offset + 26)
        offset = exe.header_offset + 30 + sum(struct.unpack("<HH", f.read(4)))
        return dict(offset=offset, size=exe.compress_size,
                    sha=hashlib.sha256(z.read(exe)).hexdigest(),
                    runtime=z.read("runtime.sha256").decode().strip())

if __name__ == "__main__":
    path = Path(sys.argv[1])
    if path.is_dir():
        (path / "runtime.sha256").write_text(fingerprint(path), encoding="ascii")
    else:
        print("<!-- vss-x64 " + json.dumps(manifest(path)) + " -->")
