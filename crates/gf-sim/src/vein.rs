//! Dynamic depleting Aether/Crystal veins and time-bounded Prospector `VeinDeed`s.

use gf_data::{VeinKind, VeinSpawnDef};
use gf_types::{AccountHandle, EntityId, ItemUuid, Pos3, Tick};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VeinStatus {
    Boom,
    Depleting,
    Exhausted,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VeinDeed {
    pub deed_uuid: ItemUuid,
    pub vein_id: String,
    pub discoverer: AccountHandle,
    pub expires_at_tick: Tick,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResourceVein {
    pub id: String,
    pub kind: VeinKind,
    pub pos: Pos3,
    pub initial_yield: u32,
    pub remaining_yield: u32,
    pub harvest_yield_per_action: u32,
    pub instability_per_harvest: u16,
    pub instability: u16,
    pub output_item_id: String,
    pub status: VeinStatus,
    /// Optional prospector charter minted by the first explorer who surveyed the vein.
    pub deed_uuid: Option<ItemUuid>,
    pub surveyed_by: Option<EntityId>,
}

impl ResourceVein {
    pub fn from_def(def: &VeinSpawnDef) -> Self {
        Self {
            id: def.id.clone(),
            kind: def.kind,
            pos: def.pos,
            initial_yield: def.initial_yield,
            remaining_yield: def.initial_yield,
            harvest_yield_per_action: def.harvest_yield_per_action,
            instability_per_harvest: def.instability_per_harvest,
            instability: 0,
            output_item_id: def.output_item_id.clone(),
            status: VeinStatus::Boom,
            deed_uuid: None,
            surveyed_by: None,
        }
    }

    pub fn harvest(&mut self) -> (u32, VeinStatus) {
        if self.remaining_yield == 0 {
            self.status = VeinStatus::Exhausted;
            return (0, self.status);
        }
        let extracted = self.remaining_yield.min(self.harvest_yield_per_action);
        self.remaining_yield = self.remaining_yield.saturating_sub(extracted);
        self.instability = self
            .instability
            .saturating_add(self.instability_per_harvest);

        self.status = if self.remaining_yield == 0 {
            VeinStatus::Exhausted
        } else if self.remaining_yield * 100 <= self.initial_yield * 35 {
            VeinStatus::Depleting
        } else {
            VeinStatus::Boom
        };
        (extracted, self.status)
    }
}
