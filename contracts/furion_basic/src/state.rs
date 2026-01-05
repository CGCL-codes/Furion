use cosmwasm_schema::cw_serde;
use cosmwasm_std::Timestamp;
use cw_storage_plus::{Item, Map};

use crate::msg::FcrossTx;

pub const CHAIN_ID: Item<u16> = Item::new("chain_id");

// states
// pub const STATES: Map<u32, MFT> = Map::new("states");
// pub struct MFT {
//     pub pending_list: Vec<u32>,
//     pub futures: Vec<u32>,
// }
// for the sake of performance, decouple pending_list and futures from MFT, (tx_id, voted)
pub const PENDING_LIST: Map<u32, Vec<(u32, bool)>> = Map::new("pending_list");
pub const MAX_PENDING_LEN: usize = 12; // <15
pub const STATES: Map<u32, Vec<(u32, Vec<Option<i64>>)>> = Map::new("states"); // mft, addr=>mft,i.e., vec<(tx_id, versions)>, its length may temporarily larger than pending_list
pub const ORIGINAL_VALUE: i64 = 100; // default
// now that tx can access different states,  waiting_list is also indexed by state addr
pub const WAITING_LIST: Map<u32, Vec<FcrossTx>> = Map::new("waiting_list");

// record tx to history after executed, tx_id => accessed_states
pub const HISTORY: Map<u32, u32> = Map::new("history");

// mfs
// storage optimization enabled, we only record the full branches once
// pub const MF_MAP: Item<Vec<Option<i64>>> = Item::new("mf_maps"); // 2^pending_len
// pub const MF_VOTE_MAP: Map<u32, bool> = Map::new("mf_vote_maps"); // (bind with MF_MAP)
// pub const HISTORY_TXS_LIST: Item<Vec<u32>> = Item::new("history_txs_list"); // once executed, a tx is added to HISTORY_TXS_LIST, no matter pending or not

// pending txs
// the tx_id do not indicate their global sequence
// pub const PENDING_TX_LIST: Item<Vec<(u32, bool)>> = Item::new("pending_tx_list"); // (tx_id, voted)

// waiting txs
// pub const MAX_PENDING_LEN: usize = 6; // <15
// pub const WAITING_TXS_LIST: Item<Vec<FcrossTx>> = Item::new("waiting_txs_list");


// ibc relevant states
pub const MY_CHANNEL: Item<ChannelInfo> = Item::new("my_channel");

#[cw_serde]
pub struct ChannelInfo {
    pub channel_id: String,
    /// whether the channel is completely set up
    pub finalized: bool,
}

// log relevant states
pub const ERR_LOGS: Item<Vec<String>> = Item::new("err_logs");
pub const TIME_LOGS: Map<u32, TimeInfo> = Map::new("time_logs");

#[cw_serde]
pub struct TimeInfo {
    pub on_chain_time: Timestamp,
    pub executed_time: Option<Timestamp>,
    pub vote_time: Option<Timestamp>,
    pub finalized_time: Option<Timestamp>,
}