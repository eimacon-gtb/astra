# Astra on macOS

Works on Apple silicon and Intel, macOS 11 or later.

## Install

1. Open `Astra-macOS.dmg` and drag Astra to Applications.
2. Open Astra. If macOS blocks it, go to **System Settings > Privacy & Security** and choose **Open Anyway**. This happens because the build is not notarized by Apple.
3. Press **Open Settings** in Astra and allow it to control your Mac. The setting is **Accessibility**, or **System & App Protection Override** on macOS 27.3 and later.

macOS ignores every click Astra sends until step 3 is done.

## If it doesn't click

- **The "Allow Astra to click" card is showing:** the permission is off. Repeat step 3.
- **It stopped after an update:** remove Astra from the permission list and add it again. macOS treats each build without a Developer ID as a new app.
- **F6 does nothing:** hold `fn`, or pick another key in the **Autoclicker** tab.

## Settings

Settings are in `~/Library/Application Support/Astra/config.astra`. The **Settings** tab can open that folder, back everything up or reset it.

## What differs from Windows

| Feature | macOS |
| --- | --- |
| Autoclicker, Gen, SOCD, macros, profiles, DNS check | Same as Windows |
| Game Mode | Pauses chat and music apps and keeps the display awake. macOS does not let an app raise Roblox's priority or trim memory. |
| Mouse settings | Acceleration on or off, and tracking speed while it is on |
| Windows tweaks | Replaced by "Keep the display awake" |

Roblox only accepts FastFlags on its own allowlist. The FPS cap flag is not on it, so the FPS cap option may do nothing.
