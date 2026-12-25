# Build, test and release

You need [Rust](https://rustup.rs).

## Build on Windows

```
cargo build --release
```

The app is `target\release\Astra.exe`. The installer has the app inside it, so build it second:

```
mkdir dist
copy target\release\Astra.exe dist\
cargo build --release --features installer --bin AstraSetup
```

## Build on macOS

```
rustup target add aarch64-apple-darwin x86_64-apple-darwin
packaging/macos/package.sh
```

This makes `dist/Astra.app` and `dist/Astra-macOS.dmg`. The top of the script lists the settings for Developer ID signing and notarization.

## Test

```
cargo test --bin Astra
```

On a Mac, this also sends real clicks and keys. The terminal needs the same permission as Astra.

```
cargo test --bin Astra -- --ignored --test-threads=1
```

## Release

1. Set the new `version` in `Cargo.toml`, run `cargo check` so `Cargo.lock` matches, and merge that to `main`.
2. Push a matching tag, such as `v0.2.0`.
3. GitHub Actions tests and builds both platforms, then makes a draft release with the files.
4. Check the draft and publish it. The README's download links always point to the latest published release.

To sign the Mac build, add these repository secrets: `MACOS_CERTIFICATE_P12` (base64), `MACOS_CERTIFICATE_PASSWORD`, `MACOS_SIGN_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID` and `APPLE_APP_PASSWORD`.

## Where things are

| Path | What it is |
| --- | --- |
| `src/` | The app: window, settings, click engine, macros, SOCD rules |
| `src/windows/`, `src/macos/` | The parts that talk to each system. Files with the same name have the same interface. |
| `src/bin/astra_setup.rs`, `installer/` | The Windows installer and its page |
| `web/` | The app's interface, shared by both systems |
| `packaging/macos/` | Scripts that build and check the Mac app |
| `assets/`, `fonts/` | Icons and the typeface |
| `docs/` | These guides and the README images |

The page calls Rust by name through `src/bridge.rs`. That is the best place to start reading.
