# Orbe

A game launcher for Windows. It puts the games installed through several launchers into one library, with an interface inspired by the PlayOnline Viewer.

![Home screen](docs/inicio.png)

![Library](docs/biblioteca.png)

![Launchers](docs/launchers.png)

![Library as covers, dark mode](docs/tema-escuro.png)

The screenshots show the demo mode (`orbe.exe --demo`), with an invented library. The real cover art in them is read from the local Steam cache, belongs to its owners and is not part of the project. Without Steam, the demo uses drawings made for the project.

## Supported launchers

Steam, Epic Games, Xbox, GOG, EA App, Ubisoft Connect, Battle.net and Riot Games. You can also add games by hand, pointing to an `.exe` or a shortcut.

Current state:

- Detection has been confirmed on a real install only for Steam, Xbox and Battle.net.
- Epic Games, GOG, EA App, Ubisoft Connect and Riot Games were written from the known file formats and have not been tested on a real install yet.
- Physical controllers have only been partly tested.
- Play time tracking has not been tested with a real game yet.

## What it does

- Library as a list or as covers, sorted by recent, name or hours.
- Filters by launcher, favorites, duplicates and hidden games; the same game on two launchers can show as one entry.
- Search, favorites, rename and hide games.
- Opens each game through its launcher or directly from the executable.
- Counts play time by watching running processes. For Steam, it also reads the hours Steam itself records.
- Keyboard, mouse and controller, with an on-screen keyboard.
- Closing the window keeps Orbe in the Windows notification area (tray), muted; click the icon to bring it back, or right-click to quit. This can be turned off in Settings > General or in the first-run setup.
- Eight colour themes, in light, dark or following Windows.
- Six languages: Portuguese (Brazil), English, Spanish, Japanese, Korean and Simplified Chinese.
- Sounds and music, full screen, interface scale and an option to start with Windows.

## Installing

1. Download `orbe-<version>-windows-x64.zip` from the [releases page](https://github.com/joaovitorxn/orbe/releases/latest).
2. Extract it to any folder.
3. Run `orbe.exe`.

The program is not code-signed, so Windows SmartScreen may warn you on the first run. If it does, click "More info" and then "Run anyway". The `.sha256` file in the release lets you check the download.

## Updating

From 0.1.1 on, Orbe can update itself. When there is a newer version, a notice appears at the top. Nothing is downloaded or installed until you press "Update". Orbe then downloads the release, checks its size, SHA-256 and version, replaces `orbe.exe` and restarts. If the new version does not open, Orbe puts the previous one back, with your data as it was, and tells you. You can also check by hand in Settings > General > "Check for update".

- It does not update while a game is being tracked.
- If Orbe cannot write to its own folder, it offers to open the releases page instead.
- To recover by hand (the power failed during the swap and `orbe.exe` is missing, or a new version will not open): delete `orbe.exe` if it is there and rename `orbe.exe.old` to `orbe.exe`. The `.old` file is kept until the new version has opened.

Version 0.1.0 has no updater: download the new zip once by hand, close Orbe and extract it over the old folder. Your data is kept.

## Network

Orbe's own code connects only to GitHub, only for updates:

- When it opens, it asks `api.github.com` for the latest release of this repository. This is on by default, and the first request is made on the first run, before you can reach the settings.
- When you press "Check for update", it asks the same thing.
- When you press "Update", it downloads the zip from `github.com`, which redirects to a `*.githubusercontent.com` address.

The requests are HTTPS, use the Windows proxy settings and send the User-Agent `Orbe/<version>`, with no cookies, identifiers or usage data. As with any connection, GitHub sees your IP address.

To turn the automatic check off, use Settings > General > "Check updates on startup". With it off, Orbe only connects when you press one of the buttons above. The demo mode never connects.

The launchers Orbe opens use the network as usual.

## Your data

- Orbe's data (the `orbe.db` database, the covers you choose and, during an update, the download and a copy of the database) is in `%LOCALAPPDATA%\Orbe`.
- Launcher files and registry entries are only read.
- The only registry entry Orbe writes is the user's `Run` entry behind "Start with Windows".

To remove Orbe, turn off "Start with Windows", then delete the program folder and `%LOCALAPPDATA%\Orbe`.

## Building

Requirements: Windows, Rust (tested with 1.100.1, `x86_64-pc-windows-msvc` toolchain) and the Visual Studio C++ build tools with the Windows SDK.

```
cargo build --release
```

The executable is at `target\release\orbe.exe`. To make the distribution zip, without paths from your machine in the executable, use `scripts\pacote.ps1`.

## Credits

- M PLUS Rounded 1c font, under the SIL Open Font License 1.1.
- Epic Games, GOG, EA, Ubisoft, Battle.net and Riot Games icons: shapes from [Simple Icons](https://simpleicons.org) (CC0 1.0).
- Steam and Xbox symbols: from SVGs that Steam itself installs.
- The demo cover drawings and the sounds were made for the project.
- In demo mode, if Steam is installed, some games show the art it already stored on the computer (read only). That art belongs to its owners and does not ship with Orbe; in this repository it appears only in the screenshots above.
- Rust libraries and their licences are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt).

Names and trademarks belong to their owners. Orbe is not affiliated with Valve, Epic Games, Microsoft, GOG, Electronic Arts, Ubisoft, Blizzard, Riot Games or Square Enix (PlayOnline).

## Licence

Orbe's code is distributed under the GNU General Public License, version 3 (GPL-3.0-only). The full text is in [LICENSE](LICENSE). Fonts, libraries and other third-party items keep their own licences.
