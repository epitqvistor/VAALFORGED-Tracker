# VAALFORGED: Tracker

> [!CAUTION]
> **Work in progress.** The program and the mod pass their automated tests, but nothing has been checked in the real game
> yet, and there is no release to download. [TESTING.md](TESTING.md) lists what is still to be tried.

Shows what your LocalExile maps earn: time in the map, the value of the loot, what dropped and how many maps you ran.
Sessions are saved, so you can look back at an evening of mapping later.

It has two parts:

- **The mod** (`mods/vaalforged-tracker/`) runs in the LocalExile server and writes down map changes and pickups.
- **The program** (`app/`) is a Windows application that reads those notes. It shows the session in a window and as an
  overlay over the game. It never touches the game's process: it reads the notes, prices, names and pictures from files.

## Install

1. In Waypoint's **Browse** panel add `https://github.com/epitqvistor/VAALFORGED-Tracker`, install the mod
   **Vaalforged Tracker** and restart LocalExile.
2. Turn on the **Live Economy** mod if you want to see values. Without prices the tracker still counts items.
3. Run `Vaalforged Tracker_0.1.1_x64-setup.exe`, which for now you have to build yourself (below). It installs for your user only and needs no administrator rights.
   The installer is not signed, so Windows SmartScreen may say "Windows protected your PC". Choose "More info", then
   "Run anyway", if you got the file from a place you trust.
4. Start the program and choose your LocalExile folder: the one that holds `Client` and `data`.

The overlay needs the game in windowed or borderless mode.

## Use

A session starts by itself when you open a map, and ends when you press **End session**. After a break of 8 hours a new
one starts, and the tracker asks whether you would rather continue the old one. Going to the hideout pauses the map's time.

You can close the program while you play. The mod keeps writing, and the program catches up the next time you open it.

**Counted:** items you pick up from the ground in maps.
**Not counted:** gold, quest items, items you dropped yourself, rewards from windows such as opened Stacked Decks, and items
picked up by pets. Uniques and rares are listed without a price.

The program keeps its history, settings and converted pictures in `%APPDATA%\Vaalforged Tracker`.

## Build

Needs Rust, Node.js and the .NET SDK. Nothing from the game is in this repository or in the installer.

```powershell
dotnet test tests/Tracker.Tests
cd app
npm ci
npm test
cargo test --workspace
npm run tauri build
```

`cargo run -p tracker-core --example fake_events -- <folder> --live` writes believable events. A debug build reads them
from `TRACKER_EVENTS_DIR` and keeps its own files in `TRACKER_DATA_DIR`. `TRACKER_GAME_EXE` names a program that stands in
for the game, so the overlay can be seen without it.

## Contributing

Ideas and problems go in the [issues](https://github.com/epitqvistor/VAALFORGED-Tracker/issues); for code see
[CONTRIBUTING.md](CONTRIBUTING.md). Made by Vaalytics, licensed under [MIT](LICENSE).
