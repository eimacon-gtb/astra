<p align="center">
  <img src="docs/images/banner.webp" alt="Astra. Every click, right on time.">
</p>

<p align="center">
  An open source autoclicker for Roblox BedWars, on Windows and macOS.
</p>

<p align="center">
  <a href="https://github.com/eimacon-gtb/astra/actions/workflows/ci.yml"><img src="https://github.com/eimacon-gtb/astra/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI status"></a>
</p>

## Download

| System | File | Notes |
| --- | --- | --- |
| Windows | [AstraSetup.exe](https://github.com/eimacon-gtb/astra/releases/latest/download/AstraSetup.exe) | Installs for your user only, without administrator rights |
| Windows, no install | [Astra.exe](https://github.com/eimacon-gtb/astra/releases/latest/download/Astra.exe) | Runs from anywhere |
| macOS 11 or later | [Astra-macOS.dmg](https://github.com/eimacon-gtb/astra/releases/latest/download/Astra-macOS.dmg) | Apple silicon and Intel |

The files are not signed by a registered publisher yet, so Windows or macOS may warn you the first time. See the [Windows](docs/windows.md) and [Mac](docs/macos.md) guides. On a Mac, Astra also needs your permission before it can click.

## Quick start

1. Open Astra and choose your clicks per second (CPS) in the **Autoclicker** tab.
2. Press `F6` to start, and `F6` again to stop.
3. Press `F8` at any time to stop at once.

You can change both keys. On a Mac keyboard, hold `fn` for F1 to F12.

## What it does

- **Autoclicker:** up to 100 CPS, or 400 if you raise the limit in Settings. Set how long each click is held, the left, right or middle button, and whether the key toggles or is held.
- **Gen:** rolls a random CPS and hold time inside a range you set.
- **Movement:** SOCD for A/D, W/S and your own key pairs, so holding both no longer stops you. Also mouse sensitivity and acceleration.
- **Macros:** one hotkey each for the Davey, Taliyah and Lumen kits.
- **Tweaks:** Game Mode, Roblox graphics flags, a DNS speed check and a cleaner. Windows has more of these than macOS.
- **Profiles:** save your settings under a name and switch between them.

The Music tab is a placeholder. The player is not ready yet.

<table>
  <tr>
    <td><img src="docs/images/home.webp" alt="Home tab with the clicker, Game Mode and macros"></td>
    <td><img src="docs/images/clicker.webp" alt="Autoclicker tab running at 12 CPS"></td>
  </tr>
  <tr>
    <td><img src="docs/images/movement.webp" alt="Movement tab with SOCD turned on"></td>
    <td><img src="docs/images/macros.webp" alt="Macros tab with the three kit macros"></td>
  </tr>
</table>

## Is it safe?

You can read every line of the app here, and [build it yourself](docs/building.md). The files in each release are built from this repository by [GitHub Actions](.github/workflows/ci.yml).

Astra has no accounts, ads or telemetry. The DNS check pings public DNS servers, and that is the only network traffic Astra's own code creates. Settings stay on your computer.

Autoclickers and macros can break a game's rules and get an account banned. Check the rules before you use one.

## Guides

- [Windows: install, settings and what the tweaks change](docs/windows.md)
- [macOS: install, permission and differences](docs/macos.md)
- [Build, test and release](docs/building.md)
- [Contribute](CONTRIBUTING.md)

Found a bug or have an idea? [Open an issue](https://github.com/eimacon-gtb/astra/issues/new/choose).

## License

Astra's code is under the [MIT License](LICENSE). You can use, change, fork and share it, as long as you keep the license notice.

The license does not cover work that belongs to others: the Satoshi typeface (Indian Type Foundry), the BedWars kit images, and the Tabler (MIT) and Material Symbols (Apache 2.0) icons. Those keep their own terms.

---

Not affiliated with Roblox Corporation.
