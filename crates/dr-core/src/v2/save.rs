//! Reader of the oath-generation saves (UE 5.8): the character `<id>.sav`, its world `<id>_WRL.sav` (fort
//! containers) and the shared stash `stash_<account>_<season>_n.sav`. Uses uesave 0.7 (0.6 cannot read them);
//! files are only read.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, Cursor, Read};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::data::{enum_tail, rarity_value, stance_value, tag_of};
use crate::planner::Attr;

/// Root properties of a save as plain JSON, property names without their `_<index>` suffix.
pub fn load_json(path: &Path) -> Result<Json> {
    let mut buf = Vec::new();
    BufReader::new(File::open(path).with_context(|| format!("opening {}", path.display()))?).read_to_end(&mut buf)?;
    // error_to_raw: the new build's saves end with 20 bytes uesave does not know; they carry no character data.
    let save = uesave7::SaveReader::new().log(false).error_to_raw(true).read(Cursor::new(buf)).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    let json = serde_json::to_value(&save)?;
    Ok(strip(&json["root"]["properties"]))
}

/// `Level_0` -> `Level` in every object key (map entries are `{key, value}` objects and keep their keys).
fn strip(v: &Json) -> Json {
    match v {
        Json::Object(m) => Json::Object(
            m.iter()
                .map(|(k, x)| {
                    let k = match k.rsplit_once('_') {
                        Some((head, tail)) if !tail.is_empty() && tail.bytes().all(|c| c.is_ascii_digit()) => head,
                        _ => k.as_str(),
                    };
                    (k.to_string(), strip(x))
                })
                .collect(),
        ),
        Json::Array(a) => Json::Array(a.iter().map(strip).collect()),
        other => other.clone(),
    }
}

/// `[{key, value}]` (a serialised TMap) -> pairs.
fn map_entries(v: &Json) -> impl Iterator<Item = (&Json, &Json)> {
    v.as_array().into_iter().flatten().map(|e| (&e["key"], &e["value"]))
}

fn key_str(v: &Json) -> String {
    v.as_str().map(str::to_string).unwrap_or_else(|| tag_of(v))
}

/// One generated item instance of the save.
#[derive(Clone, Debug, Serialize)]
pub struct SaveItem {
    pub row: String,
    /// `GeneratedName` (empty for plain items).
    pub name: String,
    pub rarity: u8,
    pub tier: i64,
    /// `GeneratedEquipmentAttributes`: final line values (gamble and anvil gains are already in).
    pub attributes: Vec<Attr>,
    pub inherent: Vec<String>,
    pub pools: Vec<Vec<String>>,
    /// Rune rows per socket (`None`: empty socket).
    pub sockets: Vec<Option<String>>,
    pub temper: i64,
    pub hearts: i64,
    pub amount: i64,
    pub locked: bool,
    /// The Forging: the stat it strengthens (`EDRForgedStat`: SigilDamage, AttackDamage, CriticalDamage,
    /// BossDamage, MaxHealth, Armor; `None` when unforged) and the amount the worn item adds to it.
    pub forged_stat: String,
    pub forged_amount: f64,
    /// Tags of the lines that rolled lucky (higher than their rarity's value).
    pub lucky: Vec<String>,
    /// The Fossil's bars (`HeartXp`, build 27229859): (bar tag, total XP).
    pub heart_xp: Vec<(String, f64)>,
    /// Lines the Runeforge moved onto this legendary (`LineMoves`): the next move costs one more Ancestral rune.
    pub line_moves: i64,
}

impl SaveItem {
    fn parse(v: &Json) -> Option<SaveItem> {
        let row = v["ItemHandle"]["RowName"].as_str().filter(|r| !r.is_empty() && *r != "None")?.to_string();
        let rows = |p: &Json| p.as_array().into_iter().flatten().filter_map(|h| h["RowName"].as_str().map(str::to_string)).collect::<Vec<_>>();
        let pool = &v["AffixesPool"];
        Some(SaveItem {
            row,
            name: v["GeneratedName"].as_str().unwrap_or("").to_string(),
            rarity: rarity_value(v["Rarity"].as_str().unwrap_or("")),
            tier: v["ItemTier"].as_i64().unwrap_or(0),
            attributes: v["GeneratedEquipmentAttributes"].as_array().into_iter().flatten().map(|a| Attr { tag: tag_of(&a["GameplayTag"]), value: a["Value"].as_f64().unwrap_or(0.0) }).collect(),
            inherent: rows(&pool["Inherent"]),
            pools: ["Pool1", "Pool2", "Pool3"].iter().map(|p| rows(&pool[*p])).collect(),
            sockets: v["Sockets"].as_array().into_iter().flatten().map(|s| s["RuneId"].as_str().filter(|r| !r.is_empty() && *r != "None").map(str::to_string)).collect(),
            temper: v["TemperCount"].as_i64().unwrap_or(0),
            hearts: v["GambleUpgradeAmount"].as_i64().unwrap_or(0),
            amount: v["Amount"].as_i64().unwrap_or(1),
            locked: v["IsLocked"].as_bool().unwrap_or(false),
            forged_stat: enum_tail(&v["ForgedStat"]),
            forged_amount: v["ForgedAmount"].as_f64().unwrap_or(0.0),
            lucky: v["LuckyLines"].as_array().into_iter().flatten().map(tag_of).collect(),
            line_moves: v["LineMoves"].as_i64().unwrap_or(0),
            heart_xp: v["HeartXp"].as_array().into_iter().flatten().map(|b| (tag_of(&b["Bar"]), b["Xp"].as_f64().unwrap_or(0.0))).filter(|(t, x)| t != "None" && *x > 0.0).collect(),
        })
    }
}

/// An oath sworn for a weapon: the subclass tree, ranks per node and choices (attack, sigil, modifier).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct OathState {
    pub subclass: String,
    #[serde(default)]
    pub ranks: BTreeMap<String, i64>,
    #[serde(default)]
    pub choices: BTreeMap<String, String>,
}

/// Progress of one sigil (`SigilTrees`): kills with it, and the answers/order of its progression tree
/// (DT_SigilTrees of build 27112094; kept raw until that table's shape is known).
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct SigilTreeState {
    pub kills: i64,
    #[serde(default)]
    pub answers: Vec<Json>,
    #[serde(default)]
    pub order: Vec<Json>,
}

/// A row of a skill-like table owned by the character, with its level.
#[derive(Clone, Debug, Serialize)]
pub struct SkillEntry {
    /// Table asset name (`DT_ElvenTreeNodes`).
    pub table: String,
    pub row: String,
    pub level: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Character {
    pub path: PathBuf,
    pub name: String,
    pub level: i64,
    /// `E_DR_CharacterRace` name (`Orc`).
    pub race: String,
    pub season: String,
    /// Allocated characteristic points by tag (`EasyRPG.Attributes.Characteristics.Luck`).
    pub characteristics: BTreeMap<String, f64>,
    /// Health and energy when saved (full unless the character was hurt).
    pub health: f64,
    pub energy: f64,
    /// Equipment by slot (save order, see `data::SLOT_TAGS`).
    pub equipment: Vec<Option<SaveItem>>,
    pub hotbar: Vec<Option<SaveItem>>,
    pub inventory: Vec<Option<SaveItem>>,
    pub skills: Vec<SkillEntry>,
    pub skill_points: i64,
    /// Main tree points from the Scarab trainer (`AdditionalScarabTrainerSkillPoints`).
    pub scarab_skill_points: i64,
    pub oaths: BTreeMap<u8, OathState>,
    pub sigil_trees: BTreeMap<String, SigilTreeState>,
    pub rolled_cards: Vec<String>,
    pub card_learns: i64,
    /// Highest rupture completed (`CompletedRuptures`), 0 when none.
    pub best_rupture: i64,
    pub elven_flowers: BTreeMap<String, f64>,
    pub found_rune_words: Vec<String>,
    pub heart_xp: f64,
    /// Total XP of each stance (`PlayerData/<Stance>Skill`, only the stances played), by stance value.
    pub stance_xp: BTreeMap<u8, f64>,
    /// Active status effects when saved: (row, stacks).
    pub status_effects: Vec<(String, i64)>,
}

/// Save key of each stance's XP (`DRStanceComponent` `<Name>SkillXp`, saved as `<Name>Skill`).
const STANCE_XP_KEYS: [(u8, &str); 8] =
    [(0, "UnarmedSkill"), (1, "OneHandSkill"), (3, "SpearSkill"), (4, "TwoHandSkill"), (5, "MaulsSkill"), (6, "BowSkill"), (7, "MagerySkill"), (8, "ScytheSkill")];

pub fn read_character(path: &Path) -> Result<Character> {
    let p = load_json(path)?;
    let pd = &p["PlayerData"];
    let items = |v: &Json| v.as_array().into_iter().flatten().map(SaveItem::parse).collect::<Vec<_>>();
    let characteristics = pd["Attributes"].as_array().into_iter().flatten().map(|a| (tag_of(&a["GameplayTag"]), a["Value"].as_f64().unwrap_or(0.0))).collect();
    let skills = pd["CharacterSkills"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let dt = s["Handle"]["DataTable"].as_str()?;
            let table = dt.rsplit('.').next().unwrap_or(dt).to_string();
            Some(SkillEntry { table, row: s["Handle"]["RowName"].as_str()?.to_string(), level: s["Level"].as_i64().unwrap_or(0) })
        })
        .collect();
    let mut oaths = BTreeMap::new();
    for (k, v) in map_entries(&p["StanceOaths"]) {
        let Some(stance) = k.as_str().and_then(stance_value) else {
            continue;
        };
        oaths.insert(
            stance,
            OathState {
                subclass: v["Subclass"].as_str().unwrap_or("").to_string(),
                ranks: map_entries(&v["Ranks"]).map(|(k, v)| (key_str(k), v.as_i64().unwrap_or(0))).collect(),
                choices: map_entries(&v["Choices"]).map(|(k, v)| (key_str(k), key_str(v))).collect(),
            },
        );
    }
    let status_effects = pd["AbilitySystemSaveData"]["StatusEffects"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| Some((e["EffectHandle"]["RowName"].as_str()?.to_string(), e["Stack"].as_i64().unwrap_or(1))))
        .collect();
    Ok(Character {
        path: path.to_path_buf(),
        name: pd["playerName"].as_str().unwrap_or("").to_string(),
        level: pd["Level"].as_i64().unwrap_or(1),
        race: enum_tail(&pd["CustomizationData"]["Race"]),
        season: p["seasonId"].as_str().unwrap_or("").to_string(),
        characteristics,
        health: pd["Health"].as_f64().unwrap_or(0.0),
        energy: pd["Energy"].as_f64().unwrap_or(0.0),
        equipment: items(&pd["EquipmentItems"]),
        hotbar: items(&pd["HotbarItems"]),
        inventory: items(&pd["InventoryItems"]),
        skills,
        skill_points: pd["GainedSkillPoints"].as_i64().unwrap_or(0),
        scarab_skill_points: p["AdditionalScarabTrainerSkillPoints"].as_i64().unwrap_or(0),
        oaths,
        sigil_trees: map_entries(&p["SigilTrees"])
            .map(|(k, v)| {
                let list = |x: &Json| x.as_array().cloned().unwrap_or_default();
                (key_str(k), SigilTreeState { kills: v["Kills"].as_i64().unwrap_or(0), answers: list(&v["Answers"]), order: list(&v["Order"]) })
            })
            .collect(),
        rolled_cards: p["RolledCards"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string)).collect(),
        card_learns: p["RuptureCardLearns"].as_i64().unwrap_or(0),
        best_rupture: [&p["CompletedRuptures"], &pd["CompletedRuptures"]]
            .into_iter()
            .flat_map(|v| v.as_array().into_iter().flatten())
            .filter_map(Json::as_i64)
            .max()
            .unwrap_or(0),
        elven_flowers: map_entries(&p["ElvenFlowersPlanted"]).map(|(k, v)| (key_str(k), v.as_f64().unwrap_or(0.0))).collect(),
        found_rune_words: p["FoundRuneWords"].as_array().into_iter().flatten().filter_map(|c| c.as_str().map(str::to_string)).collect(),
        heart_xp: p["HeartFedXp"].as_f64().unwrap_or(0.0),
        stance_xp: STANCE_XP_KEYS.iter().filter_map(|(s, k)| Some((*s, pd[*k].as_f64().filter(|v| *v > 0.0)?))).collect(),
        status_effects,
    })
}

/// A container of items: the bag, a shared stash tab or a fort station.
#[derive(Clone, Debug)]
pub struct RawContainer {
    pub id: String,
    /// `inventory`, `stash` or `fort`.
    pub kind: String,
    /// 1-based stash tab or fort container number (0 for the bag).
    pub number: usize,
    pub items: Vec<Option<SaveItem>>,
    /// When the file was written (unix seconds).
    pub saved: u64,
}

fn modified(path: &Path) -> u64 {
    path.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

/// The shared stash of the character's season: `stash_<account>_<season>_n.sav` next to the save.
pub fn stash_path(save: &Path, season: &str) -> Option<PathBuf> {
    let dir = save.parent()?;
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("stash_") && n.ends_with(&format!("_{season}_n.sav"))))
}

/// The bag of the character, then the shared stash tabs, then the fort containers of its world save.
/// Missing companion files are skipped (a character can have no stash yet).
pub fn read_containers(path: &Path, ch: &Character) -> Result<Vec<RawContainer>> {
    let mut out = vec![RawContainer { id: "inventory".into(), kind: "inventory".into(), number: 0, items: ch.inventory.clone(), saved: modified(path) }];
    let items = |v: &Json| v["Items"].as_array().into_iter().flatten().map(SaveItem::parse).collect::<Vec<_>>();
    if let Some(stash) = stash_path(path, &ch.season) {
        let s = load_json(&stash)?;
        for (i, (k, v)) in map_entries(&s["Tabs"]).enumerate() {
            out.push(RawContainer { id: key_str(k), kind: "stash".into(), number: i + 1, items: items(v), saved: modified(&stash) });
        }
    }
    let world = path.with_file_name(format!("{}_WRL.sav", path.file_stem().and_then(|s| s.to_str()).unwrap_or("")));
    if world.exists() {
        let w = load_json(&world)?;
        let mut n = 0;
        for level in w["SavedLevels"].as_array().into_iter().flatten() {
            for (k, v) in map_entries(&level["ContainerComponents"]) {
                n += 1;
                out.push(RawContainer { id: key_str(k), kind: "fort".into(), number: n, items: items(v), saved: modified(&world) });
            }
        }
    }
    Ok(out)
}
