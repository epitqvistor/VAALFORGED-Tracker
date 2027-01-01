# VAALFORGED: Tracker

> [!CAUTION]
> **Work in progress.** The program and the mod pass their automated tests, but only a part has been tried in the real game
> so far. [TESTING.md](TESTING.md) lists what is still to be tried.

Shows what your LocalExile maps earn: time in the map, the value of the loot, what dropped and how many maps you ran.
Sessions are saved, so you can look back at an evening of mapping later.

It has two parts:

- **The mod** (`mods/vaalforged-tracker/`) runs in the LocalExile server and writes down map changes, pickups, kills, gold and what lies in your stash.
- **The program** (`app/`) is a Windows application that reads those notes. It shows the session in a window and as an
  overlay over the game. It never touches the game's process: it reads the notes, prices, names and pictures from files.
  For prices it asks GGG and the website poe.ninja, and for newer versions of itself GitHub.

## Required mod

The tracker needs one mod, installed and turned on in LocalExile:

| Mod | Author | Where to get it | What it does for the tracker | Without it |
|---|---|---|---|---|
| **Vaalforged Tracker** (`vaalforged-tracker`) | Vaalytics | this repository | writes down your maps, pickups and stash | **nothing works**: no maps, no loot, no overlay |

**No other mod is needed**: from version 0.8.0 the program gets the prices itself, so neither Live Economy nor LE.trade is
needed for them. If you use one of them for Faustus, keep it; the tracker does not mind. The LECE client extender is not
needed either.

What mods such as Currency Aura or a loot pet pick up for you counts too, from version 0.6.0 of the mod, while you play alone.

You also need:

- **LocalExile 0.9.1-beta** (0.7.3-beta to 0.9.0-beta work too), the versions the mod is built for;
- **the tracker program** for Windows, from this repository (see below);
- **Microsoft Edge WebView2**, which Windows 11 already has; the installer downloads it if it is missing;
- the game in **windowed or borderless** mode, for the overlay.

## Install

1. In Waypoint's **Browse** panel add `https://github.com/epitqvistor/VAALFORGED-Tracker`, install the mod
   **Vaalforged Tracker** and restart LocalExile.
   Waypoint installs it from the mod's own release (`vaalforged-tracker-v<version>`, with `vaalforged-tracker-<version>.zip`),
   which a LocalExile release needs; a LocalExile source checkout can also build it from `mods/vaalforged-tracker`.
   Without Waypoint, extract that zip into `Mods/Binaries/vaalforged-tracker/`.
2. Download the installer, `Vaalforged.Tracker_0.10.0_x64-setup.exe`, from the
   [newest release](https://github.com/epitqvistor/VAALFORGED-Tracker/releases/latest) and run it. It installs for your user only and needs no administrator rights.
   The installer is not signed, so Windows SmartScreen may say "Windows protected your PC". Choose "More info", then
   "Run anyway", if you got the file from a place you trust.
3. Start the program and choose your LocalExile folder: the one that holds `Client` and `data`. The first prices are there
   after about a minute.

### Updates

From version 0.6.0 the program updates itself. When it starts it asks GitHub for the newest version; if there is one, a
message says what changed, and **Update now** downloads it, installs it and starts the tracker again. Your sessions and
settings stay. The button **Check for updates** and the switch for looking at the start are in **Settings**.

Every update is signed, and the program refuses one that is not. The mod is not updated this way: when a version needs a
newer mod, its list of changes says so.

## Use

A session starts by itself when you open a map, and ends when you press **End session**. After a break of 8 hours a new
one starts, and the tracker asks whether you would rather continue the old one. Going to the hideout pauses the map's time.

**Pause** on the Overview and Session pages stops the count until you press **Resume**: no time, no maps, no loot, no kills or
gold. Use it to test something without ending your session. The mod reports kills and gold every few seconds, so a few
around the click may land on the other side of it. A map opened more than 8 hours after the pause ends it, and the tracker asks
as after any long break.

**Remove map**, beside the name of a chosen map, takes that map out of the session with its time, loot and cost, after a question:
for the map you ran while you forgot to pause. It works in the running session and in a saved one. If you are still in that
map, or go back to it, the rest of it does not count either. A saved session keeps at least one map; delete the session instead.

**Reset** on the Overview page sets every statistic back to zero, after a question. The old history stays in the data folder as
`history-before-reset-….db`.

| Page | What it is for |
|---|---|
| **Overview** | the running session at a glance, or the last one: value, time, best drop, latest valuable drops, value per hour from session to session |
| **Session** | the running session: each map and every pickup, with search, categories, sorting and charts; what each map was like and what it cost |
| **Maps** | every run of every session: which maps pay best, what each one gave and cost; **What pays** compares them by modifier, quantity, rarity, pack size, quality or scarab |
| **Loot** | everything you ever picked up, by category, with each find and what the item is worth now |
| **Stash** | every tab of your stash with its value, and what each thing in it is worth now |
| **Economy** | what your loot is worth and how sure that is, what went into your maps, and how prices moved |
| **History** | saved sessions: search, sort, rename, delete, and compare two to four of them |
| **Settings** | look (Red, Stars, Abyss, Breach, Maven, Delirium), overlay, currency, what counts as valuable, export to CSV, where your data lies |

**The stash** is read while you have it open in the game, so open it once and the page fills a moment later. It shows what was
there when you last had it open, at the prices of now. Guild and merchant tabs are left out. This needs version 0.2.0 of the mod.

**Cost and profit.** A map costs what went into the map device beside it, such as scarabs and fragments, and the currency you
used on it, at the prices of that time: 14 Chaos Orbs of rolling are 14 c. The cost follows the map, so a map rolled today and run
tomorrow costs tomorrow's session. Profit is the value of the loot without that cost. The map itself counts at
what players ask for a plain one, and a map you never run costs nothing. Only maps you open yourself are counted, from
version 0.3.0 of the mod on; older ones show no cost. Crafting at the map device or a bench is not seen.

**Gold and kills.** A line under the overlay shows the gold that came in and the monsters killed in this map. The *kill counter* is a
small window of its own with normal, magic, rare and boss monsters, for the map and the session. Both can be switched off in
Settings, and **Move it** lets you drag it on its own. Kills of your minions, totems and traps are yours too. Every unique
monster counts as a boss, rogue exiles included. This needs version 0.5.0 of the mod.

**What pays** holds the maps with one modifier against all your other maps. Single drops swing such numbers a lot, so a difference
that luck alone could explain is marked with a question mark.

**The overlay** has two modes. *Compact* is the band: this map's time and loot, the number of the map, the session's time and
value. *Expanded* adds a panel, a window of its own: the session per hour and per map, this map against your average, its loot by
category and the last valuable drops. Press **Move it** in Settings to drag the band and the panel, each to its own place, change
their size and switch the mode; opacity and the parts shown are in Settings too. It lets every click through to the game.

**Prices** are those of the time an item was picked up, give or take three hours. They come from two places:

- **GGG**, for everything the Currency Exchange trades. Once an hour the program loads what GGG publishes about the official
  exchange, and works out the prices of Standard and of the current league from the last week. The first time that is about
  10 MB. Faustus in your game can ask other prices, as those come from LocalExile or from a price mod. While GGG cannot
  be reached the last known prices stay, and the Economy page says why there are no newer ones.
- **[poe.ninja](https://poe.ninja)** for the rest: uniques, maps, gems and what the exchange has no price for. The program asks it
  every three hours for the league in those prices. Nothing about you or your loot is sent, only the league's name.

**Prices of** in Settings, Pricing, says whose prices count. **Automatic** takes Standard's for a character in Standard and
the current league's for all others. **Current league** takes those of the league that runs now, whatever its name, for every
character, and a league chosen by its name takes that one's. The list holds the leagues GGG has trades of, so a new league
appears in it by itself; once a chosen league is over, the current one counts. Loot that was counted already keeps its price.

A value marked with ≈ is an estimate: a price of another time, a price from
the current league for what is hardly traded in Standard, the last price from an earlier league for things that are no longer
traded, or a unique that comes in versions of very different worth, where the most offered one counts. Five and six links are not
seen, and a gem counts as one of level 1. A unique has a price before you identify it, from version 0.4.0 of the mod on. Rares,
plain equipment and the few things nobody offers have no price; they are listed without one and left out of every total. Loot that
had no price when you found it gets an estimate as soon as there is one.

You can close the program while you play. The mod keeps writing, and the program catches up the next time you open it.

**Counted:** items you pick up from the ground in maps, gold that comes in while you are in a map, and kills.
**Not counted:** quest items, items you dropped yourself, rewards from windows such as opened Stacked Decks, and, in a party,
what another mod picks up for you.

**Mods that pick loot up for you** (auto-loot, auto-stash, a loot pet): turn on Settings, Tracking, "Count what other
mods pick up". Off, which is the default, only what you click counts, so nothing that leaves the ground some other way
ends up in your loot.

**Leave things out:** Settings, What counts, turns whole kinds off, such as maps, fragments or divination cards, and
"Don't count it" in an item's details on the Loot page leaves out one item. They go from the loot, its value, the profit,
the overlay and the history, older sessions too, and come back when you count them again.

The program keeps its history, settings and converted pictures in `%APPDATA%\Vaalforged Tracker`.
Versions 0.3 and 0.5 convert an older history once and leave a copy of it there as `history-v1.db`, `history-v2.db` or `history-v3.db`.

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

`npm run release` builds the signed installer and the files of a release in `app/out/<version>`, and prints the command that
publishes them. It needs the publisher's private key, which is not in this repository.

`cargo run -p tracker-core --example fake_events -- <folder> --live` writes believable events. A debug build reads them
from `TRACKER_EVENTS_DIR` and keeps its own files in `TRACKER_DATA_DIR`. `TRACKER_GAME_EXE` names a program that stands in
for the game, so the overlay can be seen without it.

## Contributing

Ideas and problems go in the [issues](https://github.com/epitqvistor/VAALFORGED-Tracker/issues); for code see
[CONTRIBUTING.md](CONTRIBUTING.md). Made by Vaalytics, licensed under [MIT](LICENSE).
