# Changelog — Vaalforged Tracker

All notable changes to this mod. Versions follow `<major>.<minor>.<patch>` and match `version` in `mod.json`
(LocalExile-Mods: bump it in every change; release tag `vaalforged-tracker-v<version>`).

## [Unreleased]

## [0.6.3] - 2026-12-18

### Changed
- Works with LocalExile 0.9.1-beta, the latest release, and with 0.8.0-beta and 0.9.0-beta: `compatibleClientVersions`
  lists 0.7.3-beta to 0.9.1-beta, so Waypoint no longer marks it as made for another version. The mod itself is unchanged.
  CI and the mod release build use LocalExile 0.9.1-beta.

## [0.6.2] - 2026-12-18

### Added
- A pickup another mod made for the player is marked `"taken": true`, so that the program counts it only when the player
  says such a mod is in use.

### Fixed
- Items the game destroys are no longer counted as picked up. A Simulacrum wave clears every item off the ground, and
  0.6.0 and 0.6.1 counted them all: when five or more items go at once and none is left lying, nothing counts.

## [0.6.1] - 2026-12-18

### Fixed
- Items another mod takes the moment they drop, such as an auto-stash, now count: the mod notes each drop as it falls
  instead of only looking at the ground four times a second.

## [0.6.0] - 2026-12-17

### Added
- Counts what another mod picks up for you (Currency Aura, a loot pet, an auto-stash): an item that leaves the ground
  without your click is written down as picked up. Only while you are alone in the area.

## [0.5.0] - 2026-12-17

### Added
- Counts the monsters you and your minions kill by rarity, and the gold that comes in, once a second while there is something new.

## [0.4.0] - 2026-12-17

### Changed
- Writes down which unique it is also before it is identified, and whether it is Foulborn, so that the program can price it.

## [0.3.0] - 2026-12-17

### Added
- Writes down each map you open: its modifiers, item quantity, rarity, pack size, quality, and what the map device took.
- Writes down each currency item you use on a map, for what rolling it cost.

## [0.2.0] - 2026-12-17

### Added
- Writes what lies in your stash to `stash-<id>.json` while you have it open, for the program's Stash page.

## [0.1.1] - 2026-12-17

### Fixed
- A map is no longer written down before it is entered, which kept the program from starting a session in the first map.
- On LocalExile 0.7.3-beta an area change was written as a disconnect too, so loot from boss arenas and side areas was lost.
- A player who stands still keeps giving a sign of life every 30 seconds.

## [0.1.0] - 2026-12-17

### Added
- Writes entered and left areas, finished maps and picked-up items to a daily file for the Vaalforged Tracker program.
