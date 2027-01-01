# To check in the game

Everything below needs the real game and has not been tried yet. Tick what works; note the time of anything that does not.

1. [ ] Pick up a single item, then a stack: the right amounts, once each.
2. [ ] With a full inventory click an item several times: nothing is counted.
3. [ ] With an almost full inventory click a big stack: only the part that fitted is counted.
4. [ ] Drop an item and pick it up again: it is not counted twice.
5. [ ] Pick something up and take the portal at once: it is counted.
6. [ ] Go to the hideout and back to the same map: the time pauses, then continues.
7. [ ] Enter a boss arena or a side area: it stays the same map.
8. [ ] Run two maps in a row: the overlay says "Map 2".
9. [ ] End a session, start another, open the first in History.
10. [ ] Overlay over the real game: readable, and it never takes a click or the focus.

Not tried on the development machine either:

11. [ ] Drag the window by its top, resize it by an edge and a corner, double-click the top to maximise.
12. [ ] Settings, "Move overlay": drag the band, change its size and mode with its buttons, press Done, return to the game: it
        stays as you left it, also after the program starts again.
13. [ ] On a screen scaled to 150 %: the window, its crests and the overlay look right.
14. [ ] Run the installer, start from the Start menu, uninstall.
15. [ ] With no session running enter a map and pick nothing up: a session starts at once.
16. [ ] Stand still in a map for 4 minutes with the game in front: the clock goes on and no notice appears.
17. [ ] Close the program maximised and start it again, several times: it always opens and answers clicks.
18. [ ] Overlay, expanded, over the real game: readable, not in the way, and the pickups appear under the panel.
19. [ ] Update from 0.1.1: the old sessions are all in History with the same values, and `history-v1.db` lies beside `history.db`.
20. [ ] Loot of each kind lands in its category: currency, scarab, divination card, map, unique, rare, gem.
21. [ ] Open your stash, then the Stash page: every tab is there in the same order with its name, colour and contents, map and
        unique tabs included, and the counts of a few items match the game.
22. [ ] Move an item between two tabs with the stash open: the page follows within a few seconds, and the game does not stutter.
23. [ ] The Stash page shows no guild or merchant tabs, also when you had one of those open.
24. [ ] Use 3 Chaos Orbs on a map, open it with two scarabs and go in: "Map and cost" shows the same modifiers, quantity, rarity
        and pack size as the game does, 3 Chaos Orbs and both scarabs.
25. [ ] Roll two maps one after the other and run the first: it costs only its own orbs.
26. [ ] Put a rolled map into the stash, restart the server, take it out and run it: its orbs are still counted.
27. [ ] Open a map with fragments alone, and enter a map a friend opened: the first has a cost, the second none.
28. [ ] Update from 0.2.3: the old sessions have the same values and no cost, and `history-v2.db` lies beside `history.db`.
29. [ ] Pick up an unidentified unique: the tracker names it and shows its price, and after identifying it is the same one.
30. [ ] Unplug the network, start the program: it works with the prices it has, and nothing hangs.
31. [ ] Update from 0.3: uniques whose name is known, maps and gems found earlier have an estimate (≈) after a minute or two.
32. [ ] Kill monsters in a map, some with minions or traps: the counts go up within a second or two, by the right rarity.
33. [ ] Pick up gold: the line under the overlay goes up by the amount the game shows.
34. [ ] Settings, "Move overlay": both windows can be dragged, stay after Done and after the program starts again.
35. [ ] Update from 0.3: the old sessions are all there without kills, and `history-v3.db` lies beside `history.db`.
36. [ ] When a version after 0.6.0 is out: the message shows at the start, "Update now" installs it, and the tracker starts again
    with the same sessions and settings. "Later" leaves everything as it is.
37. [ ] Press Pause inside a map, pick something up and kill a few monsters, then Resume: none of it is in the session, the map's
    time stood still, and the overlay said "Paused" meanwhile.
38. [ ] Inside a map, choose it on the Session page and press Remove map: it is gone, what you pick up next and after going out
    and back in does not count, and the next map counts again.
