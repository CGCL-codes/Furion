use cosmwasm_schema::{cw_serde, QueryResponses};

/* Initiate */
#[cw_serde]
pub struct InstantiateMsg {
    pub chain_id: u16,
    // pub original_value: i64,
}

/* Execute */
#[cw_serde]
pub enum ExecuteMsg {
    ExecuteTxs { fcross_txs: Vec<FcrossTx> },
    FinalizeTx { instruction: Instruction },
}

#[cw_serde]
pub struct FcrossTx{
    pub tx_id: u32,
    pub updating_state: u32,
    pub operation: Operation,
}

#[cw_serde]
pub enum Operation {
    CreditBalance { amount: i64 },
    DebitBalance { amount: i64 },
    IntentionalFailure {},
}

#[cw_serde]
pub struct Instruction{
    pub tx_id: u32,
    pub commitment: bool,
}

/* Query */
#[cw_serde]
#[derive(QueryResponses)]
pub enum QueryMsg {
    // #[returns(HistoryTxsResp)]
    // HistoryTxs {},
    // #[returns(WaitingListResp)]
    // WaitingList {},
    #[returns(PendingListResp)]
    PendingList {},
    #[returns(MyErrLogsResp)]
    MyErrLogs{},
    #[returns(MyTimeLogsResp)]
    MyTimeLogs{},
}

#[cw_serde]
pub struct HistoryTxsResp {
    pub history: Vec<u32>,
}

#[cw_serde]
pub struct MultifutureResp {
    pub futures: Vec<String>,
}

#[cw_serde]
pub struct AllMfsResp {
    pub mfs: Vec<(u32, String)>,
}

#[cw_serde]
pub struct WaitingListResp {
    pub waiting_tx_list: Vec<(u32, Vec<FcrossTx>)>,
}

#[cw_serde]
pub struct PendingListResp {
    pub pending_tx_list: Vec<(u32, Vec<(u32, i64)>)>,
}

#[cw_serde]
pub struct MyErrLogsResp {
    pub logs: Vec<String>,
}

#[cw_serde]
pub struct MyTimeLogsResp {
    pub logs: Vec<String>,
}

// send from coordinator chain
#[cw_serde]
pub struct Vote{
    pub tx_id: u32,
    pub chain_id: u16,
    pub success: bool,
}

