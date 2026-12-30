# Contributing

TapRelay is a personal project. Bug fixes, documentation changes and translations can be submitted directly as pull requests. Open an issue before working on a new feature, an architectural change or support for another platform.

The maintainer decides scope and whether to merge a change. Discussion does not guarantee acceptance. There is no fixed response time.

## Issues

Search existing issues before opening one. Use the bug report or feature request form in English or Chinese. For usage questions, open a blank issue.

For bugs, include the TapRelay version, Windows version, relevant hardware and steps to reproduce. Distinguish what happened from what you expected. Review logs before attaching them and remove personal paths, device identifiers or other information you do not want to publish.

## Changes

Keep each pull request focused. Explain the problem, the resulting behavior and how you checked it. Link related issues. Include screenshots for UI changes and state which hardware checks remain untested.

- Keep domain logic in `taprelay-core`, Windows integration in `taprelay-windows` and presentation coordination in `taprelay-app`.
- Follow existing naming and formatting. Add comments for workarounds or code that is difficult to understand.
- Update both files in `crates/taprelay-app/locales/` when changing interface text. Remove unused translation keys.

## Local checks

See the [README](README.md#build) for build requirements. Run the relevant checks from the repository root:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --locked
```

[Workspace checks](.github/workflows/dependency-check.yml) run these commands on Windows x64, macOS ARM64 and macOS Intel for pull requests and pushes to `main` that change source code, resources, dependencies, Cargo configuration, the Rust toolchain or CI. These checks do not sign or publish packages.

GPUI Kit UI tests render production views in headless windows and exercise real control events. They do not start Bluetooth, install input hooks, or validate real hardware. No UI code generation environment variable is required.

The default development profile prioritizes incremental builds and disk usage. Use `--profile debugging` for full project and dependency symbols. See [build profiles and measurements](docs/build-performance.md) for details.

## Signing a desktop release

The [Desktop Release workflow](.github/workflows/desktop-release.yml) builds
and publishes Windows and macOS packages when you push a stable `vX.Y.Z` tag.
Before the first signed release:

- Restrict creation, movement and deletion of release tags to trusted maintainers.
  Create the GitHub Environment `windows-signing`, allow deployment only from
  those tags, and add the environment secrets `CERTUM_EMAIL` and `CERTUM_OTP`
  (the long-lived SimplySign TOTP seed, not a six-digit code). Never put the seed
  in a command line or build artifact. The signing step reuses a session on one
  runner; it must not be cached between runs.
- Have the certificate holder try the pinned `ssign` on a disposable executable
  and check the result with `signtool verify /pa /v /tw`. For macOS, configure
  [both Developer ID identities and the notary profile](docs/macos.md#github-actions-release).

The workflow uploads four user downloads and three feed/full-package pairs to a
draft. Restart a failed upload while the release is still a draft. Once published,
ship corrections under a new version; do not replace the binaries for an existing
tag. For Store or WinGet submissions, use the versioned
`/releases/download/vX.Y.Z/TapRelay_X.Y.Z_Windows_x64_Setup.exe` URL, never
`/releases/latest/download/`.

## Conduct and licensing

Follow the [Code of conduct](CODE_OF_CONDUCT.md). Submit only work you have permission to contribute. Contributions to TapRelay's original code use the project's [GNU GPL version 3 only license](LICENSE) (`GPL-3.0-only`). Preserve license notices for code and assets from other projects.

Ordinary Cargo dependencies do not require a notice entry by default. When copying or vendoring code or assets, preserve upstream notices and follow the short [third-party maintenance rules](THIRD_PARTY_NOTICES.md#maintenance). Review unusual licenses separately; binary redistribution notices belong to release packaging.
