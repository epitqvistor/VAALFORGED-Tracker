# Changelog

## 0.10.0

- A map can be taken out of a session, with its time, loot and cost: choose it on the Session page, or in a saved session in
  History, and press **Remove map**. Made for the map you ran while you forgot to pause. If you are still in that map, or go
  back to it, the rest of it does not count either.

## 0.9.0

- A session can be paused: **Pause** on the Overview and Session pages, **Resume** to go on. While it is paused nothing counts:
  no time, no maps, no loot, no kills or gold. Made for testing something in between without ending the session. The overlay
  says "Paused", and a pause outlives a restart of the tracker.

## 0.8.0

- No price mod is needed any more. The tracker works out the prices itself, once an hour, from what GGG publishes about
  the official Currency Exchange. Live Economy and LE.trade can stay for Faustus or go; the tracker does not mind. Only
  when it has no prices of its own, or its own are a day older, does it take those a price mod left in LocalExile.
- Settings, Pricing, "Prices of": **Automatic** (Standard's for characters in Standard, the current league's for all others,
  as before), **Current league**, or one league by name for every character. The list holds the leagues that run now, so a
  new one appears by itself. Loot counted already keeps its price.
- What is hardly traded, above all in Standard, gets its price of the last week, or an estimate from the current league, marked with ≈.
- For characters in Standard the totals, the Economy page and "Each now" go by Standard's prices, no longer the league's.
- When GGG cannot be reached the last known prices stay, and the Economy page says why there are no newer ones.

## 0.7.2

- The panel of the expanded overlay is a window of its own: **Move it** in Settings lets you drag the band, the panel and
  the kill counter each to its own place. The panel starts at the right edge of the game, and the band stays as small as
  in the compact mode.

## 0.7.1

- Uniques, maps and gems are priced by the league poe.ninja follows now when the price mod names one it no longer
  lists. LE.trade names Allflame, a league that is over: its offers froze when it ended, with some uniques at a hundred
  times what they cost now. Prices already counted stay as they were.

## 0.7.0

- Leave loot out: Settings, What counts, turns whole kinds off (maps, fragments, divination cards, currency and the
  rest), and an item's details on the Loot page have "Don't count it". What is left out goes from the loot, its value,
  the profit, the overlay and the history, older sessions too, and comes back when it is counted again.
- Settings, Tracking, "Count what other mods pick up": off by default, so only what you click counts. Turn it on with
  an auto-loot or auto-stash mod or a loot pet. It needs version 0.6.2 of the mod; what older versions wrote counts as
  clicked.
- Maps and fragments are two kinds now: Fragments holds fragments, breachstones, logbooks, memories and keys.
- Version 0.6.2 of the mod no longer counts items the game destroys, such as the ground a Simulacrum wave clears, as
  picked up. Version 0.6.0 and 0.6.1 did.

## 0.6.3

- Prices from LE.trade work as well as those from Live Economy; the program now says so, and no longer asks for Live Economy when LE.trade gives the prices. Use one of the two, not both.
- Version 0.6.0 of the mod also counts what another mod picks up for you, such as Currency Aura or a loot pet, while you play alone. The program works with mod 0.5.0 as well, without that.

## 0.6.2

- Overview: **Reset** sets all statistics back to zero, after a question. A copy of the old history stays in the data folder.
- Four new looks under Settings, Appearance: **Abyss**, **Breach**, **Maven** and **Delirium**. The overlay and the kill counter wear them too.
- The tracker looks for updates every hour while it runs, not only at the start.
- Needs version 0.5.0 of the mod, as before.

## 0.6.1

- Uniques show their own picture instead of the one of their base type.
- Skill gems and flasks are put together as in the game.
- Maps have their background, not only the number of the tier.
- Needs version 0.5.0 of the mod, as before.

## 0.6.0

- The tracker updates itself: a message at the start tells of a newer version, and one click downloads and installs it.
- Settings: a button that checks for updates, and a switch for looking at the start.
- Needs version 0.5.0 of the mod, as before.

## 0.5.3

- The kill counter has a band of its own with the totals, and a monster's portrait for each rarity, from your own game client.

## 0.5.2

- The slim band is back; its time and value are smaller, so they stay between the rails.

## 0.5.1

- The overlay never cuts the name of a drop: the valuable drops have a line each.
- The text of the panel and of the kill counter stays off their fading edges.
- Time and value sit inside the rails of the band.

## 0.5.0

- Gold and killed monsters of the map, in a line under the overlay.
- Kill counter: a small window of its own with normal, magic, rare and boss monsters, for the map and the session.
- The Session page tells monsters and gold of each map and of all.
- Needs version 0.5.0 of the mod.

## 0.4.0

- Uniques have a price, also before they are identified, and so do maps, gems, old divination cards, scarabs and other things the
  Currency Exchange has no price for. These prices come from poe.ninja, which the program asks every three hours.
- What is no longer traded, such as Obscured Delirium Orbs, has its last known price as an estimate.
- Loot and costs without a price get an estimate as soon as there is one, in saved sessions too.
- The map itself now counts towards its cost.
- Names of unidentified uniques need version 0.4.0 of the mod.

## 0.3.1

- Fixed: a Windows title bar and frame no longer appear around the overlay while you move it, or stay there afterwards.

## 0.3.0

- What a map cost: scarabs and fragments in the map device, and every orb used on it, at the prices of that time. Sessions, maps,
  history and the overlay show the profit.
- What a map was like: its modifiers, item quantity, rarity, pack size and quality, under "Map and cost" in a session.
- "What pays" on the Maps page compares your runs by modifier, quantity, rarity, pack size, quality, kind of map or scarab, and
  says which differences may be chance.
- Economy lists everything that went into your maps.
- Needs version 0.3.0 of the mod. Maps from before have no cost.

## 0.2.3

- The round badge of a map, in the lists and on the overlay, holds its painting instead of its Atlas sign.

## 0.2.2

- Maps have a painting: the art of a divination card that drops there, read from your own client. It is on the Maps page and
  beside the title of a session's map.

## 0.2.1

- The overlay's band no longer falls apart for a moment when you pick up something valuable.
- The same items are one line in a session's and a map's loot. "Every pickup" lists them one by one, as before.

## 0.2.0

- New window with eight pages: Overview, Session, Maps, Loot, Stash, Economy, History and Settings.
- Session: a table of every pickup with price each, total, map and time; search, categories, sorting, and charts for the session
  or one map.
- Maps: every run of every session, by map name or one by one, with the best and the poorest, and what a map gave.
- Loot: everything ever picked up, by category, with each find of an item and the change of its price since.
- Stash: every tab of your stash with its value, and the price of each thing in it, after you open the stash in the game. Needs
  version 0.2.0 of the mod.
- Economy: what your loot is worth and how sure that is: exchange price of that time, estimated from another time, traded but
  no price known, or not traded on the exchange.
- History: search, sorting, value per hour from session to session, and comparing two to four sessions side by side.
- Overlay: a second, expanded mode with the session's numbers, this map against your average, its loot by category and the
  last valuable drops. Opacity, the parts shown, and only valuable pickups can be chosen. While you move it, its mode and size can be
  changed on the spot.
- Settings: currency (chaos, divine or both), what counts as valuable, whether sessions start by themselves, and an export of all
  loot to CSV.
- Loot from 0.1 counts as estimated: that version did not write down which hour a price was from.
- Two of the same item picked up in the same moment no longer flicker, or lose a line.
- One damaged setting no longer resets all the others.
- Saved sessions are kept. The history file is converted once, and a copy of the old one stays beside it as `history-v1.db`.

## 0.1.1

- The first map starts a session by itself, also when the game writes a line before the map is entered.
- Loot without any price shows "No price" instead of 0.
- The window could hang for good when it was resized while the theme or the folder changed, or when it started maximised.
- Reading `client.db` leaves no files in the LocalExile folder when the server is off.

## 0.1.0

- First version: current session, history, settings, two themes, and the overlay.
