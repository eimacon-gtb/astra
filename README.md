<h1><img src="assets/astra-256.png" width="40" alt="Astra logo"> Astra</h1>

Astra is an open source autoclicker for Roblox BedWars. It is a small desktop app for Windows and macOS. The code is public so anyone can read it. There is no hidden code. It is not malware.

## Screenshot

![Astra home page](assets/screenshot.png)

## Features

- Autoclicker with adjustable CPS, duty cycle, jitter, and modes.
- Movement tools, including SOCD and raw input.
- Performance tweaks, such as FPS cap, low graphics, and high priority.
- Macros.
- Music player.
- Gen tool.
- Settings for profiles and startup.

## Install on a Mac

Works on Apple silicon and Intel, macOS 11 or later.

1. Open `Astra-macOS.dmg` and drag Astra to Applications.
2. Open Astra. If macOS blocks a build that is not notarized, go to System Settings > Privacy & Security and choose **Open Anyway**.
3. Press **Open Settings** in Astra and allow it to control your Mac. The setting is **Accessibility**, or **System & App Protection Override** on macOS 27.3 and later. macOS ignores every click Astra sends until this is on.

On a Mac keyboard, hold `fn` for F1 to F12, or pick other keys in the Autoclicker tab. After updating a build that is not signed with a Developer ID, remove Astra from that list and add it again.

### What differs on macOS

| Feature | macOS |
| --- | --- |
| Autoclicker, Gen, SOCD, macros, profiles, DNS check | Same as Windows |
| Game Mode | Pauses chat and music apps and keeps the display awake. macOS does not let an app raise Roblox's priority or trim memory. |
| Mouse settings | Acceleration on or off, and tracking speed while it is on |
| Windows tweaks | Replaced by "Keep the display awake" |

Roblox only accepts FastFlags on its own allowlist. The FPS cap flag is not on it, so the FPS cap option may do nothing on either platform.

## Build

You need [Rust](https://rustup.rs).

**Windows**

```
cargo build --release
```

The app is `target\release\Astra.exe`. The installer has the app inside it, so build it second:

```
mkdir dist
copy target\release\Astra.exe dist\
cargo build --release --features installer --bin AstraSetup
```

**macOS**

```
rustup target add aarch64-apple-darwin x86_64-apple-darwin
packaging/macos/package.sh
```

This makes `dist/Astra.app` and `dist/Astra-macOS.dmg`. The top of the script lists the settings for Developer ID signing and notarization.

## Test

```
cargo test --bin Astra
```

On a Mac, `cargo test --bin Astra -- --ignored --test-threads=1` also sends real clicks and keys. The terminal needs the same permission as Astra.

## Release

Push a tag such as `v0.2.0`. GitHub Actions tests and builds both platforms and opens a draft release with the files. To sign the Mac build, add these repository secrets: `MACOS_CERTIFICATE_P12` (base64), `MACOS_CERTIFICATE_PASSWORD`, `MACOS_SIGN_IDENTITY`, `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD`.

Prebuilt builds are available in our Discord server. If you think those builds have malware, you can build your own from this source code.

## Open source

All code is in this repo. You can read every line. Nothing is hidden. If you find a bug, open an issue.

## Disclaimer

Not affiliated with Roblox Corporation.
