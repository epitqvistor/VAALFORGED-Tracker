# Vaalforged Tracker

Writes map visits, picked-up items, kills, gold and the contents of your stash to files for the Vaalforged Tracker program.

Author: Vaalytics · Version: see `mod.json` · Works with LocalExile 0.7.3-beta to 0.9.1-beta

## What it does

Nothing changes in the game. While you play, the mod writes a line to `data/mods/vaalforged-tracker/events-<day>.jsonl`
when you enter or leave an area, finish a map, pick up an item, use currency on a map or open one in the map device. The Vaalforged Tracker program reads that file and shows
your maps, loot and its value. Days are UTC. Files older than 30 days are deleted.

While your own stash is open it also writes what lies in each tab to `stash-<id>.json`, one file per account and league, and
again when something in it changes. It only reads the stash. Guild and merchant tabs are left out.

While you fight it writes down once a second how many normal, magic, rare and unique monsters died and how much gold came in.

For a map you open it writes down the modifiers, item quantity, rarity, pack size and quality, and what the map device took.

## What is counted

Items you pick up from the ground, with the amount you really got: an item that did not fit is not counted, and a stack
that fitted in part counts that part.

Items another mod picks up for you (Currency Aura, a loot pet, an auto-stash) are written down too, marked as taken: the program counts them only when "Count what other mods pick up" is on in its settings. LocalExile has no hook for that,
so the mod notes each item as it drops and looks at the ground four times a second: an item that left it without your
click was taken for you, even one taken the moment it fell. This only works while you are alone in the area; in a party it
may have been another player's, so it is not counted. A mod that takes items before they ever reach the ground is not
seen. When five or more items leave at once and the ground is left empty, the game cleared it (a Simulacrum wave
destroys every item on the ground), so none of them counts; neither does an item another mod took in that moment. An exact answer needs a hook for a finished pickup in LocalExile (`Requires LocalExile Update`).

Not counted:

- quest items, and items a player dropped;
- items that never lie on the ground, such as rewards from windows and opened Stacked Decks;
- items another mod picks up for you while another player is in the area.

Kills are those of your character, minions, totems and traps. In a party each player's kills are their own.

LocalExile has no hook for picked-up gold, so the mod compares how much gold your account holds from one second to the next.
Gold from other sources counts too when you get it inside a map, and gold spent in the same second hides what you picked up.
An exact answer needs such a hook (`Requires LocalExile Update`).

When two players in one area click the same item within the same moment, it can be counted for both. An exact answer needs
a hook for a finished pickup in LocalExile (`Requires LocalExile Update`).

## Chat commands and settings

None.

## Requirements

- LocalExile 0.7.3-beta, 0.8.0-beta, 0.9.0-beta or 0.9.1-beta (listed in `compatibleClientVersions`).
- No client extension needed.
- The Vaalforged Tracker program, to see anything. Prices come from the Live Economy mod or LE.trade, and poe.ninja.

## Install

Waypoint: Mods → install from folder, or copy the release zip's contents to `Mods/Binaries/vaalforged-tracker/`.
`/mod` lists it; `/mod_disable vaalforged-tracker` turns it off.

## Compatibility

- Leagues: all (`"leagues": "all"`).
- Saved data: only the event files in `data/mods/vaalforged-tracker/`. Deleting them is safe.
