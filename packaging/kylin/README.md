# Kylin V10 SP1 (aarch64, glibc 2.31) packaging

Self-contained offline .deb for the 国产化 desktop. The layout follows
himaps/ZCode's `packaging/kylin/v10-sp1/` (its `.github/workflows/kylin-v10-sp1-arm64.yml`
is the reference pipeline; 规范见该仓库 docs/kylin-v10-sp1-offline-deb.md):

- **closure collection and deb assembly run on x64** — the aarch64 offline closure is
  downloaded inside a `ubuntu:20.04` container via `dpkg --add-architecture arm64` +
  `ports.ubuntu.com`'s `[arch=arm64]` sources, so the closure work is decoupled from ARM
  runner availability;
- **only the Rust compile needs a GitHub-hosted ARM64 runner** (free for public repos;
  `ubuntu-24.04-arm` by default, overridable with the `RUSTGIS_ARM64_RUNNER` repository
  variable). The build happens in a focal arm64 container started with `docker run` from
  the bare host (the shape ZCode's pipeline proved), so the binary's glibc requirement is
  pinned to 2.31, the target's;
- **failure diagnostics without logs**: the job logs API is unreadable anonymously, so
  every step that can fail tees its output to a file and, on failure, re-emits the key
  lines (apt/dpkg errors, the log tail) as `::error::` annotations with unique titles —
  they show up in the run's check annotations without authentication.
- **verify runs native on an ARM runner, or under QEMU on x64** (a simulated smoke failure
  is reported, not fatal: an emulator crash is not a verdict on the real machine).

## Deliverable

```
RustGIS-<v>-kylin-v10-sp1-aarch64-glibc2.31-offline.deb
```

Payload: `/usr/bin/rustgis`, `/usr/bin/rustgis-cli`, desktop/mime entries, icons, licence
notices; the offline closure in `usr/share/rustgis/deps/` plus
`install-deps.sh` (installs **only packages the system lacks** — a package already
`ii` is never upgraded or replaced) and `DEBIAN/postinst` (detection only; defers the
install through `systemd-run --on-active=10 --unit=rustgis-deps`, never nests `dpkg -i`
under the dpkg lock). The `Depends` field carries the true ELF deps only
(`libc6 (>= 2.31), libgcc-s1`); the windowing/GPU libraries are runtime `dlopen`'d and
come from the closure or the target's own desktop.

## The red line

A third-party offline package must never let a system component reach the target:
glibc is unpackageable (its symbol versions are fixed at link time); `systemd*`,
`dbus*`, `libpam*`, `udev`, `login`, `passwd` and every `Essential: yes` package are
excluded from the closure at build time (`collect-offline-closure.sh`); the install
script's half of the line is the `ii`-only rule. Verification asserts it in both
directions: a bare-system install must leave every pre-installed package at its exact
version (the zero-upgrade assertion in `verify-offline-deb.sh`).

## Files

| File | Runs where | Job |
| --- | --- | --- |
| `v10-sp1/build-focal.sh` | inside the focal arm64 container (ARM runner host, `docker run`) | apt prep (`archive.ubuntu.com` still serves focal; `old-releases` does not) + rustup + `cargo build --release` of the two binaries |
| `v10-sp1/collect-offline-closure.sh` | x64 host, `docker run ubuntu:20.04` | BFS-expands `depends-seeds.txt` to the full closure; per-package `apt-get download pkg:arm64` (blacklist-aware, virtual-package-tolerant); writes the .debs + `closure-manifest.txt` and hard-fails on missing seeds or key transitive deps |
| `v10-sp1/build-offline-deb.sh` | x64 host | Assembles payload + closure into the deb; gates the whole payload's `GLIBC_*` symbols at 2.31; post-build payload self-check (`dpkg-deb -c` assertions — the closure-only-deb accident is caught here); writes the deliverable + its `.sha256` |
| `v10-sp1/verify-offline-deb.sh` | inside a bare `ubuntu:20.04` arm64 container | `dpkg --unpack` → `install-deps.sh` → `dpkg --configure -a` → zero-upgrade assertion → `ldd` gate (zero `not found`) → headless smoke (`rustgis-cli logo`); the smoke is a hard gate only when `RUSTGIS_VERIFY_NATIVE=1` |
| `v10-sp1/install-deps.sh`, `postinst`, `postrm` | shipped in the deb | target-side fill / deferred scheduling / uninstall housekeeping |
| `v10-sp1/depends-seeds.txt` | — | the runtime GUI library seeds in the target's own package names |

## Pipeline (`.github/workflows/kylin-arm64-build.yml`)

Reusable workflow, four jobs: `build` (ARM runner + focal container: rustup, `cargo
build --release --locked -p rustgis -p rustgis-cli`, fast glibc pre-gate, icon
generation) → `closure` (x64 focal container) → `assemble` (x64) → `verify` (ARM
runner, or x64 + QEMU). The `Release` workflow (`release.yml`) calls it when a `v*`
tag is pushed and attaches the result to the tag's release page; running the reusable
workflow by hand builds the same pipeline **without publishing** — that is the way to
try out the aarch64 environment:

```sh
gh workflow run kylin-arm64-build.yml -R <repo> --ref main          # or: -f version=0.8.0
```

## Installing on the target

```sh
sudo dpkg -i RustGIS-*.kylin-v10-sp1-aarch64-glibc2.31-offline.deb
# missing runtime dependencies fill themselves ten seconds out:
journalctl -u rustgis-deps
# or by hand:
sudo /usr/share/rustgis/deps/install-deps.sh
```

On a system that already carries the windowing libraries nothing is installed and
nothing changes. On a fully offline one, the bundled closure fills the gap; the script
reports which libraries still do not resolve, if any.
