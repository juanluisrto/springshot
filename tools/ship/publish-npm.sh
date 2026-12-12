#!/usr/bin/env bash
# Publishes the npm packages of springshot from out/npm/tarballs/.
#
#   tools/ship/publish-npm.sh                 a dry run: checks everything, publishes nothing
#   tools/ship/publish-npm.sh --yes           publishes for real
#
#   --yes               publish. Without it (or with --dry-run) nothing leaves the machine.
#   --dry-run           force a dry run, even with --yes
#   --tag <dist-tag>    npm dist-tag, default "latest". A prerelease version
#                       (1.2.3-rc.1) needs an explicit tag other than "latest".
#   --only cli|core     only the CLI packages (springshot and the five
#                       platform packages) or only springshot-core
#   --dir <dir>         default: out/npm
#   --no-links          do not check the links the packages carry (see below)
#   -- <args>           passed to every `npm publish` (for example --otp 123456, --provenance)
#
# Order: the platform packages, then springshot (which depends on them at the
# exact same version), then springshot-core. It stops at the first failure,
# so springshot is never published before its binaries. A package whose
# version is already on the registry is skipped, so a run that stopped half
# way can be repeated.
#
# It refuses to run when a package or its tarball is missing, when versions
# disagree, or when a tarball is not the one made from the package directory.
#
# Links: a published README cannot be corrected, so every http(s) link in the
# manifests, READMEs, type declarations and scripts of the tarballs is
# fetched with curl and must answer 200 (links to the packages' own pages on
# npm and jsDelivr, which do not exist before the first publish, are left
# out). A real run refuses to publish when one does not; a dry run lists
# them, goes on, and exits 1 at the end. Site links that are dead because the
# site lives elsewhere are fixed by generating the packages again with
# SITE_URL set (docs/NPM.md). --no-links skips the check (no network).
#
# Authentication is npm's own: the script reads no token and takes none as
# an argument. npm finds it in its configuration: the file named by
# NPM_CONFIG_USERCONFIG, or ~/.npmrc after `npm login`. The script never
# prints the configuration. See docs/NPM.md.
set -euo pipefail

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
dir="$root/out/npm"
yes=0
dry=0
tag=""
only="all"
links=1
extra=()

die() { echo "publish-npm: $*" >&2; exit 1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --yes) yes=1; shift ;;
    --dry-run) dry=1; shift ;;
    --tag) [ $# -ge 2 ] || die "--tag needs a value"; tag="$2"; shift 2 ;;
    --only) [ $# -ge 2 ] || die "--only needs a value"; only="$2"; shift 2 ;;
    --dir) [ $# -ge 2 ] || die "--dir needs a value"; dir="$2"; shift 2 ;;
    --no-links) links=0; shift ;;
    --) shift; extra=("$@"); break ;;
    -h|--help) sed -n '2,38s/^# \{0,1\}//p' "${BASH_SOURCE[0]}"; exit 0 ;;
    *) die "unknown argument \"$1\" (see --help)" ;;
  esac
done
case "$only" in all|cli|core) ;; *) die "--only takes cli or core" ;; esac
# A dry run unless --yes, and --dry-run always wins.
if [ "$yes" -ne 1 ]; then dry=1; fi
for arg in ${extra[@]+"${extra[@]}"}; do
  case "$arg" in
    --dry-run|--dry-run=*|--no-dry-run|--tag|--tag=*|--access|--access=*)
      die "\"$arg\" cannot be passed after --: use this script's own options" ;;
    *authToken*|*_auth*|*//*:*) die "no credentials on the command line: npm reads them from its configuration" ;;
  esac
done

[ -d "$dir" ] || die "$dir: not a directory. Run tools/ship/package-npm.mjs, tools/ship/build-core.mjs and tools/ship/pack-npm.sh first."
dir="$(cd "$dir" && pwd)"
tarballs="$dir/tarballs"

platforms=(springshot-darwin-arm64 springshot-darwin-x64 springshot-linux-arm64 springshot-linux-x64 springshot-windows-x64)
packages=()
case "$only" in
  all) packages=("${platforms[@]}" springshot springshot-core) ;;
  cli) packages=("${platforms[@]}" springshot) ;;
  core) packages=(springshot-core) ;;
esac

# ---------------------------------------------------------------- checks

field() { # field <package.json> <js expression on p>
  node -e 'const p = JSON.parse(require("fs").readFileSync(process.argv[1], "utf8")); const v = eval(process.argv[2]); if (v !== undefined && v !== null) console.log(v);' "$1" "$2"
}

version=""
problems=0
problem() { echo "publish-npm: $*" >&2; problems=$((problems + 1)); }

for name in "${packages[@]}"; do
  manifest="$dir/$name/package.json"
  if [ ! -f "$manifest" ]; then
    problem "$name: not in $dir (no package.json)"
    continue
  fi
  got_name="$(field "$manifest" p.name)"
  got_version="$(field "$manifest" p.version)"
  [ "$got_name" = "$name" ] || problem "$name: its package.json is named \"$got_name\""
  [ "$(field "$manifest" 'p.private === true')" != "true" ] || problem "$name: marked private"
  if [ -z "$version" ]; then
    version="$got_version"
  elif [ "$got_version" != "$version" ]; then
    problem "versions disagree: $name is $got_version, ${packages[0]} is $version"
  fi

  tarball="$tarballs/$name-$got_version.tgz"
  if [ ! -f "$tarball" ]; then
    problem "$name: tarball missing: ${tarball#"$root"/} (run tools/ship/pack-npm.sh)"
    continue
  fi
  # The tarball must be the one packed from this directory.
  if ! tar -xzOf "$tarball" package/package.json | cmp -s - "$manifest"; then
    problem "$name: the tarball's package.json differs from $name/package.json (run tools/ship/pack-npm.sh again)"
  fi
  # Listed once: with pipefail, `tar | grep -q` fails when grep stops reading early.
  listing="$(tar -tzf "$tarball")"
  has() { grep -qx "package/$1" <<<"$listing"; }
  case "$name" in
    springshot-core)
      for f in springshot_core_bg.wasm springshot_core.js springshot_core.cjs api.js api.cjs browser.js node.js node.cjs index.d.ts index.d.cts; do
        has "$f" || problem "$name: the tarball has no $f"
      done ;;
    springshot)
      has bin/springshot.js || problem "$name: the tarball has no bin/springshot.js" ;;
    *)
      exe="bin/springshot"
      case "$name" in *-windows-*) exe="bin/springshot.exe" ;; esac
      if ! has "$exe"; then
        problem "$name: the tarball has no $exe"
      else
        want="$(field "$manifest" 'p.springshot && p.springshot.sha256')"
        have="$(tar -xzOf "$tarball" "package/$exe" | node -e 'const h = require("crypto").createHash("sha256"); process.stdin.on("data", (d) => h.update(d)).on("end", () => console.log(h.digest("hex")));')"
        [ "$want" = "$have" ] || problem "$name: the binary in the tarball is not the one package-npm.mjs recorded (sha256 $have, expected $want)"
        # What is published comes from the release archives. A binary built
        # here has this machine's paths in it (the cargo home, in panic messages).
        while IFS= read -r home; do
          [ -n "$home" ] || continue
          hits="$(tar -xzOf "$tarball" "package/$exe" | grep -a -c -F "$home/" || true)"
          [ "$hits" = "0" ] || problem "$name: the binary contains paths under $home: it was built on this machine. Package the release archives (tools/ship/package-npm.mjs --archives)."
        done <<<"$(node -e 'const os = require("os"); console.log([...new Set([os.homedir(), os.userInfo().homedir])].filter((h) => h && h.length > 3).join("\n"));')"
        case "$name" in
          *-windows-*) ;;
          *)
            mode="$(tar -tvzf "$tarball" "package/$exe")"
            case "$mode" in -rwx*) ;; *) problem "$name: $exe is not executable in the tarball (pack on Linux or macOS)" ;; esac ;;
        esac
      fi ;;
  esac
done

# springshot must pin exactly the five platform packages at its own version.
if [ "$only" != "core" ] && [ -f "$dir/springshot/package.json" ]; then
  deps="$(field "$dir/springshot/package.json" 'Object.entries(p.optionalDependencies || {}).map(([k, v]) => k + "@" + v).sort().join(" ")')"
  want=""
  for name in "${platforms[@]}"; do want="$want${want:+ }$name@$version"; done
  [ "$deps" = "$want" ] || problem "springshot: optionalDependencies are [$deps], expected [$want]"
fi

[ "$problems" -eq 0 ] || die "$problems problem(s); nothing was published."

case "$version" in
  *-*)
    [ -n "$tag" ] && [ "$tag" != "latest" ] || die "$version is a prerelease: pass --tag <dist-tag> (for example --tag next), not \"latest\"." ;;
esac
[ -n "$tag" ] || tag="latest"
case "$tag" in
  [0-9]*|v[0-9]*) die "\"$tag\" looks like a version, not a dist-tag" ;;
esac

# ------------------------------------------------------------------- links

# Prints "<url><TAB><where it is written>" for every link in the text files
# of the tarballs that are about to be published.
list_links() {
  local scratch name
  scratch="$(mktemp -d)"
  for name in "${packages[@]}"; do
    mkdir -p "$scratch/$name"
    tar -xzf "$tarballs/$name-$version.tgz" -C "$scratch/$name" \
      --exclude='*.wasm' --exclude='package/bin/springshot' --exclude='package/bin/springshot.exe'
  done
  node -e '
    const fs = require("fs"), path = require("path");
    const top = process.argv[1], found = new Map();
    const walk = (dir) => {
      for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
        const file = path.join(dir, entry.name);
        if (entry.isDirectory()) walk(file);
        // Not LICENSE and NOTICE: third-party links, in texts that must stay as they are.
        else if (/\.(json|md|js|cjs|mjs|ts|cts)$/.test(entry.name)) {
          for (const match of fs.readFileSync(file, "utf8").matchAll(/https?:\/\/[^\s"\x27<>()\[\]{}`\\]+/g)) {
            const url = match[0].replace(/[.,;:!?]+$/, "");
            // Their own pages on npm and jsDelivr appear with the first publish.
            if (/^https:\/\/(www\.npmjs\.com\/package|cdn\.jsdelivr\.net\/npm|unpkg\.com)\/springshot/.test(url)) continue;
            if (/^https?:\/\/(localhost|127\.0\.0\.1|example\.(com|org))([:\/]|$)/.test(url)) continue;
            const where = path.relative(top, file).replace(/[\\/]package[\\/]/, "/");
            if (!found.has(url)) found.set(url, new Set());
            found.get(url).add(where);
          }
        }
      }
    };
    walk(top);
    for (const [url, where] of [...found].sort()) console.log(url + "\t" + [...where].sort().join(", "));
  ' "$scratch"
  rm -rf "$scratch"
}

dead=0
if [ "$links" -eq 1 ]; then
  echo "==> links in the packages (each must answer 200)"
  if ! command -v curl >/dev/null 2>&1; then
    echo "    curl not found: the links cannot be checked" >&2
    dead=1
  else
    while IFS=$'\t' read -r url where; do
      [ -n "$url" ] || continue
      code="$(curl -sS -o /dev/null -L --max-time 30 --retry 2 -A 'springshot-publish-check' -w '%{http_code}' "$url" 2>/dev/null)" || code="${code:-000}"
      if [ "$code" = "200" ]; then
        echo "    200  $url"
      else
        echo "    $code  $url   <-- in $where" >&2
        dead=$((dead + 1))
      fi
    done < <(list_links)
  fi
  if [ "$dead" -gt 0 ]; then
    echo "publish-npm: $dead link(s) in the packages do not answer 200 (000: no answer). What is published cannot be corrected:" >&2
    echo "  make them work first (push the docs, deploy the site), or generate the packages again with SITE_URL" >&2
    echo "  set to where the site is. --no-links skips this check." >&2
    [ "$dry" -eq 1 ] || die "nothing was published."
  fi
else
  echo "==> links in the packages: NOT checked (--no-links)"
fi

if [ "$dry" -eq 1 ]; then
  echo "==> DRY RUN: springshot $version, dist-tag \"$tag\". Nothing is published. (--yes publishes.)"
else
  echo "==> PUBLISHING springshot $version to npm, dist-tag \"$tag\""
  # Fail before the first upload rather than in the middle. Prints the user name only.
  if ! who="$(npm whoami 2>/dev/null)"; then
    die "npm is not authenticated (npm whoami failed). Log in, or point NPM_CONFIG_USERCONFIG at an npmrc with a token."
  fi
  echo "    as npm user: $who"
fi

# ------------------------------------------------------------------ publish

published=0
skipped=0
for name in "${packages[@]}"; do
  tarball="$tarballs/$name-$version.tgz"
  # Versions on npm are immutable: skip what is already there.
  if existing="$(npm view "$name@$version" version 2>/dev/null)" && [ "$existing" = "$version" ]; then
    echo "--> $name@$version is already on the registry, skipped"
    skipped=$((skipped + 1))
    continue
  fi
  flags=(--access public --tag "$tag")
  if [ "$dry" -eq 1 ]; then flags+=(--dry-run); fi
  echo "--> npm publish ${tarball#"$root"/} ${flags[*]}"
  npm publish "$tarball" "${flags[@]}" ${extra[@]+"${extra[@]}"}
  published=$((published + 1))
done

if [ "$dry" -eq 1 ]; then
  echo "==> dry run finished: $published package(s) would be published, $skipped already on the registry."
  if [ "$dead" -gt 0 ]; then
    die "a real run would refuse: $dead link(s) in the packages do not answer 200 (listed above)."
  fi
else
  echo "==> published $published package(s), $skipped already on the registry: springshot $version (dist-tag \"$tag\")."
fi
