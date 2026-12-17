# Vaalforged Tracker

Writes map visits, picked-up items and the contents of your stash to files for the Vaalforged Tracker program.

Author: Vaalytics · Version: see `mod.json` · Works with LocalExile 0.7.3-beta

## What it does

Nothing changes in the game. While you play, the mod writes a line to `data/mods/vaalforged-tracker/events-<day>.jsonl`
when you enter or leave an area, finish a map, pick up an item, use currency on a map or open one in the map device. The Vaalforged Tracker program reads that file and shows
your maps, loot and its value. Days are UTC. Files older than 30 days are deleted.

While your own stash is open it also writes what lies in each tab to `stash-<id>.json`, one file per account and league, and
again when something in it changes. It only reads the stash. Guild and merchant tabs are left out.

For a map you open it writes down the modifiers, item quantity, rarity, pack size and quality, and what the map device took.

## What is counted

Items you pick up from the ground, with the amount you really got: an item that did not fit is not counted, and a stack
that fitted in part counts that part.

Not counted:

- gold, quest items, and items a player dropped;
- items that never lie on the ground, such as rewards from windows and opened Stacked Decks;
- items another mod picks up for you, such as a loot pet.

When two players in one area click the same item within the same moment, it can be counted for both. An exact answer needs
a hook for a finished pickup in LocalExile (`Requires LocalExile Update`).

## Chat commands and settings

None.

## Requirements

- LocalExile 0.7.3-beta (listed in `compatibleClientVersions`).
- No client extension needed.
- The Vaalforged Tracker program, to see anything. Prices come from the Live Economy mod.

## Install

Waypoint: Mods → install from folder, or copy the release zip's contents to `Mods/Binaries/vaalforged-tracker/`.
`/mod` lists it; `/mod_disable vaalforged-tracker` turns it off.

## Compatibility

- Leagues: all (`"leagues": "all"`).
- Saved data: only the event files in `data/mods/vaalforged-tracker/`. Deleting them is safe.
