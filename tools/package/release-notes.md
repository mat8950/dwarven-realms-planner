## Season 0 "Utter Chaos": first planner version for the new game (work in progress)

The season patch moved Dwarven Realms to Unreal Engine 5.8 and rewrote its stat code in C++. The planner's old
engine ran the game's blueprint code, which no longer exists. This version adds a new engine, written from the
game's data and its native code, for game builds 27085696 and later (tested up to 27181205).

**This version is not finished.** What works:

- the season character: equipment and item editing (lines, runes, monograms), stats panel, oath tree with sigil
  choices, rupture cards, elven tree, main tree;
- DPS by attack and by sigil, with the sigil charge rules from the game code (charges per hit, charges needed
  per sigil, fire ceilings, linked attack vs basic swing);
- **Best build**: searches oaths, oath points, sigils and tree choices for the weapons you own, ranks them on
  DPS or boss DPS, shows the rotation, and loads any result as a what-if;
- a "Distance" setting (near / far) for the Close Quarters / Long Shot bonuses.

Not counted yet (the app lists them in its notes): some oath capstone effects, rune words and oathwords, Void
and minion charge, Overcrit, Sigil Insight points. Rankings that rely mostly on sigil fires should be checked in
game before you rebuild a character. Please report wrong numbers in the issues, with the game build and the
value shown in game.

Characters from before the season (game build 24115719) still open with the old engine.

**After installing:** open "Game data". The new game needs new mappings and a new extraction: install the
generator, start the game and load a character, close it, remove the generator, then extract.

## Install (Windows 10/11)

1. Download **Dwarven-Realms-Planner-…-win64-setup.exe** below and run it. Nothing else to download.
2. Windows may say "Windows protected your PC" (the app is not signed yet). Click **More info**, then **Run anyway**.
3. Open **Dwarven Realms Planner**. The first start takes about 5 minutes, once: the app guides you (find the game, read it once, extract the data).

From version 0.2.1 the app updates itself: when a new version is out, an **Update** button appears in the top bar. One click installs it and restarts the app. You will not need to download anything again.

**Already on an older test version (0.1.x, 0.2.0, or the zip)?** Run this setup once. It replaces the old copy, and your data (game data, history, builds) is kept.

**Prefer to build it yourself?** The code is open: `git clone https://github.com/mat8950/dwarven-realms-planner.git`, then follow "Running the app from source" in the README. You can use the ready-made executable or your own build.

The planner contains no game data. It reads the data from your own installation of Dwarven Realms.
This project is not affiliated with or endorsed by Crater Studios.
