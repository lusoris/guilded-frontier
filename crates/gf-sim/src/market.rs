//! Two-Tier Local Exchange & Player-Run Live Auction Stage (Plan 09).
//!
//! Enforces strict settlement locality (zero cross-zone teleport AH) and atomic
//! server-side escrow so neither seller nor Auctioneer can scam bidders.

use gf_types::{AuctionId, EntityId, ItemUuid, SettlementId, Tick};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Maximum Auctioneer commission allowed under Frontier Charter law (5.00% = 500 bps).
pub const MAX_AUCTIONEER_COMMISSION_BPS: u16 = 500;

/// Charter Hub house tax sink on settled live auctions (2.00% = 200 bps).
pub const CHARTER_AUCTION_TAX_BPS: u16 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuctionStatus {
    Open,
    GoingOnce,
    GoingTwice,
    Settled,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuctionLot {
    pub lot_id: AuctionId,
    pub settlement_id: SettlementId,
    pub seller: EntityId,
    pub auctioneer: EntityId,
    pub item_uuid: ItemUuid,
    pub item_def_id: String,
    pub reserve_coins: u64,
    pub commission_bps: u16,
    pub highest_bid: u64,
    pub highest_bidder: Option<EntityId>,
    pub opened_at_tick: Tick,
    pub status: AuctionStatus,
}

impl AuctionLot {
    /// Calculates `(seller_payout, auctioneer_commission, charter_tax_sink)` from `final_bid`.
    pub const fn compute_payouts(final_bid: u64, commission_bps: u16) -> (u64, u64, u64) {
        let commission = final_bid.saturating_mul(commission_bps as u64) / 10_000;
        let tax = final_bid.saturating_mul(CHARTER_AUCTION_TAX_BPS as u64) / 10_000;
        let seller_payout = final_bid.saturating_sub(commission).saturating_sub(tax);
        (seller_payout, commission, tax)
    }
}

/// Settlement-bound local order-book listing (Tier 1 commodity trade).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalListing {
    pub item_uuid: ItemUuid,
    pub settlement_id: SettlementId,
    pub seller: EntityId,
    pub price_coins: u64,
}

#[derive(Debug, Default, Clone)]
pub struct ExchangeState {
    next_auction_id: u64,
    pub lots: BTreeMap<AuctionId, AuctionLot>,
    pub local_listings: BTreeMap<ItemUuid, LocalListing>,
}

impl ExchangeState {
    pub fn allocate_auction_id(&mut self) -> AuctionId {
        self.next_auction_id = self.next_auction_id.saturating_add(1);
        AuctionId(self.next_auction_id)
    }

    pub fn active_lots(&self) -> Vec<&AuctionLot> {
        self.lots
            .values()
            .filter(|l| {
                matches!(
                    l.status,
                    AuctionStatus::Open | AuctionStatus::GoingOnce | AuctionStatus::GoingTwice
                )
            })
            .collect()
    }
}
