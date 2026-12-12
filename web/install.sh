#!/bin/sh
# springshot installer for macOS and Linux.
#
#   curl -fsSL https://github.com/juanluisrto/springshot/releases/latest/download/install.sh | sh
#   wget -qO-  https://github.com/juanluisrto/springshot/releases/latest/download/install.sh | sh
#
# Downloads the release archive for this machine from
# https://github.com/juanluisrto/springshot/releases, checks its SHA-256
# against the release's SHA256SUMS and copies the `springshot` binary to
# ~/.local/bin. No sudo, no package manager, nothing else is touched.
# Check the result with `springshot --version`.
#
# Environment:
#   SPRINGSHOT_VERSION       version to install, e.g. 0.1.0 or v0.1.0
#                            (default: the latest release)
#   SPRINGSHOT_INSTALL_DIR   where to put the binary (default: ~/.local/bin)
#   SPRINGSHOT_RELEASE_BASE  base URL of the releases, laid out like GitHub's:
#                            <base>/download/v<version>/<file>, and
#                            <base>/latest/download/<file> for the newest
#                            (default: https://github.com/juanluisrto/springshot/releases)
#
# The whole script is functions; the only call is on the last line, so a
# download that stops half way runs nothing.

set -eu

REPO="juanluisrto/springshot"
TMP=""

say() {
    printf '%s\n' "$*"
}

err() {
    printf 'springshot install: %s\n' "$*" >&2
}

die() {
    err "$@"
    exit 1
}

have() {
    command -v "$1" > /dev/null 2>&1
}

cleanup() {
    if [ -n "$TMP" ] && [ -d "$TMP" ]; then
        rm -rf "$TMP"
    fi
    TMP=""
}

# The Rust target triple of this machine, as used in the archive names.
detect_target() {
    os="$(uname -s)"
    arch="$(uname -m)"

    case "$os" in
        Darwin) os_part="apple-darwin" ;;
        Linux) os_part="unknown-linux-musl" ;;
        MINGW* | MSYS* | CYGWIN* | Windows_NT)
            die "this script is for macOS and Linux. On Windows, run in PowerShell:
    irm https://github.com/$REPO/releases/latest/download/install.ps1 | iex"
            ;;
        *)
            die "unsupported operating system: $os (there are builds for macOS, Linux and Windows).
Build from source instead: https://github.com/$REPO/blob/main/docs/INSTALL.md"
            ;;
    esac

    case "$arch" in
        x86_64 | amd64) arch_part="x86_64" ;;
        arm64 | aarch64) arch_part="aarch64" ;;
        *)
            die "unsupported CPU architecture: $arch (there are builds for x86_64 and arm64).
Build from source instead: https://github.com/$REPO/blob/main/docs/INSTALL.md"
            ;;
    esac

    # A shell running under Rosetta 2 reports x86_64 on Apple Silicon.
    if [ "$os" = Darwin ] && [ "$arch_part" = x86_64 ]; then
        if [ "$(sysctl -n sysctl.proc_translated 2> /dev/null || true)" = 1 ]; then
            arch_part="aarch64"
        fi
    fi

    printf '%s-%s\n' "$arch_part" "$os_part"
}

# fetch URL FILE: download URL to FILE, following redirects and failing on
# HTTP errors. On failure the exit status is the downloader's own.
fetch() {
    if have curl; then
        case "$1" in
            https://*) curl -fsSL --proto '=https' --tlsv1.2 --retry 3 -o "$2" "$1" ;;
            *) curl -fsSL --retry 3 -o "$2" "$1" ;;
        esac || return $?
    else
        wget -q -t 3 -O "$2" "$1" || return $?
    fi
    # wget2 can exit with 0 when it could not connect: no file, no download.
    [ -s "$2" ]
}

# http_error STATUS: true when STATUS, the exit status of a failed fetch,
# means "the server answered with an HTTP error" (404 and the like) and not
# "the server could not be reached". curl -f exits with 22 for that, GNU wget
# and wget2 with 8; busybox wget exits with 1 for everything.
http_error() {
    if have curl; then
        [ "$1" -eq 22 ]
    else
        [ "$1" -eq 8 ]
    fi
}

# latest_version BASE TARGET FILE: print the version of the newest release.
# <base>/latest/download/SHA256SUMS redirects to that file of the newest
# release; its lines name the archives, "springshot-<version>-<target>.tar.gz".
# No API call, so no token and no rate limit, and nothing to parse but a file
# this script needs anyway. The file is kept as FILE.
latest_version() {
    status=0
    fetch "$1/latest/download/SHA256SUMS" "$3" || status=$?
    if [ "$status" -ne 0 ]; then
        rm -f "$3"
        if http_error "$status"; then
            die "found no published release at $1 (it has no latest/download/SHA256SUMS).
Set SPRINGSHOT_VERSION to install a specific version, or build from source:
https://github.com/$REPO/blob/main/docs/INSTALL.md"
        fi
        die "could not read $1/latest/download/SHA256SUMS
(a network problem, no release published yet, or no such repository or mirror).
Set SPRINGSHOT_VERSION to skip this step."
    fi
    found="$(awk -v tail="-$2.tar.gz" '
        {
            f = $2
            sub(/^\*/, "", f)
            n = length(f) - length(tail) - 11
            if (substr(f, 1, 11) == "springshot-" && n > 0 && substr(f, 12 + n) == tail) {
                print substr(f, 12, n)
                exit
            }
        }' "$3")"
    [ -n "$found" ] || die "the latest release at $1 lists no springshot-<version>-$2.tar.gz in its SHA256SUMS.
Set SPRINGSHOT_VERSION to install a specific version."
    printf '%s\n' "$found"
}

sha256_of() {
    if have sha256sum; then
        sha256sum "$1" | awk '{ print $1 }'
    else
        shasum -a 256 "$1" | awk '{ print $1 }'
    fi
}

main() {
    if ! have curl && ! have wget; then
        die "curl or wget is needed to download springshot"
    fi
    if ! have sha256sum && ! have shasum; then
        die "sha256sum or shasum is needed to verify the download; refusing to install without a checksum"
    fi
    for tool in uname tar mktemp awk sed; do
        have "$tool" || die "'$tool' is needed and was not found"
    done

    base="${SPRINGSHOT_RELEASE_BASE:-https://github.com/$REPO/releases}"
    base="${base%/}"
    if [ -n "${SPRINGSHOT_INSTALL_DIR:-}" ]; then
        dir="$SPRINGSHOT_INSTALL_DIR"
    else
        [ -n "${HOME:-}" ] || die "HOME is not set; set SPRINGSHOT_INSTALL_DIR to choose where to install"
        dir="$HOME/.local/bin"
    fi

    target="$(detect_target)"

    TMP="$(mktemp -d 2> /dev/null || mktemp -d -t springshot.XXXXXX 2> /dev/null)" ||
        die "could not create a temporary directory (check TMPDIR)"
    trap cleanup EXIT
    trap 'cleanup; exit 130' INT
    trap 'cleanup; exit 143' TERM HUP

    version="${SPRINGSHOT_VERSION:-}"
    version="${version#v}"
    sums=""
    if [ -z "$version" ]; then
        # The newest release's SHA256SUMS says which version it is, and is
        # the file the archive is checked against below.
        sums="$TMP/SHA256SUMS"
        version="$(latest_version "$base" "$target" "$sums")"
    fi
    case "$version" in
        *[!0-9A-Za-z.+-]* | "") die "'$version' does not look like a version (expected something like 0.1.0)" ;;
        [0-9]*.[0-9]*.[0-9]*) ;;
        *) die "'$version' does not look like a version (expected something like 0.1.0)" ;;
    esac

    name="springshot-$version-$target"
    archive="$name.tar.gz"
    url="$base/download/v$version"

    say "Downloading springshot $version ($target)"
    fetch "$url/$archive" "$TMP/$archive" ||
        die "could not download $url/$archive
Is there a release $version with a build for $target? See https://github.com/$REPO/releases"
    if [ -z "$sums" ]; then
        sums="$TMP/SHA256SUMS"
        fetch "$url/SHA256SUMS" "$sums" ||
            die "could not download $url/SHA256SUMS; refusing to install without a checksum"
    fi

    want="$(awk -v f="$archive" '$2 == f || $2 == "*" f { print $1; exit }' "$sums")"
    [ -n "$want" ] || die "SHA256SUMS has no entry for $archive; refusing to install"
    got="$(sha256_of "$TMP/$archive")"
    if [ "$got" != "$want" ]; then
        die "checksum mismatch for $archive
  expected $want
  got      $got
Nothing was installed."
    fi
    say "Checksum OK (sha256 $got)"

    tar -xzf "$TMP/$archive" -C "$TMP" || die "could not unpack $archive"
    bin="$TMP/$name/springshot"
    [ -f "$bin" ] || die "$archive does not contain $name/springshot"

    mkdir -p "$dir" || die "could not create $dir; set SPRINGSHOT_INSTALL_DIR to a directory you can write to"
    if [ -d "$dir/springshot" ]; then
        die "$dir/springshot is a directory; remove it, or set SPRINGSHOT_INSTALL_DIR to another directory"
    fi
    # Stage next to the destination, check that it runs, then rename: an
    # existing springshot is replaced in one step or not at all.
    staged="$dir/.springshot.$$.tmp"
    if ! cp "$bin" "$staged" 2> /dev/null; then
        rm -f "$staged"
        die "could not write to $dir; set SPRINGSHOT_INSTALL_DIR to a directory you can write to"
    fi
    chmod 755 "$staged"
    if ! reported="$("$staged" --version 2>&1)"; then
        rm -f "$staged"
        die "the downloaded binary does not run on this machine: $reported
Nothing was installed."
    fi
    if ! mv -f "$staged" "$dir/springshot"; then
        rm -f "$staged"
        die "could not replace $dir/springshot. Nothing was installed."
    fi

    say "Installed $reported to $dir/springshot"

    case ":${PATH:-}:" in
        *":$dir:"*)
            run="springshot"
            ;;
        *)
            # Quoted when it has to be, so that the lines below can be pasted.
            case "$dir" in
                *[!A-Za-z0-9_./-]*) run="'$dir/springshot'" ;;
                *) run="$dir/springshot" ;;
            esac
            say ""
            say "$dir is not on your PATH. Add it with:"
            case "${SHELL:-}" in
                */fish) say "    fish_add_path '$dir'" ;;
                */zsh) say "    echo 'export PATH=\"$dir:\$PATH\"' >> ~/.zshrc" ;;
                */bash) say "    echo 'export PATH=\"$dir:\$PATH\"' >> ~/.bashrc" ;;
                *) say "    export PATH=\"$dir:\$PATH\"    (put this line in your shell's startup file)" ;;
            esac
            say "and open a new terminal."
            ;;
    esac

    say ""
    say "Try it:"
    say "    echo '{\"device\":\"iphone-17-pro\",\"items\":[\"mail\",\"safari\",\"photos\",\"maps\"]}' | $run render - -o home.png"
    say "    $run --help"
    say "Docs: https://github.com/$REPO"
}

main "$@"
