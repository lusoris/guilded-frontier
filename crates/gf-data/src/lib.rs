//! Typed declarative game data definitions, RON loaders, and CI invariant checks.
//! Synced with Plan 08 (Base Lore Bible) and Plan 09 (Living Society).

use gf_types::{ClassId, FactionId, LeyTier, LineageId, Pos3, RegionId, SettlementId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DataError {
    #[error("failed to read data file {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse RON file {path}: {source}")]
    Ron {
        path: String,
        #[source]
        source: Box<ron::error::SpannedError>,
    },
    #[error("schema invariant violation: {0}")]
    Invariant(String),
}

/// Layer 0 immutable world law (Sanderson's First & Second Laws enforced by CI).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldLawDef {
    pub id: String,
    pub title: String,
    pub capability_spec: String,
    pub limitations: Vec<String>,
    pub costs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FactionDef {
    pub id: FactionId,
    pub name: String,
    pub summary: String,
    pub bound_laws: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineageDef {
    pub id: LineageId,
    pub name: String,
    pub origin: String,
    pub visual_traits: Vec<String>,
}

/// Canonical NPC definition with explicit T-GRAG knowledge boundaries.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NpcDef {
    pub id: String,
    pub name: String,
    pub title: String,
    pub faction: Option<FactionId>,
    pub settlement_id: SettlementId,
    pub knows: Vec<String>,
    /// Facts outside this character’s knowledge.
    pub does_not_know: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbilityDef {
    pub id: String,
    pub name: String,
    pub cooldown_ticks: u32,
    pub range_mm: u64,
    pub base_damage: u32,
    pub base_heal: u32,
    pub resource_cost: u32,
    pub telegraph_ticks: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapstoneDef {
    pub id: String,
    pub name: String,
    pub milestone_tier: u8,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassDef {
    pub id: ClassId,
    pub name: String,
    pub primary_faction: FactionId,
    pub base_hp: u32,
    pub base_resource: u32,
    pub move_speed_mm_per_tick: i64,
    pub abilities: Vec<AbilityDef>,
    pub capstones: Vec<CapstoneDef>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemKind {
    Weapon,
    Armor,
    Tool,
    RawMaterial,
    Catalyst,
    Consumable,
    Deed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemDef {
    pub id: String,
    pub name: String,
    pub kind: ItemKind,
    pub tier: u8,
    pub stat_power: u32,
    pub stat_vitality: u32,
    pub stat_utility: u32,
    pub max_durability: u32,
    /// True if item carries runic resonance and cannot be bulk-teleported across zones.
    pub teleport_restricted: bool,
    /// True if item may be consigned to a player-hosted Live Auction Stage.
    pub auctionable: bool,
}

impl ItemDef {
    pub const fn stat_budget_used(&self) -> u32 {
        self.stat_power
            .saturating_add(self.stat_vitality)
            .saturating_add(self.stat_utility)
    }

    pub const fn max_budget_for_tier(tier: u8) -> u32 {
        match tier {
            0 => 0,
            1 => 25,
            2 => 45,
            3 => 70,
            _ => 100,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecipeDef {
    pub id: String,
    pub profession: String,
    pub inputs: Vec<(String, u32)>,
    pub output_item_id: String,
    pub output_qty: u32,
    pub coin_sink: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SecurityTier {
    SafeCore,
    ContestedFrontier,
    RvRSovereignty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VeinKind {
    AetherCrystal,
    LeyTimber,
    RunicOre,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettlementDef {
    pub id: SettlementId,
    pub name: String,
    pub pos: Pos3,
    pub radius_mm: u64,
    pub security_tier: SecurityTier,
    pub has_third_place_hearth: bool,
    pub has_live_auction_stage: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VeinSpawnDef {
    pub id: String,
    pub kind: VeinKind,
    pub pos: Pos3,
    pub initial_yield: u32,
    pub harvest_yield_per_action: u32,
    pub instability_per_harvest: u16,
    pub output_item_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaravanRouteDef {
    pub id: String,
    pub origin_settlement: SettlementId,
    pub destination_settlement: SettlementId,
    pub waypoints: Vec<Pos3>,
    pub escort_recommended_players: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionDef {
    pub id: RegionId,
    pub name: String,
    pub security_tier: SecurityTier,
    pub settlements: Vec<SettlementDef>,
    pub veins: Vec<VeinSpawnDef>,
    pub caravan_routes: Vec<CaravanRouteDef>,
}

/// Deterministic scaling rules for *The Sunken Kiln* (`LeyTier(0)` = Solo, `1..=10` = Group M+).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KilnTierDef {
    pub tier: LeyTier,
    pub label: String,
    pub max_players: u8,
    pub enemy_hp_pct: u16,
    pub enemy_dmg_pct: u16,
    pub chamber_rotation_ticks: u32,
    pub catalyst_item_id: String,
    pub catalyst_drop_qty: u32,
    pub timed_mode_optional: bool,
}

/// Fully loaded and validated declarative game dataset.
#[derive(Debug, Clone)]
pub struct GameData {
    pub laws: BTreeMap<String, WorldLawDef>,
    pub factions: BTreeMap<FactionId, FactionDef>,
    pub lineages: BTreeMap<LineageId, LineageDef>,
    pub npcs: BTreeMap<String, NpcDef>,
    pub classes: BTreeMap<ClassId, ClassDef>,
    pub items: BTreeMap<String, ItemDef>,
    pub recipes: BTreeMap<String, RecipeDef>,
    pub regions: BTreeMap<RegionId, RegionDef>,
    pub kiln_tiers: BTreeMap<LeyTier, KilnTierDef>,
}

fn read_ron<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, DataError> {
    let raw = fs::read_to_string(path).map_err(|source| DataError::Io {
        path: path.display().to_string(),
        source,
    })?;
    ron::from_str(&raw).map_err(|source| DataError::Ron {
        path: path.display().to_string(),
        source: Box::new(source),
    })
}

#[derive(Deserialize)]
struct ItemsBundle {
    items: Vec<ItemDef>,
    recipes: Vec<RecipeDef>,
}

impl GameData {
    pub fn load_and_validate(data_dir: &Path) -> Result<Self, DataError> {
        let laws_vec: Vec<WorldLawDef> = read_ron(&data_dir.join("lore/laws/core_laws.ron"))?;
        let factions_vec: Vec<FactionDef> = read_ron(&data_dir.join("lore/canon/factions.ron"))?;
        let lineages_vec: Vec<LineageDef> = read_ron(&data_dir.join("lore/canon/lineages.ron"))?;
        let npcs_vec: Vec<NpcDef> = read_ron(&data_dir.join("lore/canon/npcs.ron"))?;
        let classes_vec: Vec<ClassDef> = read_ron(&data_dir.join("classes/classes.ron"))?;

        let items_bundle: ItemsBundle = read_ron(&data_dir.join("items/items.ron"))?;
        let regions_vec: Vec<RegionDef> = read_ron(&data_dir.join("world/frontier_valley.ron"))?;
        let kiln_tiers_vec: Vec<KilnTierDef> = read_ron(&data_dir.join("world/kiln_tiers.ron"))?;

        let mut laws = BTreeMap::new();
        for law in laws_vec {
            if laws.insert(law.id.clone(), law).is_some() {
                return Err(DataError::Invariant("duplicate world law id".to_string()));
            }
        }

        let mut factions = BTreeMap::new();
        for faction in factions_vec {
            if factions.insert(faction.id, faction).is_some() {
                return Err(DataError::Invariant("duplicate faction id".to_string()));
            }
        }

        let mut lineages = BTreeMap::new();
        for lineage in lineages_vec {
            if lineages.insert(lineage.id, lineage).is_some() {
                return Err(DataError::Invariant("duplicate lineage id".to_string()));
            }
        }

        let mut npcs = BTreeMap::new();
        for npc in npcs_vec {
            if npcs.insert(npc.id.clone(), npc).is_some() {
                return Err(DataError::Invariant("duplicate npc id".to_string()));
            }
        }

        let mut classes = BTreeMap::new();
        for class in classes_vec {
            if classes.insert(class.id, class).is_some() {
                return Err(DataError::Invariant("duplicate class id".to_string()));
            }
        }

        let mut items = BTreeMap::new();
        for item in items_bundle.items {
            if items.insert(item.id.clone(), item).is_some() {
                return Err(DataError::Invariant("duplicate item id".to_string()));
            }
        }

        let mut recipes = BTreeMap::new();
        for recipe in items_bundle.recipes {
            if recipes.insert(recipe.id.clone(), recipe).is_some() {
                return Err(DataError::Invariant("duplicate recipe id".to_string()));
            }
        }

        let mut regions = BTreeMap::new();
        for region in regions_vec {
            if regions.insert(region.id, region).is_some() {
                return Err(DataError::Invariant("duplicate region id".to_string()));
            }
        }

        let mut kiln_tiers = BTreeMap::new();
        for tier in kiln_tiers_vec {
            if kiln_tiers.insert(tier.tier, tier).is_some() {
                return Err(DataError::Invariant("duplicate kiln tier".to_string()));
            }
        }

        let data = Self {
            laws,
            factions,
            lineages,
            npcs,
            classes,
            items,
            recipes,
            regions,
            kiln_tiers,
        };
        data.validate()?;
        Ok(data)
    }

    pub fn validate(&self) -> Result<(), DataError> {
        // 1. Sanderson's Second Law: every Layer 0 law MUST declare limitations and costs.
        for law in self.laws.values() {
            if law.limitations.is_empty() || law.costs.is_empty() {
                return Err(DataError::Invariant(format!(
                    "world law '{}' must define at least one limitation and one cost",
                    law.id
                )));
            }
        }

        // 2. All three Frontier Triad factions must exist and bind valid Layer 0 laws.
        for required in [
            FactionId::VerdantWardens,
            FactionId::LeyConclave,
            FactionId::RunicForgemasters,
        ] {
            let Some(faction) = self.factions.get(&required) else {
                return Err(DataError::Invariant(format!(
                    "missing required Frontier Triad faction {required:?}"
                )));
            };
            for law_id in &faction.bound_laws {
                if !self.laws.contains_key(law_id) {
                    return Err(DataError::Invariant(format!(
                        "faction '{}' references unknown world law '{}'",
                        faction.name, law_id
                    )));
                }
            }
        }

        // 3. Collect all settlements to verify NPC and caravan references.
        let mut settlement_ids = BTreeSet::new();
        for region in self.regions.values() {
            for settlement in &region.settlements {
                if !settlement_ids.insert(settlement.id) {
                    return Err(DataError::Invariant(format!(
                        "duplicate settlement id {:?}",
                        settlement.id
                    )));
                }
            }
            for route in &region.caravan_routes {
                if !settlement_ids.contains(&route.origin_settlement)
                    || !settlement_ids.contains(&route.destination_settlement)
                {
                    return Err(DataError::Invariant(format!(
                        "caravan route '{}' references unknown settlement",
                        route.id
                    )));
                }
            }
            for vein in &region.veins {
                if vein.initial_yield == 0 || !self.items.contains_key(&vein.output_item_id) {
                    return Err(DataError::Invariant(format!(
                        "vein '{}' in region '{}' has invalid yield or output item '{}'",
                        vein.id, region.name, vein.output_item_id
                    )));
                }
            }
        }

        // 4. Every canonical NPC must declare explicit knowledge boundaries & a valid settlement.
        for npc in self.npcs.values() {
            if npc.knows.is_empty() || npc.does_not_know.is_empty() {
                return Err(DataError::Invariant(format!(
                    "npc '{}' must declare both knows and does_not_know boundaries",
                    npc.id
                )));
            }
            if !settlement_ids.contains(&npc.settlement_id) {
                return Err(DataError::Invariant(format!(
                    "npc '{}' references unknown settlement {:?}",
                    npc.id, npc.settlement_id
                )));
            }
        }

        // 5. Classes must have abilities, swappable capstones, and non-zero HP.
        let mut ability_ids = BTreeSet::new();
        for class in self.classes.values() {
            if class.base_hp == 0 || class.abilities.is_empty() {
                return Err(DataError::Invariant(format!(
                    "class '{}' must have base_hp > 0 and at least 1 ability",
                    class.name
                )));
            }
            if class.capstones.len() < 2 {
                return Err(DataError::Invariant(format!(
                    "class '{}' must define at least 2 swappable capstones",
                    class.name
                )));
            }
            for ability in &class.abilities {
                if !ability_ids.insert(ability.id.clone()) {
                    return Err(DataError::Invariant(format!(
                        "duplicate ability id '{}'",
                        ability.id
                    )));
                }
            }
        }

        // 6. Item stat-budget enforcement.
        for item in self.items.values() {
            let max_budget = ItemDef::max_budget_for_tier(item.tier);
            if item.stat_budget_used() > max_budget {
                return Err(DataError::Invariant(format!(
                    "item '{}' exceeds tier {} stat budget ({} > {})",
                    item.id,
                    item.tier,
                    item.stat_budget_used(),
                    max_budget
                )));
            }
        }

        // 7. Recipe referential integrity.
        for recipe in self.recipes.values() {
            if !self.items.contains_key(&recipe.output_item_id) {
                return Err(DataError::Invariant(format!(
                    "recipe '{}' references unknown output item '{}'",
                    recipe.id, recipe.output_item_id
                )));
            }
            for (input_id, qty) in &recipe.inputs {
                if *qty == 0 || !self.items.contains_key(input_id) {
                    return Err(DataError::Invariant(format!(
                        "recipe '{}' has invalid input '{}'",
                        recipe.id, input_id
                    )));
                }
            }
        }

        // 8. Shifting Kiln Ley-Tiers must include Solo Expedition (0) and valid catalyst items.
        if !self.kiln_tiers.contains_key(&LeyTier(0)) {
            return Err(DataError::Invariant(
                "kiln_tiers must define LeyTier(0) Solo Expedition track".to_string(),
            ));
        }
        for tier in self.kiln_tiers.values() {
            if !self.items.contains_key(&tier.catalyst_item_id) {
                return Err(DataError::Invariant(format!(
                    "kiln tier '{}' references unknown catalyst '{}'",
                    tier.label, tier.catalyst_item_id
                )));
            }
        }

        Ok(())
    }

    pub fn find_ability(&self, class_id: ClassId, ability_id: &str) -> Option<&AbilityDef> {
        self.classes
            .get(&class_id)?
            .abilities
            .iter()
            .find(|a| a.id == ability_id)
    }

    pub fn find_settlement(&self, region_id: RegionId, pos: Pos3) -> Option<&SettlementDef> {
        self.regions
            .get(&region_id)?
            .settlements
            .iter()
            .find(|s| s.pos.within_range_2d(pos, s.radius_mm))
    }
}

#[test]
fn invalid_ron_keeps_the_path_and_parser_error() -> Result<(), &'static str> {
    use std::error::Error;

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let Err(error @ DataError::Ron { .. }) = read_ron::<u32>(&path) else {
        return Err("a TOML manifest cannot be a RON integer");
    };
    assert!(error.to_string().contains(&path.display().to_string()));
    let cause = error.source().ok_or("missing parser diagnostic")?;
    assert!(cause.is::<Box<ron::error::SpannedError>>());
    Ok(())
}
