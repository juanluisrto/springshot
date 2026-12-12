#!/usr/bin/env bash
# Writes THIRD-PARTY-LICENSES.txt: the Rust crates that are compiled into the
# springshot binaries (the command-line tool for the five release targets,
# the WebAssembly module), with the licence of each and the licence texts
# those crates ship. The file goes into every release archive and every npm
# package, next to LICENSE and NOTICE.
#
#   tools/third-party-licenses.sh           # rewrite the file
#   tools/third-party-licenses.sh --check   # write nothing; exit 1 when it is stale
#
# Run it after any change to Cargo.lock (a dependency added, removed or
# updated) and commit the result.
#
# The list comes from `cargo tree` (normal dependencies only, per target),
# the texts from the crates' own sources in cargo's registry, which
# `cargo metadata` downloads when they are not there yet. Identical texts are
# printed once. Needs cargo and python3 (standard library only).
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

check=0
for arg in "$@"; do
  case "$arg" in
    --check) check=1 ;;
    -h|--help) sed -n '2,17p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "error: unknown argument $arg (see --help)" >&2; exit 2 ;;
  esac
done

CHECK="$check" python3 - <<'PY'
import json, os, re, subprocess, sys

OUT = "THIRD-PARTY-LICENSES.txt"
CHECK = os.environ["CHECK"] == "1"
# What is distributed: the binary of .github/workflows/release.yml for each
# of its targets, and the module of tools/build-wasm.sh and tools/ship/build-core.mjs.
BUILDS = [
    ("springshot-cli", ["aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-unknown-linux-musl",
                        "aarch64-unknown-linux-musl", "x86_64-pc-windows-msvc"]),
    ("springshot-wasm", ["wasm32-unknown-unknown"]),
]


def run(*cmd):
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        sys.exit(f"error: {' '.join(cmd)} failed:\n{r.stderr.strip()}")
    return r.stdout


packages = {(p["name"], p["version"]): p for p in json.loads(run("cargo", "metadata", "--format-version", "1", "--locked"))["packages"]}

linked = set()
for package, targets in BUILDS:
    for target in targets:
        tree = run("cargo", "tree", "--locked", "-p", package, "-e", "normal", "--target", target, "--prefix", "none", "--format", "{p}")
        for line in tree.splitlines():
            parts = line.split()
            if len(parts) >= 2 and parts[1].startswith("v"):
                linked.add((parts[0], parts[1][1:]))
missing = sorted(k for k in linked if k not in packages)
if missing:
    sys.exit(f"error: cargo tree names packages that cargo metadata does not: {missing}")
# A crate of this workspace has no source (it is a path); everything else is third-party.
third = sorted((k for k in linked if packages[k]["source"]), key=lambda k: (k[0].lower(), k[1]))
if len(third) < 50:
    sys.exit(f"error: only {len(third)} third-party crates found: the dependency tree was not read")

LICENCE_FILE = re.compile(r"^(LICEN[CS]E|COPYING|COPYRIGHT|NOTICE|UNLICEN[CS]E)([-._ ].*)?$", re.I)
E_MAIL = re.compile(r" ?<[^<>@\s]+@[^<>@\s]+>")
texts = {}   # text with whitespace collapsed -> [text as shipped, [(crate, file name), ...]]
no_file = []
for key in third:
    p = packages[key]
    if not p.get("license") and not p.get("license_file"):
        sys.exit(f"error: {key[0]} {key[1]} declares no licence: look at it before shipping it")
    directory = os.path.dirname(p["manifest_path"])
    names = sorted(f for f in os.listdir(directory) if LICENCE_FILE.match(f) and os.path.isfile(os.path.join(directory, f)))
    if p.get("license_file") and os.path.basename(p["license_file"]) not in names and os.path.isfile(os.path.join(directory, p["license_file"])):
        names.append(p["license_file"])
    if not names:
        no_file.append(key)
    for name in names:
        with open(os.path.join(directory, name), encoding="utf-8", errors="replace") as f:
            text = "\n".join(line.rstrip() for line in f.read().replace("\r\n", "\n").split("\n")).strip("\n")
        # This repository holds no e-mail address (AGENTS.md); the names stay.
        text = E_MAIL.sub("", text)
        if not text.strip():
            continue
        entry = texts.setdefault(" ".join(text.split()), [text, []])
        entry[1].append((key, os.path.basename(name)))

rule = "=" * 78
out = [
    "Third-party software in springshot",
    rule,
    "",
    "The springshot binaries (the command-line tool and the WebAssembly module)",
    "are compiled from springshot's own source, which is under the Apache License",
    "2.0 (see LICENSE), and from the Rust crates listed here. Each crate is used",
    "under the licence named next to it; where a crate offers a choice (\"OR\"),",
    "springshot uses it under any one of the licences offered. The licence texts",
    "that the crates ship follow the list. A few of the crates are only used while",
    "building (procedural macros) and leave no code in the binaries; they are",
    "listed all the same.",
    "",
    "The texts are the crates' own, with one change: an e-mail address after a",
    "copyright holder's name is left out.",
    "",
    "The fonts, the icons and the example photo are not crates: see NOTICE.",
    "",
    "This file is generated by tools/third-party-licenses.sh from Cargo.lock.",
    "Do not edit it.",
    "",
    "",
    f"Crates ({len(third)})",
    rule,
    "",
]
width = max(len(f"{n} {v}") for n, v in third)
for key in third:
    p = packages[key]
    licence = p.get("license") or f"see {os.path.basename(p['license_file'])} below"
    out.append(f"{key[0] + ' ' + key[1]:<{width}}  {licence}")
    if p.get("repository"):
        out.append(f"{'':<{width}}  {p['repository']}")
if no_file:
    out += ["", "These crates ship no licence file of their own; their licence is the one named above:",
            "  " + ", ".join(f"{n} {v}" for n, v in no_file)]
out += ["", "", "Licence texts", rule]
for _, (text, users) in sorted(texts.items(), key=lambda item: (item[1][1][0][0][0].lower(), item[1][1][0][0][1], item[1][1][0][1].lower())):
    out += ["", "-" * 78]
    line = "From: "
    for i, ((name, version), fname) in enumerate(users):
        piece = f"{name} {version} ({fname})" + (", " if i + 1 < len(users) else "")
        if len(line) + len(piece.rstrip()) > 78:
            out.append(line.rstrip())
            line = "      "
        line += piece
    out += [line.rstrip(), "-" * 78, "", text]
document = "\n".join(out) + "\n"

if re.search(r"[\w.+-]+@[\w-]+\.[\w.-]+", document):
    sys.exit("error: an e-mail address is left in the text: " + re.search(r"[\w.+-]+@[\w-]+\.[\w.-]+", document).group(0))
# No path of the machine that ran this may be in the file.
for marker in (os.path.expanduser("~"), os.getcwd()):
    if marker and marker != "/" and marker in document:
        sys.exit(f"error: the text contains the local path {marker}")

try:
    with open(OUT, encoding="utf-8") as f:
        current = f.read()
except FileNotFoundError:
    current = None
if CHECK:
    if current != document:
        print(f"  {OUT} is stale: run tools/third-party-licenses.sh", file=sys.stderr)
        sys.exit(1)
    print(f"{OUT} is up to date: {len(third)} crates, {len(texts)} licence texts")
else:
    if current != document:
        with open(OUT, "w", encoding="utf-8", newline="\n") as f:
            f.write(document)
    print(f"{'wrote' if current != document else 'unchanged:'} {OUT}: {len(third)} crates, {len(texts)} licence texts, {len(document.encode())} bytes")
PY
