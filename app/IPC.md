# Between the program and its pages

The shapes are in `ui/src/api.ts`; `fixtures/views/*.json` pins them for the tests of both sides. What the mod writes
(`events-*.jsonl`) did not change in 0.2.
New in 0.2 are `stash-*.json`, one per account and league, replaced as a whole while the stash is open; `fixtures/stash.json` is the
agreed format.

## Commands

| Command | Arguments | Answer | Since |
|---|---|---|---|
| `get_state` | | `AppState` | 0.1 |
| `get_session` | `id` | `SessionView` | 0.1 |
| `get_history` | | `HistoryRow[]` | 0.1 |
| `get_runs` | | `RunView[]`, every map of every session | 0.2 |
| `get_loot` | `session?`, `map?` | `LootView`, pickups added up by item | 0.2 |
| `get_finds` | `base`, `name`, `rarity`, `session?` | `Find[]`, the last 200 pickups of one item | 0.2 |
| `get_stash` | | `StashView[]`, the last one looked into first, at the prices of now | 0.2 |
| `get_prices` | | `PricesView` or null without Live Economy | 0.2 |
| `get_storage` | | `Storage` | 0.2 |
| `export_loot` | | the file written, null when cancelled | 0.2 |
| `start_session`, `end_session` | | | 0.1 |
| `answer_question` | `keepGoing` | | 0.1 |
| `rename_session` | `id`, `name` | | 0.1 |
| `delete_session` | `id` | | 0.1 |
| `get_settings`, `save_settings` | `settings` | `Settings` | 0.1 |
| `pick_folder` | | `FolderCheck`, null when cancelled | 0.1 |
| `move_overlay` | | | 0.1 |
| `reset_overlay` | | | 0.2 |
| `ready` | | | 0.1 |

The overlay's page may only call `overlay_ready`, `finish_moving`, `overlay_height` (`height`) and `change_overlay` (`mode`,
`scale`); the last two are new in 0.2.

## Events

| Event | To | What | Since |
|---|---|---|---|
| `state` | main | `AppState`, when something changed | 0.1 |
| `looted` | main | value of a pickup in chaos, or null | 0.1 |
| `motion` | main | whether the window should animate | 0.1 |
| `settings` | main | `Settings` changed from the overlay | 0.2 |
| `overlay` | overlay | what it shows; in 0.2 also its mode, opacity, parts, session, categories and valuable drops | 0.1 |

## History file

Version 2 added to each pickup whether its price was of that hour (`market`) or of another one
(`older`). Version 3 adds what a map was like (`runs.opened`, JSON, null when its opening was not seen) and the table `costs`: what
went into the map device and, with `rolling`, the currency used on the map, each with its price. Older files are converted on the
first start, after a copy is made as `history-v1.db` or `history-v2.db`.

New in 0.5: the history is at version 4, with `kills_normal`, `kills_magic`, `kills_rare`, `kills_unique` and `gold` on `runs`, null
when nobody counted. `tally` (`kills`: normal, magic, rare, unique; `gold`) on maps, sessions and the overlay. The window `kills` gets
the same `overlay` event and may call only `overlay_ready`; `finish_moving` ends moving for both windows.

New in 0.4: `offers` on `PricesView`, when poe.ninja was asked last, null before. `market` and `older` now also stand for its prices.
The answers are kept in `market.json` beside the history.

New in 0.3: `cost` on sessions, history rows, runs and the overlay, with `costs` and `opened` on maps and runs, and `costed` (of how
many maps the cost is known) on history rows.
