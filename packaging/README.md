# Packaging

The Release workflow (`.github/workflows/release.yml`, which starts when a
`v*` tag is pushed) builds exactly three installers, and attaches them to
that tag's release page:

- **Windows x64**: `package.sh` with `PKG_ONLY=setup-zip` builds the NSIS
  `RustGIS-<v>-windows-x86_64-setup.exe` (per-user install, no admin
  rights) and the portable `RustGIS-<v>-windows-x86_64-portable.zip`
  (unzip anywhere and run, no installer) on a `windows-latest` runner.
- **Kylin V10 SP1 (glibc 2.31) aarch64**: the reusable workflow
  `.github/workflows/kylin-arm64-build.yml` (referencing himaps/ZCode's aarch64 pipeline
  setup) builds the self-contained offline `.deb`: the aarch64 Rust binaries are compiled in a
  focal container on a GitHub-hosted ARM64 runner (so the binary's glibc requirement is pinned
  to 2.31, the target's), the dependency closure is collected on x64 (focal container +
  `dpkg --add-architecture arm64`) and the deb is assembled on x64; the Release workflow then
  verifies the offline install on a bare same-origin system - on an ARM runner, or under QEMU
  on x64 - and asserts the system was not upgraded (packaging/kylin/README.md).

`downloads/` is the [downloads.rustgis.app](https://downloads.rustgis.app)
site, which `.github/workflows/downloads-mirror.yml` keeps up to date.
`docker/` holds the nginx configuration of the `Dockerfile` at the repository
root, which builds the web app into an image to host yourself (see
[Installation](../docs/installation.md#self-host-the-web-app-with-docker)),
and `cli.Dockerfile`, the command line's image.

`mcpb/manifest.json` describes the MCP bundle (`rustgis-mcp-<version>-<os>-<arch>.mcpb`) that
`package.sh` makes on every platform: `rustgis-cli` with that manifest, which clients such as
Claude Desktop install as an MCP server (see [MCP Server](../docs/mcp.md)); its Data folder
setting is passed as `--folder`. `package.sh` fills in
its `@VERSION@`, `@PLATFORM@` and `@EXE@`. The bundles carry no signature of their own (`mcpb
sign`), so clients show them as unsigned; the macOS `rustgis-cli` inside is signed and
notarized like the CLI tarball.

`package.sh` also packages the other shapes a host can build - the Linux
tarball, .deb, .rpm and AppImage, the macOS .dmg, and the Windows .msi and
.msix (the portable zip and the NSIS installer are the Release pipeline's
Windows shapes, the rest is `PKG_ONLY=all` territory; the script remains the
one packaging tool).
