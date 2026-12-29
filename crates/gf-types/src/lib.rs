//! Primitive domain identifiers, fixed-point spatial math, and canonical enums
//! shared across simulation, data schemas, wire protocol, and thin clients.

use core::fmt;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Authoritative server simulation tick (20 Hz open-world, 60 Hz instances).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct Tick(pub u64);

impl Tick {
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }

    #[must_use]
    pub const fn advancing(self, delta: u64) -> Self {
        Self(self.0.saturating_add(delta))
    }
}

/// Runtime entity identifier unique within a zone/simulation instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EntityId(pub u64);

/// Globally unique, immutable identifier for every materialized item or deed instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ItemUuid(pub Uuid);

impl ItemUuid {
    /// Construct a deterministic item UUID from simulation-supplied entropy.
    pub const fn from_u128(value: u128) -> Self {
        Self(Uuid::from_u128(value))
    }
}

impl fmt::Display for ItemUuid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Region/Zone identifier for regional megaserver routing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RegionId(pub u32);

/// Settlement identifier binding local markets and live auction stages (no remote teleport).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct SettlementId(pub u32);

/// Live auction lot identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AuctionId(pub u64);

/// Scaling tier for Shifting Kilns (`0` = Solo Expedition, `1..=10` = Group M+ Ley-Tier).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct LeyTier(pub u8);

/// Global account handle (`Name#1234`) decoupled from SteamID/PSN/Xbox Live.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct AccountHandle {
    pub name: String,
    pub discriminator: u16,
}

impl AccountHandle {
    /// Creates a validated `AccountHandle` (`3..=20` ASCII alphanumeric/`_` chars).
    pub fn new(name: impl Into<String>, discriminator: u16) -> Result<Self, &'static str> {
        let name = name.into();
        if !(3..=20).contains(&name.len()) {
            return Err("account name must be 3..=20 characters");
        }
        if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
            return Err("account name must contain only ASCII alphanumeric or '_'");
        }
        if discriminator > 9999 {
            return Err("discriminator must be 0..=9999");
        }
        Ok(Self {
            name,
            discriminator,
        })
    }
}

impl fmt::Display for AccountHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{:04}", self.name, self.discriminator)
    }
}

/// The Frontier Triad: three canonical factions grounded in cross-gender appeal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum FactionId {
    VerdantWardens,
    LeyConclave,
    RunicForgemasters,
}

/// Four High-Fantasy playable lineages sharing a unified modular humanoid rig.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LineageId {
    Valen,
    Sylkin,
    Stoneborn,
    Glimmerborn,
}

/// Vertical Slice asymmetric starter classes (one per triad pillar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum ClassId {
    Warden,
    Arcanist,
    Forgemaster,
}

/// Deterministic 3D position stored in integer millimeters (`1_000 == 1.0 meter`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct Pos3 {
    pub x_mm: i64,
    pub y_mm: i64,
    pub z_mm: i64,
}

impl Pos3 {
    pub const ZERO: Self = Self {
        x_mm: 0,
        y_mm: 0,
        z_mm: 0,
    };

    pub const fn from_meters(x: i64, y: i64, z: i64) -> Self {
        Self {
            x_mm: x * 1_000,
            y_mm: y * 1_000,
            z_mm: z * 1_000,
        }
    }

    #[allow(clippy::cast_lossless)]
    pub const fn dist_sq_2d(self, other: Self) -> u128 {
        let dx = self.x_mm.abs_diff(other.x_mm) as u128;
        let dz = self.z_mm.abs_diff(other.z_mm) as u128;
        dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz))
    }

    #[allow(clippy::cast_lossless)]
    pub const fn within_range_2d(self, other: Self, range_mm: u64) -> bool {
        let r = range_mm as u128;
        self.dist_sq_2d(other) <= r.saturating_mul(r)
    }

    #[must_use]
    pub fn step_clamped(self, dx_mm: i64, forward_mm: i64, max_step_mm: i64) -> Self {
        let max_s = max_step_mm.max(0);
        let clamped_x = dx_mm.clamp(-max_s, max_s);
        let clamped_z = forward_mm.clamp(-max_s, max_s);
        Self {
            x_mm: self.x_mm.saturating_add(clamped_x),
            y_mm: self.y_mm,
            z_mm: self.z_mm.saturating_add(clamped_z),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_handle_validation() {
        let valid = AccountHandle::new("Kestrel_01", 42);
        assert!(valid.is_ok());
        assert_eq!(
            valid.map(|h| h.to_string()).ok().as_deref(),
            Some("Kestrel_01#0042")
        );
        assert!(AccountHandle::new("ab", 1).is_err());
        assert!(AccountHandle::new("bad name!", 1).is_err());
        assert!(AccountHandle::new("ValidName", 10_000).is_err());
    }

    #[test]
    fn pos3_range_check_is_exact() {
        let a = Pos3::from_meters(0, 0, 0);
        let b = Pos3::from_meters(3, 0, 4);
        assert!(a.within_range_2d(b, 5_000));
        assert!(!a.within_range_2d(b, 4_999));
    }
}
