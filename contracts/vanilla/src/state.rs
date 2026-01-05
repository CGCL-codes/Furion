use cosmwasm_schema::cw_serde;
use cosmwasm_std::Timestamp;
use cw_storage_plus::{Item, Map};

use crate::msg::FcrossTx;

pub const CHAIN_ID: Item<u16> = Item::new("chain_id");

pub const ORIGINAL_VALUE: i64 = 100; // default
pub const STATES: Map<u32, i64> = Map::new("states");
pub const PROCESSING_TXS: Map<u32, (FcrossTx, Option<i64>)> = Map::new("pending_txs"); // addr => (processing_tx, result)
pub const WAITING_LIST: Map<u32, Vec<FcrossTx>> = Map::new("waiting_list"); // addr => vec<waiting_tx>

// record tx to history after executed, tx_id => accessed_states
pub const HISTORY: Map<u32, u32> = Map::new("history");

// pub const CACHED_INSTRUCTIONS: Map<u32, bool> = Map::new("cached_instructions"); // record tx to history after executed, tx_id => accessed_states


// ibc relevant states
pub const MY_CHANNEL: Item<ChannelInfo> = Item::new("my_channel");

#[cw_serde]
pub struct ChannelInfo {
    pub channel_id: String,
    /// whether the channel is completely set up
    pub finalized: bool,
}

// log relevant states
// pub const ERR_LOGS: Item<String> = Item::new("err_logs");
pub const ERR_LOGS: Item<Vec<String>> = Item::new("err_logs");
pub const TIME_LOGS: Map<u32, TimeInfo> = Map::new("time_logs");

#[cw_serde]
pub struct TimeInfo {
    pub on_chain_time: Timestamp,
    pub executed_time: Option<Timestamp>,
    pub vote_time: Option<Timestamp>,
    pub finalized_time: Option<Timestamp>,
}