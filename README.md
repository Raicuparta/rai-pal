# Rai Pal

[![Raicuparta's VR mods](https://raicuparta.com/img/badge.svg)](https://raicuparta.com)

![rai-pal](./repo-assets/screenshot.png)

## Install

### Windows

Download Rai Pal:

[![Download for Windows](https://shields.io/badge/-🪟_Download_Rai_Pal_for_Windows-3c7dcf?style=for-the-badge)](https://github.com/Raicuparta/rai-pal/releases/latest/download/RaiPal.exe)

or install via winget:

```
winget install Raicuparta.RaiPal
```

### Linux

Download the AppImage:

[![Download for Linux](https://shields.io/badge/-🐧_Download_Rai_Pal_for_Linux-dc4131?style=for-the-badge)](https://github.com/Raicuparta/rai-pal/releases/latest/download/RaiPal.AppImage)

## What's this?

A mod manager for all kinds of game mods, specifically for when you have large PC game libraries and want to find, install, and manage mods for your thousands of games. Some features:

- Find installed games from supported providers.
- Find owned (but not necessarily installed) games from supported providers:
  - Steam
  - GOG (requires GOG Galaxy on Windows, or Heroic on Linux)
  - Epic (requires official Epic lanucher on Windows, or Heroic on Linux)
  - Itch.io (requires Itch launcher)
  - PC Xbox (Windows only)
- Add games manually by dropping their executable on Rai Pal's window.
- Detect relevant information about each game, such as their game engine and engine version.
- Install/run the correct version of mods, _without_ manual steps like changing launch arguments, etc.
- Update mods.

## Mods

Some of the popular mods that you can install with Rai Pal:

- **[UEVR](https://github.com/praydog/uevr)**: Unreal Engine VR Mod.
- **[UUVR](https://github.com/raicuparta/uuvr)**: Universal Unity VR Mod.
- **[Everyone](https://github.com/raicuparta/everyone-client)**: Universal Multiplayer for Unity, Unreal, Godot (and more) games.

## Deep links

Rai Pal registers the `rai-pal://` URL scheme (also known as protocol urls).

| Link                                                             | Description                                                                                  |
| ---------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| `rai-pal://add-mod-source?url=<url>`                             | Ask the user to add a custom mod database (same as pasting a URL in the mod sources dialog). |
| `rai-pal://install-mod?providerId=<id>&gameId=<id>&modId=<id>`   | Install a mod for a game.                                                                    |
| `rai-pal://uninstall-mod?providerId=<id>&gameId=<id>&modId=<id>` | Uninstall a mod from a game.                                                                 |
| `rai-pal://run-mod?providerId=<id>&gameId=<id>&modId=<id>`       | Run a game with a mod.                                                                       |

To know what values you can pass to `providerId`, `gameId`, and `modId`, check the "Debug Data" buttons in Rai Pal (available in the games tab when selecting a game, and in the mods tab when selecting a mod).

## License

    Rai Pal
    Copyright (C) 2026  Raicuparta

    This program is free software: you can redistribute it and/or modify
    it under the terms of the GNU General Public License as published by
    the Free Software Foundation, either version 3 of the License, or
    (at your option) any later version.

    This program is distributed in the hope that it will be useful,
    but WITHOUT ANY WARRANTY; without even the implied warranty of
    MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
    GNU General Public License for more details.

    You should have received a copy of the GNU General Public License
    along with this program.  If not, see <https://www.gnu.org/licenses/>.
