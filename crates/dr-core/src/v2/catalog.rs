//! Static game data for the v2 UI, in the loaded language (`Catalog2`, V2-DESIGN.md "JSON shapes").

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

use super::data::{GameData2, OathNodeRow, RARITIES, SLOT_TAGS, STANCES, SigilTreeRow, SkillRow};
use super::stats::STANCE_TAGS;
use crate::gamedata::languages;

#[derive(Serialize, Clone, Debug)]
pub struct AttrInfo2 {
    pub name: String,
    pub desc: String,
    /// `percent`, `integer`, `flat`, `multiplier` or `none` (flags and texts).
    pub format: String,
    pub digits: i64,
    pub icon: Option<String>,
    pub visible: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct PanelSection {
    pub key: String,
    pub title: String,
    pub tags: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SlotInfo2 {
    pub slot: u8,
    /// Item tag name (`Head`, `Ring1`...).
    pub key: String,
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct StanceInfo {
    pub stance: u8,
    /// `StanceMultiplier.<key>` weapon family (`Axes`).
    pub key: String,
    pub name: String,
    pub icon: Option<String>,
    pub oaths: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct WeaponInfo2 {
    pub row: String,
    pub name: String,
    pub icon: Option<String>,
    pub stance: u8,
}

#[derive(Serialize, Clone, Debug)]
pub struct Affix2 {
    pub row: String,
    pub tag: String,
    pub value: f64,
    pub per_level: f64,
    pub rollable: bool,
    pub min_item_level: i64,
}

#[derive(Serialize, Clone, Debug)]
pub struct Modifier2 {
    pub tag: String,
    pub name: String,
    pub desc: String,
    pub slots: Vec<u8>,
    pub weapon: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct RuneInfo {
    pub row: String,
    pub name: String,
    pub icon: Option<String>,
    pub band: String,
    pub element: String,
    pub ladder: i64,
}

#[derive(Serialize, Clone, Debug)]
pub struct OathwordInfo {
    pub id: String,
    pub slot: String,
    pub runes: Vec<String>,
    pub name: String,
    pub rule_text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct NodeEffect {
    pub target: String,
    pub tag: String,
    pub per_rank: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct OathNode {
    pub id: String,
    pub kind: String,
    pub slot: String,
    pub row_points: i64,
    pub column: i64,
    pub ranks: i64,
    pub free: bool,
    pub requires: Option<String>,
    pub name: String,
    pub text: String,
    pub cap: Option<String>,
    pub effects: Vec<NodeEffect>,
    pub attack_options: Vec<String>,
    pub sigil_options: Vec<String>,
    pub icon: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct OathTree {
    pub id: String,
    pub stance: u8,
    pub name: String,
    pub theme: String,
    pub fantasy: String,
    pub icon: Option<String>,
    pub background: Option<String>,
    pub basic_attack_multiplier: f64,
    pub nodes: Vec<OathNode>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SigilMod {
    pub tag: String,
    pub name: String,
    pub desc: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct SigilInfo {
    pub id: String,
    pub name: String,
    pub element: String,
    pub families: Vec<String>,
    pub icon: Option<String>,
    pub desc: String,
    pub damage_mult: f64,
    pub modifiers: Vec<SigilMod>,
}

#[derive(Serialize, Clone, Debug)]
pub struct AttackInfo2 {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub icon: Option<String>,
    pub stance: u8,
    pub primary: bool,
    pub energy: f64,
    pub damage_mult: f64,
    pub oath_cast_scale: f64,
    pub damage_bonus_tag: String,
    pub energy_reduction_tag: String,
}

/// A skill-like row: main tree option, elven node, card.
#[derive(Serialize, Clone, Debug)]
pub struct SkillNode2 {
    pub row: String,
    pub name: String,
    pub title: String,
    pub desc: String,
    pub icon: Option<String>,
    /// 0: no cap.
    pub max_level: i64,
    /// Skill points a level costs (`RequiredSkillPoints`).
    pub points: i64,
    /// Bonus per level.
    pub bonuses: Vec<(String, f64)>,
}

#[derive(Serialize, Clone, Debug)]
pub struct TreeNode2 {
    pub id: String,
    /// `Start`, `Small`, `Large`, `Choice`, `Endless`.
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub icon: Option<String>,
    /// The node's own row (None for choice nodes, whose rows are `options`).
    pub skill: Option<SkillNode2>,
    pub options: Vec<SkillNode2>,
    /// Outer tree node: branch, step, hub. Costs outer points.
    pub outer: Option<super::data::OuterPlace>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SkillTree2 {
    pub canvas: [f64; 2],
    pub start: String,
    pub nodes: Vec<TreeNode2>,
    pub links: Vec<(String, String)>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ElvenBranch {
    pub key: String,
    pub name: String,
    pub nodes: Vec<SkillNode2>,
}

#[derive(Serialize, Clone, Debug)]
pub struct CardInfo {
    pub id: String,
    /// `Common`, `Rare`, `Lord`, `Mark`.
    pub kind: String,
    pub name: String,
    pub desc: String,
    pub icon: Option<String>,
    pub max: i64,
    pub bonuses: Vec<(String, f64)>,
    pub complete: Vec<(String, f64)>,
}

#[derive(Serialize, Clone, Debug)]
pub struct StatusEffectInfo2 {
    pub row: String,
    pub name: String,
    pub desc: String,
    pub icon: Option<String>,
    pub max_stack: i64,
    pub positive: bool,
    pub attributes: Vec<(String, f64)>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Catalog2 {
    pub generation: u8,
    pub build: String,
    pub lang: String,
    pub languages: Vec<String>,
    pub attributes: BTreeMap<String, AttrInfo2>,
    pub panel: Vec<PanelSection>,
    pub slots: Vec<SlotInfo2>,
    pub rarities: Vec<(u8, String)>,
    pub stances: Vec<StanceInfo>,
    pub weapons: Vec<WeaponInfo2>,
    pub affixes: Vec<Affix2>,
    /// Tags a Runeforge Move can carry (runeforge.rs).
    pub movable_lines: Vec<String>,
    pub modifiers: Vec<Modifier2>,
    pub runes: Vec<RuneInfo>,
    pub oathwords: Vec<OathwordInfo>,
    pub oaths: Vec<OathTree>,
    pub sigils: Vec<SigilInfo>,
    pub attacks: Vec<AttackInfo2>,
    pub skill_tree: SkillTree2,
    pub elven_tree: Vec<ElvenBranch>,
    pub cards: Vec<CardInfo>,
    /// Sigil progression trees (DT_SigilTrees; empty before build 27112094).
    pub sigil_trees: Vec<SigilTreeRow>,
    pub status_effects: Vec<StatusEffectInfo2>,
}

/// Stats panel layout: sections of attribute tags (titles are English keys the UI translates).
const PANEL: [(&str, &str, &[&str]); 6] = [
    ("defence", "Defence", &["Base.MaxHealth", "Base.MaxHealth%", "Base.Vigor%", "Base.Armor", "Base.Armor%", "Base.DamageReduction%", "Base.HealthRegeneration", "Base.RecoveryLimit"]),
    ("offence", "Offence", &["Base.Damage", "Base.Damage%", "DamageSystem.Damage.Attack%", "Base.CriticalChance", "Base.CriticalDamage", "Base.AttackSpeed", "DamageSystem.Damage.Boss%"]),
    ("elements", "Elements", &["DamageSystem.Damage.Fire%", "DamageSystem.Damage.Lightning%", "DamageSystem.Damage.Arcane%"]),
    (
        "sigils",
        "Sigils",
        &["SigilDamage%", "SigilChargeSpeed%", "SigilCriticalChance%", "SigilCriticalDamage%", "Abilities.PrimarySigil.DamageMultiplier", "Abilities.SecondarySigil.DamageMultiplier"],
    ),
    ("endless", "Endless", &["Endless.Attack", "Endless.Sigil", "Endless.Boss", "Endless.MaxHealth%"]),
    ("energy", "Energy", &["Base.MaxEnergy", "Base.EnergyRegeneration", "Base.EnergyRegeneration%"]),
];

fn skill_node(s: &SkillRow) -> SkillNode2 {
    SkillNode2 { row: s.row.clone(), name: s.name.clone(), title: s.title.clone(), desc: s.desc.clone(), icon: s.icon.clone(), max_level: s.max_level, points: s.points, bonuses: s.bonuses.clone() }
}

fn oath_node(n: &OathNodeRow) -> OathNode {
    OathNode {
        id: n.id.clone(),
        kind: n.kind.clone(),
        slot: n.slot.clone(),
        row_points: n.row_points,
        column: n.column,
        ranks: n.ranks,
        free: n.free,
        requires: n.requires.clone(),
        name: n.name.clone(),
        text: n.text.clone(),
        cap: n.cap.clone(),
        effects: n.effects.iter().map(|e| NodeEffect { target: e.target.clone(), tag: e.tag.clone(), per_rank: e.per_rank }).collect(),
        attack_options: n.attack_options.clone(),
        sigil_options: n.sigil_options.clone(),
        icon: n.icon.clone(),
    }
}

/// Display name of an equipment slot: the game's `ST_EquipmentTypes` entry for it, else its tag name (the bag,
/// heart and belt slots have none).
fn slot_name(gd: &GameData2, key: &str) -> String {
    let entry = match key {
        "Head" => "Helmet",
        "Body" => "Body",
        "Pants" => "Pants",
        "Hands" => "Gloves",
        "Feet" => "Shoes",
        "Ring1" | "Ring2" => "Ring",
        "Neck" => "Amulet",
        "Bracers" => "Bracer",
        "Goblet" | "Horn" | "Trinket" => "Offhand",
        "Pet" => "Pet",
        _ => return key.to_string(),
    };
    gd.text("ST_EquipmentTypes", entry).unwrap_or_else(|| key.to_string())
}

/// Display name of a stance: its `ST_Stances` entry (`TwoHanded` reads "Axe"), else its weapon family key.
pub(super) fn stance_name(gd: &GameData2, stance: u8, key: &str) -> String {
    let entry = match STANCES.get(stance as usize).copied() {
        Some("Common") => "Unarmed",
        Some("Sword") => "OneHanded",
        Some("Tool") => "Crafting",
        Some("Polearm") => "Mauls",
        Some("Bow") => "Archery",
        Some("Magic") => "Magery",
        Some("Scythe") => "Scythes",
        Some(s) => s,
        None => return key.to_string(),
    };
    gd.text("ST_Stances", entry).unwrap_or_else(|| key.to_string())
}

impl Catalog2 {
    pub fn build(gd: &GameData2) -> Catalog2 {
        let icons: HashMap<&str, &str> = gd.affixes.iter().filter_map(|a| Some((a.tag.as_str(), a.icon.as_deref()?))).collect();
        let attributes = gd
            .attributes
            .iter()
            .map(|a| {
                let format = match a.value_type.as_str() {
                    _ if a.tag.ends_with("Multiplier") => "multiplier",
                    "Percent" => "percent",
                    "Integer" => "integer",
                    "Float" => "flat",
                    _ => "none",
                };
                let info =
                    AttrInfo2 { name: a.name.clone(), desc: a.desc.clone(), format: format.into(), digits: a.digits, icon: icons.get(a.tag.as_str()).map(|s| s.to_string()), visible: a.visible };
                (a.tag.clone(), info)
            })
            .collect();
        let attr_text = |tag: &str| gd.attribute(tag).map(|a| (a.name.clone(), a.desc.clone())).unwrap_or_default();
        let item_name = |row: &str| gd.items.get(row).map(|i| (i.name.clone(), i.icon.clone())).unwrap_or_default();
        let mut weapons: Vec<WeaponInfo2> = gd.items.values().filter_map(|i| Some(WeaponInfo2 { row: i.row.clone(), name: i.name.clone(), icon: i.icon.clone(), stance: i.stance? })).collect();
        weapons.sort_by(|a, b| (a.stance, &a.name).cmp(&(b.stance, &b.name)));
        let skills = |table: &str| gd.skills.get(table).into_iter().flat_map(|t| t.values());
        let main: BTreeMap<&str, &SkillRow> = skills("DT_GENERATED_SkillTree_Main").map(|s| (s.row.as_str(), s)).collect();
        let nodes = gd
            .tree
            .nodes
            .iter()
            .map(|n| {
                // Choice options: the rows the layout lists, else the rows `<id>_<n>` (other nodes' ids share
                // that shape: `UI_SkillTreeNode_Large` and `UI_SkillTreeNode_Large_1`).
                let options = if n.kind != "Choice" {
                    Vec::new()
                } else if n.options.is_empty() {
                    main.iter()
                        .filter(|(r, _)| r.strip_prefix(n.id.as_str()).and_then(|x| x.strip_prefix('_')).is_some_and(|x| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit())))
                        .map(|(_, s)| skill_node(s))
                        .collect()
                } else {
                    n.options.iter().filter_map(|r| main.get(r.as_str())).map(|s| skill_node(s)).collect()
                };
                let skill = n.row.as_deref().and_then(|r| main.get(r)).map(|s| skill_node(s));
                TreeNode2 { id: n.id.clone(), kind: n.kind.clone(), x: n.x, y: n.y, size: n.size, icon: n.icon.clone(), skill, options, outer: n.outer.clone() }
            })
            .collect();
        let mut branches: BTreeMap<String, Vec<SkillNode2>> = BTreeMap::new();
        for s in skills("DT_ElvenTreeNodes") {
            let key = s.row.split('_').next().unwrap_or(&s.row).to_string();
            branches.entry(key).or_default().push(skill_node(s));
        }
        let mut catalog = Catalog2 {
            generation: 2,
            build: gd.build.clone(),
            lang: gd.lang.clone(),
            languages: languages(&gd.root),
            attributes,
            panel: PANEL.iter().map(|(k, t, tags)| PanelSection { key: k.to_string(), title: t.to_string(), tags: tags.iter().map(|x| format!("EasyRPG.Attributes.{x}")).collect() }).collect(),
            slots: SLOT_TAGS.iter().enumerate().map(|(i, k)| SlotInfo2 { slot: i as u8, key: k.to_string(), name: slot_name(gd, k), icon: None }).collect(),
            rarities: RARITIES.iter().enumerate().map(|(i, r)| (i as u8, r.to_string())).collect(),
            stances: STANCE_TAGS
                .iter()
                .map(|s| StanceInfo {
                    stance: s.stance,
                    key: s.key.into(),
                    name: stance_name(gd, s.stance, s.key),
                    icon: None,
                    oaths: gd.oaths.iter().filter(|o| o.stance == s.stance).map(|o| o.id.clone()).collect(),
                })
                .collect(),
            weapons,
            affixes: gd
                .affixes
                .iter()
                .map(|a| Affix2 { row: a.row.clone(), tag: a.tag.clone(), value: a.value, per_level: a.per_level, rollable: a.rollable, min_item_level: a.min_item_level })
                .collect(),
            movable_lines: super::runeforge::movable_tags(gd),
            modifiers: gd
                .modifiers
                .iter()
                // The monograms the Monogram Throne can inscribe: in use, for armour and jewellery.
                .filter(|m| m.in_use && m.is_monogram())
                .map(|m| {
                    let (name, desc) = attr_text(&m.tag);
                    Modifier2 { tag: m.tag.clone(), name, desc, slots: m.slots.clone(), weapon: m.weapon }
                })
                .collect(),
            runes: gd
                .runes
                .iter()
                .map(|r| {
                    let (name, icon) = item_name(&r.row);
                    RuneInfo { row: r.row.clone(), name, icon, band: r.band.clone(), element: r.element.clone(), ladder: r.ladder }
                })
                .collect(),
            oathwords: gd.oathwords.iter().map(|o| OathwordInfo { id: o.id.clone(), slot: o.slot.clone(), runes: o.runes.clone(), name: o.name.clone(), rule_text: o.rule_text.clone() }).collect(),
            oaths: gd
                .oaths
                .iter()
                .map(|o| OathTree {
                    id: o.id.clone(),
                    stance: o.stance,
                    name: o.name.clone(),
                    theme: o.theme.clone(),
                    fantasy: o.fantasy.clone(),
                    icon: o.icon.clone(),
                    background: o.background.clone(),
                    basic_attack_multiplier: o.basic_attack_multiplier,
                    nodes: o.nodes.iter().map(oath_node).collect(),
                })
                .collect(),
            sigils: gd
                .sigils
                .iter()
                .map(|s| SigilInfo {
                    id: s.id.clone(),
                    name: s.name.clone(),
                    element: s.element.clone(),
                    families: s.families.clone(),
                    icon: s.icon.clone(),
                    desc: s.desc.clone(),
                    damage_mult: s.damage_mult,
                    modifiers: s
                        .modifiers
                        .iter()
                        .map(|t| {
                            let (name, desc) = attr_text(t);
                            SigilMod { tag: t.clone(), name, desc }
                        })
                        .collect(),
                })
                .collect(),
            attacks: gd
                .attacks
                .iter()
                .map(|a| AttackInfo2 {
                    id: a.id.clone(),
                    name: a.name.clone(),
                    desc: a.desc.clone(),
                    icon: a.icon.clone(),
                    stance: a.stance,
                    primary: a.primary,
                    energy: a.energy,
                    damage_mult: a.damage_mult,
                    oath_cast_scale: a.oath_cast_scale,
                    damage_bonus_tag: a.damage_bonus_tag.clone(),
                    energy_reduction_tag: a.energy_reduction_tag.clone(),
                })
                .collect(),
            skill_tree: SkillTree2 { canvas: [gd.tree.canvas.0, gd.tree.canvas.1], start: gd.tree.start.clone(), nodes, links: gd.tree.links.clone() },
            elven_tree: branches.into_iter().map(|(key, nodes)| ElvenBranch { name: key.clone(), key, nodes }).collect(),
            sigil_trees: gd.sigil_trees.clone(),
            cards: skills("DT_RuptureCards")
                .map(|c| CardInfo {
                    id: c.row.clone(),
                    kind: c.kind.clone(),
                    name: c.title.clone(),
                    desc: c.desc.clone(),
                    icon: c.icon.clone(),
                    max: c.max_level,
                    bonuses: c.bonuses.clone(),
                    complete: c.complete.clone(),
                })
                .collect(),
            status_effects: gd
                .status_effects
                .iter()
                .map(|s| StatusEffectInfo2 {
                    row: s.row.clone(),
                    name: s.name.clone(),
                    desc: s.desc.clone(),
                    icon: s.icon.clone(),
                    max_stack: s.max_stack,
                    positive: s.positive,
                    attributes: s.attributes.clone(),
                })
                .collect(),
        };
        catalog.name_every_tag(gd);
        catalog
    }

    /// Every attribute tag the catalog shows gets an entry with a name: tags without a DT_Attributes row (sigil
    /// tree answers, attack bonuses) get one, and entries with an empty name (sigil and item modifiers) are named
    /// from ST_Attributes, the sigil or attack they belong to, or their own tag.
    fn name_every_tag(&mut self, gd: &GameData2) {
        let mut tags: Vec<String> = Vec::new();
        tags.extend(self.panel.iter().flat_map(|p| p.tags.iter().cloned()));
        tags.extend(self.affixes.iter().map(|a| a.tag.clone()));
        tags.extend(self.modifiers.iter().map(|m| m.tag.clone()));
        tags.extend(self.sigils.iter().flat_map(|s| s.modifiers.iter().map(|m| m.tag.clone())));
        tags.extend(self.attacks.iter().flat_map(|a| [a.damage_bonus_tag.clone(), a.energy_reduction_tag.clone()]));
        tags.extend(self.oaths.iter().flat_map(|o| o.nodes.iter().flat_map(|n| n.effects.iter().map(|e| e.tag.clone()))));
        let skill_tags = |n: &SkillNode2| n.bonuses.iter().map(|(t, _)| t.clone()).collect::<Vec<_>>();
        tags.extend(self.skill_tree.nodes.iter().flat_map(|n| n.skill.iter().chain(&n.options).flat_map(skill_tags)));
        tags.extend(self.elven_tree.iter().flat_map(|b| b.nodes.iter().flat_map(skill_tags)));
        tags.extend(self.cards.iter().flat_map(|c| c.bonuses.iter().chain(&c.complete).map(|(t, _)| t.clone())));
        tags.extend(self.status_effects.iter().flat_map(|s| s.attributes.iter().map(|(t, _)| t.clone())));
        tags.extend(self.sigil_trees.iter().flat_map(|t| t.questions.iter().flat_map(|q| q.answers.iter().chain(&q.leaf).map(|a| a.tag.clone()))));
        for tag in tags.into_iter().filter(|t| !t.is_empty() && t != "None") {
            self.attributes.entry(tag.clone()).or_insert_with(|| AttrInfo2 {
                name: String::new(),
                desc: String::new(),
                format: if tag.ends_with('%') {
                    "percent"
                } else if tag.ends_with("Multiplier") {
                    "multiplier"
                } else {
                    "flat"
                }
                .into(),
                digits: 2,
                icon: None,
                visible: false,
            });
        }
        for (tag, a) in self.attributes.iter_mut().filter(|(_, a)| a.name.is_empty()) {
            a.name = tag_name(gd, tag);
        }
        let attrs = &self.attributes;
        let name_of = |tag: &str| attrs.get(tag).map(|a| a.name.clone()).unwrap_or_default();
        for m in self.sigils.iter_mut().flat_map(|s| s.modifiers.iter_mut()).filter(|m| m.name.is_empty()) {
            m.name = name_of(&m.tag);
        }
        for m in self.modifiers.iter_mut().filter(|m| m.name.is_empty()) {
            m.name = name_of(&m.tag);
        }
        // The sigil tree texts ship empty in build 27112094: answers read as their id (`TwinFire` -> "Twin Fire").
        for a in self.sigil_trees.iter_mut().flat_map(|t| t.questions.iter_mut().flat_map(|q| q.answers.iter_mut().chain(q.leaf.as_mut()))).filter(|a| a.name.is_empty()) {
            a.name = words(&a.id);
        }
    }
}

/// Name of a tag the game does not name: its ST_Attributes entry, else `<sigil>: <part>` for a sigil's
/// modifier or tree answer, `<attack> damage` / `<attack> energy cost` for an attack bonus, else its last part.
pub(super) fn tag_name(gd: &GameData2, tag: &str) -> String {
    if let Some(t) = gd.text("ST_Attributes", &format!("{tag}_Name")).filter(|t| !t.is_empty()) {
        return t;
    }
    if let Some(a) = gd.attacks.iter().find(|a| a.damage_bonus_tag == tag) {
        return format!("{} damage", a.name);
    }
    if let Some(a) = gd.attacks.iter().find(|a| a.energy_reduction_tag == tag) {
        return format!("{} energy cost", a.name);
    }
    let parts: Vec<&str> = tag.split('.').collect();
    let last = words(parts.last().copied().unwrap_or(tag));
    if let Some(i) = parts.iter().position(|p| *p == "Abilities")
        && let Some(sigil) = parts.get(i + 1).and_then(|id| gd.sigil(id))
    {
        return format!("{}: {last}", sigil.name);
    }
    // `Damage.Fire%` reads "Fire %"; a bare generic word keeps its parent (`Paragon.Value`).
    match parts.len() {
        n if n >= 2 && matches!(parts[n - 1], "Value" | "Damage" | "Multiplier" | "Bonus") => format!("{} {last}", words(parts[n - 2])),
        _ => last,
    }
}

/// `FireDamage%` -> "Fire Damage %".
fn words(s: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        let boundary =
            i > 0 && ((c.is_uppercase() && (chars[i - 1].is_lowercase() || chars.get(i + 1).is_some_and(|n| n.is_lowercase()) && chars[i - 1].is_uppercase())) || (*c == '%' && chars[i - 1] != ' '));
        if boundary {
            out.push(' ');
        }
        out.push(*c);
    }
    out
}
