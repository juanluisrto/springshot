# Releasing springshot

A release is a git tag `vX.Y.Z` on a commit of `main`. Pushing the tag runs
[`.github/workflows/release.yml`](../.github/workflows/release.yml), which
builds the `springshot` binary for five platforms, tests each one, and
publishes a [GitHub Release](https://github.com/juanluisrto/springshot/releases)
with the archives, their checksums and the install scripts. Nothing is built
or uploaded by hand, and the workflow needs no secret.

How people install what you release is in [INSTALL.md](INSTALL.md). The npm
packages (`springshot`, its five platform packages and `springshot-core`)
are made from the release's archives afterwards: [NPM.md](NPM.md).

## Cut a release

The example releases 0.2.0. Use [semantic versioning](https://semver.org):
a scene that rendered before must still render after a patch or a minor
release.

1. **Start from a clean, green `main`.**

       git switch main && git pull
       git status --short            # must print nothing
       cargo test --workspace --locked

2. **Bump the version.** There is one number, in the root `Cargo.toml`:

       [workspace.package]
       version = "0.2.0"

   Every crate inherits it. Then update the five workspace entries of
   `Cargo.lock`, or the release build (`--locked`) refuses to start:

       cargo update --workspace
       git diff --stat Cargo.lock    # only the springshot-* versions change

   If other packages in the repository carry their own copy of the version
   (for example `package.json` files), bump them too:
   `git grep -n '0\.1\.0' -- ':!Cargo.lock'` finds the old number.

3. **Regenerate what is generated** (the site's data, pictures and
   WebAssembly module are committed; see [AGENTS.md](../AGENTS.md) and
   [web/README.md](../web/README.md)), in this order:

       tools/build-site-data.sh
       tools/gallery.sh
       tools/site-images.sh
       tools/build-wasm.sh           # the module reports the version too

   The committed pictures must show the drawn icons, never App Store
   artwork that `springshot icons fetch` left in an icon cache.
   `tools/gallery.sh` and `tools/site-images.sh` render with an empty user
   cache and stop when `.springshot-cache/` in the repository holds icons;
   if you render a picture for the repository by hand, do the same:

       XDG_CACHE_HOME="$(mktemp -d)" springshot render examples/home-classic.json -o docs/gallery/home-classic.png

   The release workflow compares what each new binary draws with
   `docs/gallery/home-classic.png`, so a gallery that is out of date stops
   the release.

   Then run the checks (the `Site` workflow runs the first six again
   before it deploys):

       tools/build-site-data.sh --check
       tools/check-site.sh
       tools/check-schema.sh
       tools/check-recipes.sh
       tools/site-images.sh --check
       tools/build-wasm.sh --check
       tools/third-party-licenses.sh --check   # THIRD-PARTY-LICENSES.txt against Cargo.lock (the CI workflow runs it too)
       node web/playground/test/smoke.mjs                       # needs playwright
       cargo test --workspace --locked
       cargo run -q --locked -p springshot-cli -- --version     # springshot 0.2.0

4. **Commit and push to `main`**, and wait for the `CI` and `Site` workflows
   to pass. Read the list of changed files before adding them:

       git status --short            # the version, Cargo.lock, generated files; nothing else
       git add -A
       git commit -m "Release 0.2.0"
       git push origin main

5. **Dry run.** Required before the first release, and after any change to
   the workflow, to the dependencies (`Cargo.lock`) or to the release
   profile in `Cargo.toml`; optional otherwise. See [below](#dry-run).

6. **Tag the commit and push the tag.** The tag is `v` plus the version,
   exactly:

       git tag -a v0.2.0 -m "springshot 0.2.0"
       git push origin v0.2.0

7. **Watch the workflow** (it takes a few minutes):

       gh run watch "$(gh run list --workflow release.yml --limit 1 --json databaseId --jq '.[0].databaseId')"

8. **Check the result** on a real machine:

       gh release view v0.2.0
       curl -fsSL https://github.com/juanluisrto/springshot/releases/latest/download/install.sh | sh
       springshot --version          # springshot 0.2.0

   Edit the release notes on GitHub if the generated ones need a summary.

9. **Publish the npm packages** from the archives of the release: the
   commands are under "The whole release, in order" in [NPM.md](NPM.md).
   `tools/ship/publish-npm.sh` refuses to publish while a link in the
   packages is dead, the site's address included.

## What the workflow does

`build`, once per target, in parallel:

| Target | Runner | Notes |
|---|---|---|
| `aarch64-apple-darwin` | `macos-15` | |
| `x86_64-apple-darwin` | `macos-15` | cross-compiled on Apple Silicon, tested under Rosetta 2 |
| `x86_64-unknown-linux-musl` | `ubuntu-24.04` | static |
| `aarch64-unknown-linux-musl` | `ubuntu-24.04-arm` | static |
| `x86_64-pc-windows-msvc` | `windows-latest` | C runtime linked statically |

1. reads the version from the workspace; on a tag, stops if the tag is not
   `v<version>`;
2. `cargo build --release --locked -p springshot-cli --target <target>`;
3. strips the binary (the release profile already does) and, on macOS,
   signs it again ad hoc and verifies the signature;
4. smoke test on that binary: `springshot --version` must print
   `springshot <version>`, and `examples/home-classic.json`, rendered with
   an empty icon cache, must be a 1206x2622 PNG showing the same picture as
   the committed `docs/gallery/home-classic.png`. Identical bytes pass
   silently. Otherwise the pixels are compared (a small Python script in
   the workflow): rounding differences pass with a warning on the run's
   summary page, more than 1 pixel in 10000 off by more than 8 of 255 fails
   the job and keeps the render as the artifact `failed-render-<target>`;
5. packages `springshot-<version>-<target>.tar.gz` (`.zip` on Windows) with
   the binary, `LICENSE`, `NOTICE`, `THIRD-PARTY-LICENSES.txt` and
   `README.md`, and writes
   `<archive>.sha256`;
6. uploads both as a workflow artifact.

`release`, only for a pushed tag and only if every build passed:

1. checks the tag against the workspace version again;
2. downloads the artifacts, verifies each archive against its `.sha256`, and
   stops if one of the five is missing;
3. writes `SHA256SUMS` over the archives, `install.sh` and `install.ps1`;
4. `gh release create <tag> --verify-tag --generate-notes` with all of them.
   A version with a hyphen (`0.2.0-rc.1`) is published as a pre-release.

Only this last job can write to the repository (`contents: write`), it uses
the workflow's own `GITHUB_TOKEN`, and it runs no third-party action. If a
release for the tag already exists the job fails: published files are never
replaced.

Every action is pinned to a commit (the tag it was read from is in a comment
next to it), because what runs in the build job ends up in the binaries. To
update one, take the commit of the new tag from
`git ls-remote https://github.com/<owner>/<action> <tag>` (for an annotated
tag, the line ending in `^{}`), change the line, and do a dry run.

## Dry run

A manual run builds, tests and packages everything, and creates no release:

    gh workflow run release.yml --ref main
    gh run watch "$(gh run list --workflow release.yml --limit 1 --json databaseId --jq '.[0].databaseId')"

(or Actions, Release, "Run workflow" on GitHub). The archives are kept for
14 days as artifacts of the run:

    gh run download <run-id> --dir /tmp/springshot-dry-run

Unpack the one for your machine and try it. A dry run on `main` also fills
the build cache that tag builds read. A dry run never publishes, even when
it is started from a tag, and it cannot cancel a release in progress (the
two kinds of run are in different concurrency groups).

What to read in a dry run, above all the first one, where the macOS and
Windows jobs run for the first time:

* all five `build` jobs are green, and `publish the release` is skipped;
* the annotations on the run's summary page. A warning "not byte-identical
  ... but it is the same picture" on macOS or Windows means that platform
  rounds some arithmetic differently from Linux, where the gallery is
  rendered; it is harmless, and it is expected to stay from then on. An
  error there is a binary that draws something else: download the
  `failed-render-<target>` artifact and look at it;
* the `Strip and sign` step of the two macOS jobs ends with
  `valid on disk` from `codesign --verify`;
* the sizes printed by the `Package` step: a few MB per archive (the Linux
  x86-64 one is about 4.1 MB).

## Pre-releases

Set the version to `0.2.0-rc.1` (steps 2 to 4) and push the tag
`v0.2.0-rc.1`. The release is marked as a pre-release, so
`releases/latest`, and therefore the install script, keeps pointing at the
last stable version. To try the candidate, with the script of the candidate
itself:

    curl -fsSL https://github.com/juanluisrto/springshot/releases/download/v0.2.0-rc.1/install.sh | SPRINGSHOT_VERSION=0.2.0-rc.1 sh

## When something goes wrong

**A build or the smoke test failed.** No release was created. Fix the
problem on `main`, then move the tag to the fixed commit (nothing was
published under it, so this is safe) and push it again:

    git push --delete origin v0.2.0
    git tag -d v0.2.0
    git tag -a v0.2.0 -m "springshot 0.2.0"
    git push origin v0.2.0

For a failure that is not in the code (a runner outage), re-run the failed
jobs instead: `gh run rerun <run-id> --failed`.

**A published release is bad.** Take it out of circulation first, then fix
forward.

1. Stop new installs. Either demote it, which makes `releases/latest` (and
   the install script) fall back to the previous stable release at once:

       gh release edit v0.2.0 --prerelease

   or delete the release and its tag:

       gh release delete v0.2.0 --cleanup-tag --yes

   Say why at the top of the release notes if you keep it
   (`gh release edit v0.2.0 --notes "..."`).

2. Fix the problem and release the next patch version (`0.2.1`) with the
   steps above.

Do not publish different files under a version number that was already
public: people and CI systems pin versions and checksums, and
`cargo install --tag` would silently build something else. A version that
was withdrawn stays withdrawn.

## One-time setup and notes

* Nothing to configure for the release itself: the workflow asks for the
  permissions it needs, and the default `GITHUB_TOKEN` is enough.
* The install commands of [INSTALL.md](INSTALL.md) download the scripts from
  the newest release
  (`https://github.com/juanluisrto/springshot/releases/latest/download/install.sh`
  and `install.ps1`): the release job attaches `web/install.sh` and
  `web/install.ps1` of the tagged commit. So the commands need nothing but
  the repository, they answer 404 until the first release is published, and
  a fix to a script reaches people with the next release.
* The `Site` workflow (GitHub Pages) also publishes the two scripts with the
  rest of `web/`, from `main`. Nothing in the release path depends on the
  site or on its address, and no documentation tells people to install from
  the site: its address is a path of another site that forwards to GitHub
  Pages ([web/README.md](../web/README.md#deploy)). Before ever doing so,
  check that `<site>/install.sh` answers with the script, first line
  `#!/bin/sh`.
* `ubuntu-24.04-arm` runners are free for public repositories only.
* GitHub retires runner images now and then. When a build job stops being
  picked up, update the `os` of that matrix entry; the targets do not depend
  on the runner's version (macOS builds target macOS 11, Linux builds are
  static).
* The binaries are not signed with an Apple Developer ID or a Windows
  certificate. [INSTALL.md](INSTALL.md#macos-gatekeeper) tells users what
  that means. Signing and notarizing would need secrets and is not set up.
* crates.io: the crates are not published. Their metadata is in place, but
  the crates embed files from outside their own directories (`assets/`,
  `examples/`), which `cargo publish` does not package, and the path
  dependencies between them carry no version. Until that is restructured,
  the release channels are GitHub Releases and npm, plus
  `cargo install --git`.
