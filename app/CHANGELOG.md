# Changelog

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
