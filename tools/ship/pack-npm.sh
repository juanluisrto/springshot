#!/usr/bin/env bash
# Packs every npm package in out/npm/ into out/npm/tarballs/ and prints its sizes.
#
#   tools/ship/pack-npm.sh [--dir out/npm]
#
# The tarballs are what tools/ship/publish-npm.sh publishes, so what was
# tested is what goes out. Packages come from tools/ship/package-npm.mjs
# (springshot and springshot-<platform>-<arch>) and tools/ship/build-core.mjs
# (springshot-core). Nothing is published; no network. See docs/NPM.md.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
dir="$root/out/npm"
while [ $# -gt 0 ]; do
  case "$1" in
    --dir) [ $# -ge 2 ] || { echo "pack-npm: --dir needs a value" >&2; exit 2; }; dir="$2"; shift 2 ;;
    -h|--help) sed -n '2,9s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"; exit 0 ;;
    *) echo "pack-npm: unknown argument \"$1\"" >&2; exit 2 ;;
  esac
done
[ -d "$dir" ] || { echo "pack-npm: $dir: not a directory. Run tools/ship/package-npm.mjs and tools/ship/build-core.mjs first." >&2; exit 1; }
dir="$(cd "$dir" && pwd)"

tarballs="$dir/tarballs"
rm -rf "$tarballs"
mkdir -p "$tarballs"

count=0
printf '%-26s %-10s %6s %12s %12s\n' package version files tarball unpacked
for manifest in "$dir"/*/package.json; do
  [ -f "$manifest" ] || continue
  package="$(dirname "$manifest")"
  # --ignore-scripts: none of these packages has scripts, and none may run here.
  json="$(cd "$tarballs" && npm pack "$package" --ignore-scripts --json --loglevel=error)"
  # shellcheck disable=SC2016
  node -e '
    const [p] = JSON.parse(process.argv[1]);
    const mib = (n) => (n >= 1048576 ? (n / 1048576).toFixed(2) + " MiB" : (n / 1024).toFixed(1) + " KiB");
    console.log([p.name.padEnd(26), p.version.padEnd(10), String(p.entryCount).padStart(6), mib(p.size).padStart(12), mib(p.unpackedSize).padStart(12)].join(" "));
    // A platform package is useless if its binary is not executable.
    const bin = p.files.find((f) => /^bin\/springshot$/.test(f.path));
    if (bin && !(bin.mode & 0o111)) {
      console.error(`pack-npm: ${p.name}: bin/springshot is not executable in the tarball (mode ${bin.mode.toString(8)}). Pack on Linux or macOS.`);
      process.exit(1);
    }
  ' "$json"
  count=$((count + 1))
done

[ "$count" -gt 0 ] || { echo "pack-npm: no package found in $dir" >&2; exit 1; }
echo "==> $count tarball(s) in ${tarballs#"$PWD"/}"
