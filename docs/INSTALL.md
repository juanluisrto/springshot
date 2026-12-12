# Installing springshot

`springshot` is one self-contained program: the fonts, the icons and the
wallpapers are inside it, and it needs no other library on your machine.
Pick one of the ways below.

| | Command |
|---|---|
| With npm (any platform below) | `npm install -g springshot`, or run it once: `npx springshot render scene.json -o home.png` |
| macOS, Linux | `curl -fsSL https://github.com/juanluisrto/springshot/releases/latest/download/install.sh \| sh` |
| Windows (PowerShell) | `irm https://github.com/juanluisrto/springshot/releases/latest/download/install.ps1 \| iex` |
| With Rust | `cargo install --locked --git https://github.com/juanluisrto/springshot springshot-cli` |
| By hand | download an archive from [Releases](https://github.com/juanluisrto/springshot/releases), see [below](#manual-download) |

Only the cargo route needs Rust; none needs Xcode, a simulator or a browser.
The prebuilt binary is the same file whichever way it reaches you: about
8 MB, and the download is about 4 MB.

Then check what you got (the install commands above print an error and
install nothing when something goes wrong):

    springshot --version
    echo '{"device":"iphone-17-pro","items":["mail","safari","photos","maps"]}' | springshot render - -o home.png

The commands are in [CLI.md](CLI.md), the scene format in [SCENE.md](SCENE.md).

## With npm

    npm install -g springshot
    springshot --version

or, without installing anything for good:

    npx springshot render scene.json -o home.png

The package `springshot` is a small launcher. The binary comes with it, as
the one of five optional dependencies that matches your machine
(`springshot-darwin-arm64`, `springshot-darwin-x64`, `springshot-linux-x64`,
`springshot-linux-arm64`, `springshot-windows-x64`): the same binaries as in
the [release archives](#prebuilt-binaries). There is no install script and
nothing is downloaded outside npm, so `--ignore-scripts`, a registry mirror
and an offline cache all work. Node 18 or later. As a development dependency
of a project it is `npm install --save-dev springshot`, then
`npx springshot ...` in its scripts.

If the launcher says the binary for your platform is missing, the optional
dependency was skipped (`--omit=optional`, or a `node_modules` copied from
another system): install again on that machine. [NPM.md](NPM.md) describes
how the packages are put together.

To draw from JavaScript without a binary, in Node or in a browser, there is
`npm install springshot-core`: the same engine as a WebAssembly library. Its
README on npm has the API.

## Prebuilt binaries

Every [release](https://github.com/juanluisrto/springshot/releases) carries
these files, built by GitHub Actions from the tagged commit
([RELEASING.md](RELEASING.md)):

| Platform | Archive |
|---|---|
| macOS, Apple Silicon (macOS 11 or later) | `springshot-<version>-aarch64-apple-darwin.tar.gz` |
| macOS, Intel (macOS 11 or later) | `springshot-<version>-x86_64-apple-darwin.tar.gz` |
| Linux, x86-64 | `springshot-<version>-x86_64-unknown-linux-musl.tar.gz` |
| Linux, arm64 | `springshot-<version>-aarch64-unknown-linux-musl.tar.gz` |
| Windows, x86-64 (also runs on Windows 11 on ARM) | `springshot-<version>-x86_64-pc-windows-msvc.zip` |

plus `SHA256SUMS` (the SHA-256 of every file of the release), one
`<archive>.sha256` per archive, and the two install scripts. An archive holds
one directory with `springshot` (`springshot.exe` on Windows), `LICENSE`,
`NOTICE`, `THIRD-PARTY-LICENSES.txt` (the Rust crates compiled into the
binary) and `README.md`.

The Linux binaries are statically linked (musl): the same file runs on any
distribution, glibc or musl (Alpine), in a container built `FROM scratch`,
and on old systems. For any other platform, [build from source](#build-from-source).

## Install script: macOS and Linux

    curl -fsSL https://github.com/juanluisrto/springshot/releases/latest/download/install.sh | sh

or, without curl:

    wget -qO- https://github.com/juanluisrto/springshot/releases/latest/download/install.sh | sh

The address is a file of the newest release: GitHub redirects
`releases/latest/download/<file>` to it, so the command needs nothing but
the repository. The script:

1. works out your platform (`uname`), and the latest version from the
   newest release's `SHA256SUMS`
   (`https://github.com/juanluisrto/springshot/releases/latest/download/SHA256SUMS`;
   no GitHub API, so no token and no rate limit);
2. downloads the archive for that version from the release, over HTTPS;
3. checks the archive's SHA-256 (`sha256sum` or `shasum`) and stops if it
   does not match, or if it cannot check;
4. copies `springshot` to `~/.local/bin`, replacing an older one in a single
   step, after checking that the new one runs;
5. tells you how to put `~/.local/bin` on your `PATH` if it is not there.

It does not use `sudo`, does not edit your shell's startup files and writes
nothing outside the install directory (and a temporary directory it removes).

| Variable | Meaning | Default |
|---|---|---|
| `SPRINGSHOT_VERSION` | version to install: `0.1.0` or `v0.1.0` | the latest release (pre-releases are never the latest) |
| `SPRINGSHOT_INSTALL_DIR` | directory to put the binary in | `~/.local/bin` |
| `SPRINGSHOT_RELEASE_BASE` | base URL of the releases, for a mirror (see [Troubleshooting](#troubleshooting)) | `https://github.com/juanluisrto/springshot/releases` |

    # a given version, system-wide
    curl -fsSL https://github.com/juanluisrto/springshot/releases/latest/download/install.sh | sudo env SPRINGSHOT_VERSION=0.1.0 SPRINGSHOT_INSTALL_DIR=/usr/local/bin sh

A pipe hides a failed download of the script itself: when `curl` cannot
fetch it, `sh` reads nothing and reports success. `curl` prints its error,
and `springshot --version` afterwards tells you for sure. In anything
unattended, download first, so that a failure stops the job.

To read the script before running it:

    curl -fsSL https://github.com/juanluisrto/springshot/releases/latest/download/install.sh -o install.sh
    less install.sh
    sh install.sh

The script is attached to every release, which is where the address above
leads. It lives in the repository as [`web/install.sh`](../web/install.sh),
and the site publishes the copy of `main` next to its other files.

In a Dockerfile (the script of the version it installs, and a build that
fails when any step does):

    RUN curl -fsSL -o /tmp/install.sh https://github.com/juanluisrto/springshot/releases/download/v0.1.0/install.sh \
     && SPRINGSHOT_VERSION=0.1.0 SPRINGSHOT_INSTALL_DIR=/usr/local/bin sh /tmp/install.sh \
     && rm /tmp/install.sh \
     && springshot --version

## Install script: Windows

In PowerShell (Windows PowerShell 5.1 or PowerShell 7):

    irm https://github.com/juanluisrto/springshot/releases/latest/download/install.ps1 | iex

It downloads the `.zip` and `SHA256SUMS`, checks the SHA-256 with
`Get-FileHash`, copies `springshot.exe` to `%LOCALAPPDATA%\springshot\bin`
and adds that directory to your user `PATH` (open a new terminal for other
windows to see it). No administrator rights are needed.
`SPRINGSHOT_VERSION`, `SPRINGSHOT_INSTALL_DIR` and `SPRINGSHOT_RELEASE_BASE`
work as above:

    $env:SPRINGSHOT_VERSION = '0.1.0'; irm https://github.com/juanluisrto/springshot/releases/latest/download/install.ps1 | iex

If scripts are disabled by policy, download the file and run it explicitly:
`powershell -ExecutionPolicy Bypass -File install.ps1`.

## Manual download

1. From the [release page](https://github.com/juanluisrto/springshot/releases/latest),
   download the archive for your platform and `SHA256SUMS`.

2. Check the archive. The two values must be the same:

       # Linux
       sha256sum --check --ignore-missing SHA256SUMS

       # Alpine and other BusyBox systems (its sha256sum has no --ignore-missing)
       grep 'springshot-0.1.0-x86_64-unknown-linux-musl.tar.gz$' SHA256SUMS | sha256sum -c

       # macOS
       shasum -a 256 --check --ignore-missing SHA256SUMS

       # Windows (PowerShell)
       (Get-FileHash springshot-0.1.0-x86_64-pc-windows-msvc.zip -Algorithm SHA256).Hash.ToLower()
       Select-String springshot-0.1.0-x86_64-pc-windows-msvc.zip SHA256SUMS

   `--check` (`-c`) prints `springshot-...: OK` for the files it finds. Do
   not use an archive that fails.

3. Unpack it and put the binary in a directory that is on your `PATH`:

       tar -xzf springshot-0.1.0-aarch64-apple-darwin.tar.gz
       mkdir -p ~/.local/bin
       mv springshot-0.1.0-aarch64-apple-darwin/springshot ~/.local/bin/
       springshot --version

   On Windows, unpack the `.zip`, move `springshot.exe` where you keep
   command-line programs and add that directory to your `PATH`.

The checksums prove that the file you have is the one the release workflow
built. The binaries are not signed with an Apple or Microsoft certificate;
see the notes on [macOS](#macos-gatekeeper) and [Windows](#windows-smartscreen).

## With cargo

With a Rust toolchain (1.89 or later) and a C compiler (Xcode Command Line
Tools, `build-essential`, or the Visual Studio C++ build tools: the
cryptography library behind HTTPS downloads, ring, has C and assembly parts
that are compiled as part of the build):

    cargo install --locked --git https://github.com/juanluisrto/springshot springshot-cli

This builds the `main` branch and puts `springshot` in `~/.cargo/bin`. For a
released version add `--tag v0.1.0`. `--locked` uses the dependency versions
of the repository's `Cargo.lock`, the ones the releases are built and tested
with. springshot is not on crates.io.

## Build from source

    git clone https://github.com/juanluisrto/springshot
    cd springshot
    cargo build --release --locked -p springshot-cli
    ./target/release/springshot --version

Copy `target/release/springshot` wherever you want it. Nothing else has to
travel with it.

## Update

With npm, `npm install -g springshot@latest`. Otherwise run the install
script again: it replaces the binary with the latest release. With cargo, run the same `cargo install` command again (add
`--force` to rebuild `main` when the version number has not changed).
`springshot --version` says what you have.

## Uninstall

    npm uninstall -g springshot          # if you installed with npm

    # macOS, Linux
    rm ~/.local/bin/springshot           # or $SPRINGSHOT_INSTALL_DIR/springshot
    cargo uninstall springshot-cli       # if you installed with cargo

    # Windows (PowerShell): the binary and the icon cache
    Remove-Item -Recurse "$env:LOCALAPPDATA\springshot"

On Windows also remove `%LOCALAPPDATA%\springshot\bin` from your user `PATH`
(Settings, "Edit environment variables for your account").

The only other thing springshot ever writes is the icon cache of
`springshot icons fetch`; `springshot icons dirs` prints where it is
(`~/.cache/springshot/icons` on Linux, `~/Library/Caches/springshot/icons`
on macOS, `%LOCALAPPDATA%\springshot\icons` on Windows, plus
`.springshot-cache/` in a project if you asked for one). Delete it if you
do not want it.

## macOS: Gatekeeper

The macOS binaries are not signed with an Apple Developer ID and not
notarized.

* Installed with npm, with the script, with `curl`/`wget`, or with cargo:
  nothing to do. Files downloaded by command-line tools are not quarantined, so
  Gatekeeper does not look at them.
* Downloaded with a browser: the browser marks the archive as quarantined,
  and the mark can follow the binary when the archive is unpacked. The first
  run is then refused with a message like *"springshot" cannot be opened
  because Apple could not verify that it is free of malware*. After you have
  [checked the SHA-256](#manual-download), remove the mark:

      xattr -d com.apple.quarantine ~/.local/bin/springshot

  or open System Settings, Privacy & Security, scroll to the message about
  `springshot` and choose "Open Anyway".

## Windows: SmartScreen

`springshot.exe` is not signed. Installed with the script, it runs. If you
downloaded the `.zip` with a browser and Windows shows "Windows protected
your PC" or refuses to run the file, check the SHA-256 and then unblock it:

    Unblock-File .\springshot.exe

## Troubleshooting

* `springshot: command not found`: the install directory is not on your
  `PATH`. The script prints the line to add; open a new terminal afterwards.
* `checksum mismatch`: the download was cut short or altered. Run the script
  again; if it keeps failing, do not install, and open an issue.
* The install command prints `curl: (22) ... 404` and nothing else: the
  script itself could not be downloaded, which is what happens while the
  repository has no release. Nothing was installed; use
  [cargo](#with-cargo) until there is one.
* `found no published release`: the repository has no release yet (or the
  only ones are pre-releases). Name a version with `SPRINGSHOT_VERSION`, or
  use [cargo](#with-cargo).
* `could not read .../latest/download/SHA256SUMS` or `could not download`:
  GitHub is not reachable from your network, or the version does not exist.
  `curl` and `wget` use `HTTPS_PROXY` if you are behind a proxy.
  `SPRINGSHOT_VERSION` names a version, which also skips the look-up of the
  latest one. `SPRINGSHOT_RELEASE_BASE` names a mirror laid out like
  GitHub's: `<base>/download/v<version>/<file>` for the archives and
  `SHA256SUMS`, and `<base>/latest/download/SHA256SUMS` when no version is
  given.
* `unsupported CPU architecture` / `unsupported operating system`: there is
  no prebuilt binary for your machine; use cargo or build from source.
