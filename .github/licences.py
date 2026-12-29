# SPDX-FileCopyrightText: 2026 stringwright
# SPDX-License-Identifier: GPL-3.0-or-later

"""Copies the licence texts of every crate the program is built of: licences.py <target> <folder>."""

import json, pathlib, shutil, subprocess, sys

target, to = sys.argv[1], pathlib.Path(sys.argv[2])


def cargo(*words):
    return subprocess.run(["cargo", *words, "--locked"], check=True, capture_output=True, encoding="utf-8").stdout


def texts_in(folder, *held):
    named = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "NOTICES")
    return [at for each in held for at in sorted(folder.glob(each)) if at.is_file() and at.stem.upper().split("-")[0] in named]


built = {tuple(line.split()[:2]) for line in cargo("tree", "-p", "urtext", "-e", "normal", "--prefix", "none", "--target", target).splitlines() if line}
missing = []
for package in json.loads(cargo("metadata", "--format-version", "1"))["packages"]:
    name, version = package["name"], package["version"]
    if (name, "v" + version) not in built:
        continue
    root = pathlib.Path(package["manifest_path"]).parent
    # A crate that wraps a C library keeps its text a folder down.
    texts = texts_in(root, "*", "*/*")
    # One taken by its repository may keep its text at the top of that.
    while not texts and (package["source"] or "").startswith("git+") and not (root / ".git").exists() and root != root.parent:
        root = root.parent
        texts = texts_in(root, "*")
    for text in texts:
        into = to / f"{name}-{version}" / text.relative_to(root)
        into.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(text, into)
    # Our own are under the program's, unless a file of theirs says more.
    if not texts and package["source"]:
        missing.append(f"{name} {version} ({package['license']})")
if missing:
    sys.exit("no licence text beside: " + ", ".join(missing))
