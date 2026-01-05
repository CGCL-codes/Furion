use cosmwasm_std::{
    to_json_binary, Binary, CosmosMsg, Deps, DepsMut, Env, IbcMsg, MessageInfo, Response, StdResult
};
use crate::error::ContractError;
use crate::msg::{InstantiateMsg, QueryMsg, ExecuteMsg};
use crate::state::{CHAIN_ID, ERR_LOGS};

pub fn instantiate(
    deps: DepsMut,
    _env: Env,
    _info: MessageInfo,
    msg: InstantiateMsg,
) -> StdResult<Response> {
    CHAIN_ID.save(deps.storage, &msg.chain_id)?;
    ERR_LOGS.save(deps.storage, &Vec::new())?;

    Ok(Response::new()
    .add_attribute("method", "instantiate")
    .add_attribute("initiated_chain", msg.chain_id.to_string()))
    // .add_attribute("original_value", msg.original_value.to_string())
}

/* QUERY */
pub fn query(deps: Deps, _env: Env, msg: QueryMsg) -> StdResult<Binary> {
    use QueryMsg::*;

    match msg {
        // TODO: query interface
        // HistoryTxs{} => to_json_binary(&query::history_txs(deps)?),
        // WaitingList{} => to_json_binary(&query::waiting_list(deps)?),
        PendingList{} => to_json_binary(&query::pending_list(deps)?),
        MyErrLogs{} => to_json_binary(&query::my_err_logs(deps)?),
        MyTimeLogs{} => to_json_binary(&query::my_time_logs(deps)?),
    }
}

mod query {
    use crate::{msg::{MyErrLogsResp, MyTimeLogsResp, PendingListResp}, state::{PENDING_STATES, TIME_LOGS}};

    use super::*;

    // pub fn history_txs(deps: Deps) -> StdResult<HistoryTxsResp> {
    //     let history = HISTORY_TXS_LIST.load(deps.storage)?;
    //     Ok(HistoryTxsResp{ history })
    // }

    // pub fn waiting_list(deps: Deps) -> StdResult<WaitingListResp> {
    //     let lists = WAITING_LIST.range(deps.storage, None, None, cosmwasm_std::Order::Ascending)
    //     .collect::<StdResult<Vec<(u32, Vec<FcrossTx>)>>>()?;
    //     Ok(WaitingListResp{ waiting_tx_list: lists })
    // }

    pub fn pending_list(deps: Deps) -> StdResult<PendingListResp> {
        let lists = PENDING_STATES.range(deps.storage, None, None, cosmwasm_std::Order::Ascending)
        .collect::<StdResult<Vec<(u32, Vec<(u32, i64)>)>>>()?;
        Ok(PendingListResp{ pending_tx_list: lists })
    }

    pub fn my_err_logs(deps: Deps) -> StdResult<MyErrLogsResp> {
        let logs = ERR_LOGS.load(deps.storage)?;
        Ok(MyErrLogsResp{logs})
    }

    pub fn my_time_logs(deps: Deps) -> StdResult<MyTimeLogsResp> {
        let logs = TIME_LOGS.range(deps.storage, None, None, cosmwasm_std::Order::Ascending)
        .map(|item| {
            let (k, v) = item?;
            let log_str= format!("{}, {}, {}, {}, {}", k, v.on_chain_time.nanos(), match v.executed_time {
                None => "None".to_string(),
                Some(t) => t.nanos().to_string(),
            }, match v.vote_time {
                None => "None".to_string(),
                Some(t) => t.nanos().to_string(),
            }, match v.finalized_time {
                None => "None".to_string(),
                Some(t) => t.nanos().to_string(),
            });
            Ok(log_str)
        })
        .collect::<StdResult<Vec<String>>>()?;
        Ok(MyTimeLogsResp{ logs })
    }
}

/* EXECUTION */
pub fn execute(
    mut deps: DepsMut,
    env: Env,
    _info: MessageInfo,
    msg: ExecuteMsg,
) -> Result<Response, ContractError> {
    use ExecuteMsg::*;

    match msg {
        ExecuteTxs{ fcross_txs } => {
            // todo: classify every tx with different events
            let mut attrs: Vec<(String, String)> = Vec::new();
            let mut msgs: Vec<CosmosMsg> = Vec::new();
            fcross_txs
            .into_iter()
            .map(|tx|{
                let (a, m) = exec::execute_tx(&mut deps, &env, tx)?;
                attrs.extend(a);
                msgs.extend(m);
                Ok(())
            })
            .collect::<Result<Vec<()>, ContractError>>()?;
            Ok(Response::new().add_attributes(attrs).add_messages(msgs))
        },
        // todo
        FinalizeTx{ instruction } => {
            let (attrs, msgs) = exec::finalize_tx(&mut deps, &env, &instruction)?;
            Ok(Response::new().add_attributes(attrs).add_messages(msgs))
        },
    }
}

pub mod exec {
    use cosmwasm_std::{CosmosMsg, IbcTimeout, WasmMsg};

    use crate::{applications, error::ContractError, msg::{FcrossTx, Instruction}, state::{TimeInfo, HISTORY, MY_CHANNEL, ORIGINAL_VALUE, PENDING_STATES, STATES, TIME_LOGS, WAITING_LIST, MAX_PENDING_LEN}};

    use super::*;
    use crate::msg::{Operation, Vote};

    pub fn give_vote(tx_id: u32, chain_id: u16, status: bool, channel_id: String, env: &Env) -> StdResult<IbcMsg>{
        let my_vote = Vote{
            tx_id,
            chain_id,
            success: status,
        };
        let msg = IbcMsg::SendPacket {
            channel_id,
            data: to_json_binary(&my_vote)?,
            timeout: IbcTimeout::with_timestamp(env.block.time.plus_seconds(3600000)),
        };
        Ok(msg)
    }

    // pull new execution request from waiting list if exist
    // TODO: considering turn it into a sub-message that reply on error
    // pub fn pull_execution_request(deps: &mut DepsMut, env: &Env, addr: u32) -> StdResult<Option<CosmosMsg>>{
    //     let mut waiting_txs = WAITING_LIST.may_load(deps.storage, addr)?.unwrap_or(vec![]);
    //     if waiting_txs.len()==0{
    //         return Ok(None)
    //     }
    //     let next_tx = waiting_txs.remove(0);
    //     WAITING_LIST.save(deps.storage, addr, &waiting_txs)?;

    //     let tx_msg = to_json_binary(&ExecuteMsg::ExecuteTxs {
    //         fcross_txs: vec![next_tx],
    //     })?;
    //     Ok(Some(CosmosMsg::Wasm(WasmMsg::Execute {
    //         contract_addr: env.contract.address.to_string(),
    //         msg: tx_msg,
    //         funds: vec![],
    //     })))
    // }

    // pub fn new_finalization_request(deps: &mut DepsMut, env: &Env, tx_id: u32) -> StdResult<Option<CosmosMsg>>{
    //     // check if instruction is already received and cached
    //     let commitment = CACHED_INSTRUCTIONS.may_load(deps.storage, tx_id)?;
    //     match commitment {
    //         None => {
    //             Ok(None)
    //         },
    //         Some(commitment) => {
    //             CACHED_INSTRUCTIONS.remove(deps.storage, tx_id);
    //             let tx_msg = to_json_binary(&ExecuteMsg::FinalizeTx { instruction: Instruction{
    //                 tx_id,
    //                 commitment,
    //             }})?;
    //             Ok(Some(CosmosMsg::Wasm(WasmMsg::Execute {
    //                 contract_addr: env.contract.address.to_string(),
    //                 msg: tx_msg,
    //                 funds: vec![],
    //             })))
    //         },
    //     }
    // }

    pub fn execute_tx(
        deps: &mut DepsMut,
        env: &Env,
        tx: FcrossTx,
    ) -> Result<(Vec<(String, String)>, Vec<CosmosMsg>), ContractError> {
        let mut attrs: Vec<(String, String)> = Vec::new();
        let mut msgs: Vec<CosmosMsg> = Vec::new();
        let tx_id = tx.tx_id;
        let addr = tx.updating_state;

        // check pending length limit; if full, push tx to waiting list
        let mut pending_values = PENDING_STATES.may_load(deps.storage, addr)?.unwrap_or(vec![]);
        if pending_values.len() >= MAX_PENDING_LEN {
            let mut waiting_txs = WAITING_LIST.may_load(deps.storage, addr)?.unwrap_or(vec![]);
            waiting_txs.push(tx);
            WAITING_LIST.save(deps.storage, addr, &waiting_txs)?;
            // record on-chain time and history so finalization can find addr
            TIME_LOGS.save(deps.storage, tx_id, &TimeInfo {
                on_chain_time: env.block.time,
                executed_time: None,
                vote_time: None,
                finalized_time: None,
            })?;
            HISTORY.save(deps.storage, tx_id, &addr)?;
            // respond that tx was queued
            let mut attrs: Vec<(String, String)> = Vec::new();
            attrs.push(("queued_tx".to_string(), tx_id.to_string()));
            return Ok((attrs, msgs));
        }

        // execute
        let old_value = match pending_values.len()==0 {
            true => {
                STATES.may_load(deps.storage, addr)?.unwrap_or(ORIGINAL_VALUE)
            },
            false => {
                pending_values[pending_values.len()-1].1
            }
        };
        let new_value = match tx.operation {
            Operation::CreditBalance { amount } => {
                applications::credit_balance(old_value, amount)
            },
            Operation::DebitBalance { amount } => {
                applications::debit_balance(old_value, amount)
            }
            Operation::IntentionalFailure {  } => {
                applications::intentional_failure(old_value)
            }
        };
        match new_value {
            None => {},
            Some(v) => {
                pending_values.push((tx_id, v));
            },
        }

        // add vote
        let mut voted = false;
        if new_value.is_none()|| (new_value.is_some() && pending_values.len()==1) {
            voted = true;
            let vote_msg = give_vote(tx_id, CHAIN_ID.load(deps.storage)?, new_value.is_some(), MY_CHANNEL.load(deps.storage)?.channel_id, env)?;
            msgs.push(CosmosMsg::Ibc(vote_msg));
        }

        // log the on_chain time & executed time & voted_time of tx
        let mut tl = match TIME_LOGS.may_load(deps.storage, tx_id)? {
            None => TimeInfo {
                on_chain_time: env.block.time,
                executed_time: None,
                vote_time: None,
                finalized_time: None,
            },
            Some(t) => t,
        };
        tl.executed_time = Some(env.block.time);
        tl.vote_time = match voted {
            true => {Some(env.block.time)},
            false => {None},
        };
        TIME_LOGS.save(deps.storage, tx_id, &tl)?;
        // TIME_LOGS.save(deps.storage, tx_id, &TimeInfo {
        //     on_chain_time: env.block.time,
        //     executed_time: Some(env.block.time),
        //     vote_time: match voted {
        //         true => {Some(env.block.time)},
        //         false => {None},
        //     },
        //     finalized_time: None,
        // })?;
    

        // update history
        HISTORY.save(deps.storage, tx_id, &tx.updating_state)?;
        // update pending_states
        PENDING_STATES.save(deps.storage, addr, &pending_values)?;

        // response
        attrs.push(("executed_tx".to_string(), tx_id.to_string()));
        Ok((attrs, msgs))
    }

    // TODO: should be able to handle unordered instruction
    pub fn finalize_tx(
        deps: &mut DepsMut,
        env: &Env,
        instr: &Instruction,
    ) -> Result<(Vec<(String, String)>, Vec<CosmosMsg>), ContractError> {
        let mut msgs: Vec<CosmosMsg> = Vec::new();
        let mut attrs: Vec<(String, String)> = Vec::new();
        let tx_id = instr.tx_id;
        let addr = HISTORY.load(deps.storage, instr.tx_id)?;

        // log the finalization time
        let mut tl = TIME_LOGS.load(deps.storage, tx_id)?;
        tl.finalized_time = Some(env.block.time);
        TIME_LOGS.save(deps.storage, tx_id, &tl)?;

        // finalization
        let mut pending = PENDING_STATES.load(deps.storage, addr)?;
        let pos = pending.iter().position(|(i,_)|{*i==tx_id});
        let mut head_removed = false;
        match pos {
            None => {},
            Some(pos) => {
                if pos!=0 {
                    return Err(ContractError::FinaliazationMustBeHead);
                }
                match instr.commitment {
                    true => {
                        STATES.save(deps.storage, addr, &pending[0].1)?;
                        let pending = pending.split_off(1);
                        PENDING_STATES.save(deps.storage, addr, &pending)?;
                        // vote for new head if exists (this was the previously queued pending head)
                        if pending.len()>0 {
                            let new_head_tx = pending[0].0;
                            let vote_msg = give_vote(new_head_tx, CHAIN_ID.load(deps.storage)?, true, MY_CHANNEL.load(deps.storage)?.channel_id, env)?;
                            msgs.push(CosmosMsg::Ibc(vote_msg));
                            let mut tl = TIME_LOGS.load(deps.storage,new_head_tx)?;
                            tl.vote_time = Some(env.block.time);
                            TIME_LOGS.save(deps.storage, new_head_tx, &tl)?;
                        }
                        head_removed = true;
                    },
                    false => {
                        let pending = pending.split_off(1);
                        pending.iter().map(|(aborted_tx, _)| {
                            // vote for each
                            let vote_msg = give_vote(*aborted_tx, CHAIN_ID.load(deps.storage)?, false, MY_CHANNEL.load(deps.storage)?.channel_id, env)?;
                            msgs.push(CosmosMsg::Ibc(vote_msg));
                            let mut tl = TIME_LOGS.load(deps.storage, *aborted_tx)?;
                            tl.vote_time = Some(env.block.time);
                            TIME_LOGS.save(deps.storage, *aborted_tx, &tl)?;
                            Ok(())
                        })
                        .collect::<Result<Vec<()>, ContractError>>()?;
                        PENDING_STATES.save(deps.storage, addr, &vec![])?;
                        head_removed = true;
                    },
                }
            }
        }

        // If we removed the head, try to pull txs from WAITING_LIST to fill up pending up to MAX_PENDING_LEN
        // Instead of re-running the execution logic here, enqueue ExecuteTxs messages to let the contract
        // handle execution (avoids duplicating logic and keeps behavior consistent).
        if head_removed {
            // reload current pending
            let pending = PENDING_STATES.may_load(deps.storage, addr)?.unwrap_or(vec![]);
            let mut waiting = WAITING_LIST.may_load(deps.storage, addr)?.unwrap_or(vec![]);
            // keep pulling while we have capacity and waiting txs
            while pending.len() < MAX_PENDING_LEN && waiting.len() > 0 {
                // compute how many we can take in one batch
                let capacity = MAX_PENDING_LEN - pending.len();
                let take = std::cmp::min(capacity, waiting.len());
                // drain the first `take` txs into a batch
                let batch: Vec<_> = waiting.drain(0..take).collect();
                // build a single execute message containing the batch
                let tx_msg = to_json_binary(&ExecuteMsg::ExecuteTxs {
                    fcross_txs: batch,
                })?;
                msgs.push(CosmosMsg::Wasm(WasmMsg::Execute {
                    contract_addr: env.contract.address.to_string(),
                    msg: tx_msg,
                    funds: vec![],
                }));
                // Note: we don't modify PENDING_STATES here; the spawned ExecuteTxs will update it when executed.
            }
            // save updated waiting list
            WAITING_LIST.save(deps.storage, addr, &waiting)?;
        }

        // // pull next execution tx
        // match pull_execution_request(deps, env, addr)? {
        //     None => {},
        //     Some(new_execution_msg) => {
        //         msgs.push(new_execution_msg);
        //     }, 
        // }

        // resp
        attrs.extend(vec![("finalized_tx".to_string(), instr.tx_id.to_string()), ("committed".to_string(), instr.commitment.to_string())]);
        Ok((attrs, msgs))
    }
}