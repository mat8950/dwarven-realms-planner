## 0.3.6: hits per sigil fire, minions, runes, Runeforge Move

Season 0 engine (game builds 27085696 and later, tested up to 27286037, the 10 December patch). Still a work in
progress.

**DPS: new sources counted**

- **Sigil volleys.** A sigil fire was counted as one hit. The planner now reads each sigil's real number of hits
  from its sigil tree, and adds the answers you picked (ranks from your save). Area sigils hit every enemy in range:
  set the number of enemies in "Situation".
- **Necromancer army.** The minions of your oath attacks, from the game's minion groups, with their attack interval
  and damage share. A minion's base damage is not known yet: the planner uses your hit.
- **Runes.** Common rune words, Ancestral and Forgefather lines, and the oathwords that change sigil charge
  (Rapid Rite, Thane's Verdict, Anvil Cadence, Brawler's Due, Steady Aim, Hale Oath).
- **Monograms and cards.** Bloodlust and Life stacks at full in combat, Runelight, Crimson Thirst, Unbroken
  (R-PRISTINE, off with "low health") and Warlord's Banner.

**Inventory**

- **Filter** by equipment type (Scythe, Body, Bracers…) and by stats, across the bag and every stash. The stat list
  follows the checked types and gives the number of items for each stat.
- **Runeforge Move.** The game does not say which lines can move, so the planner shows it:
  - only 7 flat stats move: Damage, Armor, Max Health, Max Energy, Health Regeneration, Energy Regeneration,
    Life Steal (no %, chance, crit or multiplier);
  - "Move" lists the Unique and Flawless donors, best first. A dot on each item gives how many of its lines can move.
    Gold means a lucky or exceptional line, and ★ marks the best donor;
  - the legendary targets show the cost of their next move in Ancestral runes (before the forge's discount).

Not counted yet: weapon attack projectiles and ticks, minion buffs, Element and Deep rune words, sigil answers that
depend on kills, dashes or health. The app lists them in its notes.

**After installing:** if the game was updated, open "Game data" and extract again.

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
