//! Engine-agnostic wire contract shared by all server runners and thin clients.
//! Walking skeleton uses length-prefixed JSON framing (swappable to bit-packed
//! `FlatBuffers` in Commit 08 without changing client/server call sites).

use gf_types::{
    AccountHandle, AuctionId, ClassId, EntityId, FactionId, ItemUuid, LineageId, Pos3, RegionId,
    SettlementId, Tick,
};
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

pub const PROTOCOL_VERSION: u16 = 2;
pub const DEFAULT_AOI_RADIUS_MM: u64 = 150_000;
/// Hard cap on wire frame payload (256 KiB) to prevent memory-exhaustion packet attacks.
pub const MAX_FRAME_BYTES: usize = 262_144;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatChannel {
    LocalSay,
    Zone,
    Party,
    Guild,
    LfgBoard,
    AuctionStage,
}

/// Client-to-server intent packets (client never sends authoritative HP, coins, or position).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClientIntent {
    Handshake {
        protocol_version: u16,
        account: AccountHandle,
        lineage: LineageId,
        class: ClassId,
        faction: FactionId,
    },
    MoveInput {
        client_tick: Tick,
        dx_mm: i32,
        dz_mm: i32,
    },
    CastAbility {
        client_tick: Tick,
        ability_id: String,
        target: EntityId,
    },
    HarvestVein {
        vein_id: String,
    },
    ProspectVein {
        vein_id: String,
    },
    CraftRecipe {
        recipe_id: String,
    },
    RestAtHearth,
    RequestTrade {
        to: EntityId,
        item_uuid: ItemUuid,
    },
    StartAuction {
        item_uuid: ItemUuid,
        reserve_coins: u64,
        commission_bps: u16,
    },
    PlaceBid {
        lot_id: AuctionId,
        bid_coins: u64,
    },
    AdvanceGavel {
        lot_id: AuctionId,
    },
    Chat {
        channel: ChatChannel,
        body: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntitySnapshot {
    pub id: EntityId,
    pub handle: String,
    pub class: ClassId,
    pub faction: FactionId,
    pub pos: Pos3,
    pub hp: u32,
    pub max_hp: u32,
    pub coins: u64,
    pub ley_fatigue: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuctionSummary {
    pub lot_id: AuctionId,
    pub settlement_id: SettlementId,
    pub item_def_id: String,
    pub item_uuid: ItemUuid,
    pub seller: EntityId,
    pub auctioneer: EntityId,
    pub highest_bid: u64,
    pub reserve_coins: u64,
    pub status: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldSnapshotDelta {
    pub server_tick: Tick,
    pub region_id: RegionId,
    pub entities: Vec<EntitySnapshot>,
    pub active_auctions: Vec<AuctionSummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerMessage {
    Welcome {
        entity_id: EntityId,
        region_id: RegionId,
        tick_hz: u16,
    },
    Snapshot(WorldSnapshotDelta),
    Notice {
        text: String,
    },
    ChatBroadcast {
        sender: String,
        channel: ChatChannel,
        body: String,
    },
    Rejected {
        reason: String,
    },
}

pub fn filter_aoi(
    viewer_pos: Pos3,
    radius_mm: u64,
    snapshots: &[EntitySnapshot],
) -> Vec<&EntitySnapshot> {
    snapshots
        .iter()
        .filter(|e| viewer_pos.within_range_2d(e.pos, radius_mm))
        .collect()
}

/// Writes a 4-byte big-endian length-prefixed JSON frame.
pub fn write_frame<W: Write, T: Serialize>(writer: &mut W, msg: &T) -> io::Result<usize> {
    let payload = serde_json::to_vec(msg)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    if payload.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "frame exceeds MAX_FRAME_BYTES",
        ));
    }
    let len = u32::try_from(payload.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "frame length overflow"))?;
    writer.write_all(&len.to_be_bytes())?;
    writer.write_all(&payload)?;
    writer.flush()?;
    Ok(4 + payload.len())
}

/// Reads a 4-byte big-endian length-prefixed JSON frame.
pub fn read_frame<R: Read, T: for<'de> Deserialize<'de>>(reader: &mut R) -> io::Result<T> {
    let mut len_buf = [0u8; 4];
    reader.read_exact(&mut len_buf)?;
    let len = usize::try_from(u32::from_be_bytes(len_buf))
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid frame length"))?;
    if len == 0 || len > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame length out of bounds",
        ));
    }
    let mut buf = vec![0u8; len];
    reader.read_exact(&mut buf)?;
    serde_json::from_slice(&buf)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
}
