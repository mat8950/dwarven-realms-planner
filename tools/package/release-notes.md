## 0.3.7: the December patches (10 to 15 December)

Season 0 engine, tested up to game build 27444596 (the 15 December patch). Still a work in progress.

**Sigil charge follows the 15 December patch**

- An attack now charges its sigil by the time it takes: 1.36 charge per second of attack, read from the game.
  A slow attack charges as much per second as a fast one, and attack speed no longer makes sigils fire faster.
  The rotation now favours the attack with the most damage per second. A basic swing still gives 0.5 to each sigil.

**DPS: new sources counted**

- **Sigil Surge** card: +25 % to the attack after a sigil fire.
- **Ossuary** (Bonecaller): one Skeleton Brute per Echoed Torment cast, 10 s, 4 at most, blows of 30 % of the
  primary attack's hit. The rotation counts them, within their limit.
- **Dark Orbit** (Dark Mage): motes at 25 % of Discharge's hit.
- **Holy Cross** (Templar): ticks at 30 % of God's Wrath's hit.
- **Unbroken** +20 % a copy, **Warband** +40 % to minions and summons, **Warlord's Banner** on summoning sigils,
  **Stormheart** arcs.
- Oath nodes with a fixed share now use the hit of the attack their text names (13 December patch).

Not counted yet: Blood Furnace, Enlightenment (Zen Master), weapon attack projectiles and ticks, minion buffs,
Element and Deep rune words. The app lists them in its notes.

The game's new "Damage by source" list can be compared with the planner's numbers.

**After installing:** the game was updated, so open "Game data" and extract again. If the extraction asks for new
mappings, follow the steps on that screen.

## Install (Windows 10/11)

1. Download **Dwarven-Realms-Planner-…-win64-setup.exe** below and run it. Nothing else to download.
2. Windows may say "Windows protected your PC" (the app is not signed yet). Click **More info**, then **Run anyway**.
3. Open **Dwarven Realms Planner**. The first start takes about 5 minutes, once: the app guides you (find the game, read it once, extract the data).

From version 0.2.1 the app updates itself: when a new version is out, an **Update** button appears in the top bar. One click installs it and restarts the app. You will not need to download anything again.

**Already on an older test version (0.1.x, 0.2.0, or the zip)?** Run this setup once. It replaces the old copy, and your data (game data, history, builds) is kept.

**Linux:** download the `.AppImage` (it updates itself; make it executable, then run it), or the `.deb` / `.rpm`.

**Prefer to build it yourself?** The code is open: `git clone https://github.com/mat8950/dwarven-realms-planner.git`, then follow "Running the app from source" in the README. You can use the ready-made executable or your own build.

The planner contains no game data. It reads the data from your own installation of Dwarven Realms.
This project is not affiliated with or endorsed by Crater Studios.
