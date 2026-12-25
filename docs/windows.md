# Astra on Windows

## Install

Run `AstraSetup.exe`. It installs Astra for your user only and does not need administrator rights. To skip installing, run `Astra.exe` instead.

The files are not signed, so SmartScreen may show a warning. If you downloaded the file from this repository's [releases](https://github.com/eimacon-gtb/astra/releases), choose **More info**, then **Run anyway**.

## Settings

Settings are in `%APPDATA%\Astra\config.astra`. The **Settings** tab can open that folder, back everything up or reset it.

## What the tweaks change

The switches under **Windows Tweaks** change real Windows settings, and they stay changed after you close Astra. Turning a switch off puts back the usual Windows default, which may not be the value you had before.

Switches marked "Asks for administrator rights" change settings for the whole computer. The rest change only your user.

**Game Mode** raises Roblox's priority, trims memory and pauses some background apps while it is on. It also applies the tweaks that need no administrator rights: Game DVR, mouse acceleration, Game Bar tips, fullscreen optimizations, background apps, GPU preference and the power plan. Turning Game Mode off resumes the paused apps, but it does not undo those settings.

The exact commands are in [`src/windows/tweaks.rs`](../src/windows/tweaks.rs).

## FPS cap

Roblox only accepts FastFlags on its own allowlist. The FPS cap flag is not on it, so the FPS cap option may do nothing.
