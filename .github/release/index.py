"""Adds packed crates to a registry's index, which says what there is of each and where cargo gets it.

    python3 index.py <index> <workspace> <crate files...>

The index is a folder of plain files, as cargo's sparse protocol reads them:
https://doc.rust-lang.org/cargo/reference/registry-index.html
"""

import hashlib
import json
import pathlib
import subprocess
import sys

CRATES_IO = "https://github.com/rust-lang/crates.io-index"


def place(name):
    name = name.lower()
    if len(name) < 3:
        return f"{len(name)}/{name}"
    return f"3/{name[0]}/{name}" if len(name) == 3 else f"{name[:2]}/{name[2:4]}/{name}"


def dependency(own, home):
    # Cargo leaves crates.io out, and an index leaves itself out.
    registry = own["registry"] or CRATES_IO
    is_home = registry.rstrip("/").endswith("/" + home)
    renamed = own["rename"]
    return {
        "name": renamed or own["name"],
        "req": own["req"],
        "features": own["features"],
        "optional": own["optional"],
        "default_features": own["uses_default_features"],
        "target": own["target"],
        "kind": own["kind"] or "normal",
        "registry": None if is_home else registry,
        "package": own["name"] if renamed else None,
    }


def entry(package, file):
    [home] = package["publish"]
    deps = package["dependencies"]
    # Those without a version are only for tests in the workspace, and aren't packed.
    lost = [own["name"] for own in deps if own["req"] == "*"]
    if any(own["kind"] != "dev" for own in deps if own["name"] in lost):
        raise SystemExit(f"{package['name']} needs a version of {', '.join(lost)}")
    return {
        "name": package["name"],
        "vers": package["version"],
        "deps": [dependency(own, home) for own in deps if own["name"] not in lost],
        "cksum": hashlib.sha256(file.read_bytes()).hexdigest(),
        "features": {},
        "features2": package["features"],
        "yanked": False,
        "links": package["links"],
        "rust_version": package["rust_version"],
        "v": 2,
    }


def main(index, workspace, files):
    command = ["cargo", "metadata", "--no-deps", "--format-version=1"]
    found = json.loads(subprocess.check_output(command, cwd=workspace))["packages"]
    packages = {f"{own['name']}-{own['version']}.crate": own for own in found}
    for file in map(pathlib.Path, files):
        own = entry(packages[file.name], file)
        path = pathlib.Path(index, place(own["name"]))
        lines = path.read_text().splitlines() if path.exists() else []
        # What was released stays as it was: builds rely on it.
        if any(json.loads(line)["vers"] == own["vers"] for line in lines):
            raise SystemExit(f"{file.name} is released already")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("\n".join([*lines, json.dumps(own, separators=(",", ":"))]) + "\n")
        print(f"added {file.name}")


main(sys.argv[1], sys.argv[2], sys.argv[3:])
