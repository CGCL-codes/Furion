use cosmwasm_schema::cw_serde;
use cosmwasm_std::Timestamp;
use cw_storage_plus::{Item, Map};

use crate::msg::FcrossTx;

pub const CHAIN_ID: Item<u16> = Item::new("chain_id");

pub const ORIGINAL_VALUE: i64 = 100; // default 100

pub const STATES : Map<u32, i64> = Map::new("states");
// addr => vec<(tx_id, state_value)>
pub const PENDING_STATES: Map<u32, Vec<(u32, i64)>> = Map::new("pending_states"); // first element in the list vote, others do not
pub const MAX_PENDING_LEN: usize = 10;
// addr => vec<waiting_txs>
pub const WAITING_LIST: Map<u32, Vec<FcrossTx>> = Map::new("waiting_list");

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