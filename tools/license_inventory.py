"""Run from the repository root with Python 3.11+ and Cargo."""
import json
import subprocess
import tomllib
from pathlib import Path


def cargo(*args):
    return subprocess.check_output(["cargo", *args, "--locked"], text=True)


targets = sorted(f"{arch}-{system}" for arch in ("x86_64", "aarch64")
                 for system in ("apple-darwin", "pc-windows-msvc", "unknown-linux-gnu"))
metadata = json.loads(cargo("metadata", "--format-version", "1", "--all-features"))
licenses = {(p["name"], p["version"]): p["license"] for p in metadata["packages"]}
graphs = []
for target in targets:
    tree = cargo("tree", "--target", target, "-e", "normal,build",
                 "--prefix", "none", "--format", "{p}")
    graphs.append({tuple(line.split()[:2]) for line in tree.splitlines()})

rows = [["crate", "version", "license", *targets]]
for package in tomllib.loads(Path("Cargo.lock").read_text(encoding="utf-8"))["package"]:
    name, version = package["name"], package["version"]
    license_id = licenses.get((name, version))
    if name == "vss-dark" and "source" not in package:
        license_id = "See LICENSE (MIT for original code)"
    if not license_id:
        raise ValueError(f"Check license manually for {name} {version}")
    rows.append([name, version, license_id, *[
        "x" if (name, "v" + version) in graph else "-" for graph in graphs
    ]])
Path("docs/cargo-licenses.tsv").write_text(
    "".join("\t".join(row) + "\n" for row in rows), encoding="utf-8", newline="\n")
