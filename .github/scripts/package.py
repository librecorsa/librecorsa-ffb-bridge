# SPDX-License-Identifier: LicenseRef-MIT-Credit
"""Zips a release build: the binary, the licence, the notices, the udev rules and the licence files
of the crates built into it.

    python .github/scripts/package.py <target triple> <version>
"""

import json
import pathlib
import subprocess
import sys
import zipfile

NAME = "librecorsa-ffb-bridge"
FILES = ["LICENSE", "THIRD_PARTY_NOTICES.md", "CREDITS.md", "contrib/99-racing-wheels.rules"]
LICENCE_PREFIXES = ("license", "licence", "copying", "notice", "unlicense")


def linked_crates(target):
    """The third-party packages that end up in the binary: normal dependencies only."""
    out = subprocess.check_output(
        ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target]
    )
    meta = json.loads(out)
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo = [p["id"] for p in meta["packages"] if p["name"] == "ffb-bridge"]
    seen = set()
    while todo:
        package = todo.pop()
        if package in seen:
            continue
        seen.add(package)
        for dep in nodes[package]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                todo.append(dep["pkg"])
    return sorted(
        (packages[i] for i in seen if packages[i]["source"]), key=lambda p: (p["name"], p["version"])
    )


def main():
    target, version = sys.argv[1], sys.argv[2]
    exe = NAME + (".exe" if "windows" in target else "")
    binary = pathlib.Path("target", target, "release", exe)
    folder = f"{NAME}-{version}-{target}"
    dist = pathlib.Path("dist")
    dist.mkdir(exist_ok=True)
    with zipfile.ZipFile(dist / f"{folder}.zip", "w", zipfile.ZIP_DEFLATED, strict_timestamps=False) as z:  # crate files can date from 1970
        z.write(binary, f"{folder}/{exe}")
        for name in FILES:
            z.write(name, f"{folder}/{name}")
        for package in linked_crates(target):
            crate = f"{folder}/licenses/{package['name']}-{package['version']}"
            source = pathlib.Path(package["manifest_path"]).parent
            found = [
                f for f in sorted(source.iterdir()) if f.is_file() and f.name.lower().startswith(LICENCE_PREFIXES)
            ]
            for f in found:
                z.write(f, f"{crate}/{f.name}")
            if not found:
                # The crate ships no licence file: say what it declares
                z.writestr(
                    f"{crate}/LICENSE.txt",
                    f"{package['name']} {package['version']}\nLicence: {package['license']}\n"
                    f"Authors: {', '.join(package['authors'])}\nSource: {package['repository']}\n",
                )
    print(dist / f"{folder}.zip")


if __name__ == "__main__":
    main()
