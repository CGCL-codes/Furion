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
    // map type do not need init
    // MF_MAP.save(deps.storage, &vec![Some(msg.original_value)])?;
    // PENDING_LIST.save(deps.storage, &Vec::new())?;
    // HISTORY_TXS_LIST.save(deps.storage, &vec![0])?;
    // WAITING_TX_LIST.save(deps.storage, &Vec::new())?;
    ERR_LOGS.save(deps.storage, &Vec::new())?;

    Ok(Response::new()
    .add_attribute("method", "instantiate")
    .add_attribute("initiated_chain", msg.chain_id.to_string()))
    // .add_attribute("original_value", msg.original_value.to_string()))
}

/* QUERY */
pub fn query(deps: Deps, _env: Env, msg: QueryMsg) -> StdResult<Binary> {
    use QueryMsg::*;

    match msg {
        Multifuture{} => to_json_binary(&query::multifuture(deps)?),
        WaitingList {} => to_json_binary(&query::waiting_list(deps)?),
        PendingList {} => to_json_binary(&query::pending_list(deps)?),
        MyErrLogs{} => to_json_binary(&query::my_err_logs(deps)?),
        MyTimeLogs{} => to_json_binary(&query::my_time_logs(deps)?),
    }
}

mod query {
    use crate::{msg::{FcrossTx, MultifutureResp, MyErrLogsResp, MyTimeLogsResp, PendingListResp, WaitingListResp}, state::{CURRENT_PENDING_NUM, STATES, TIME_LOGS, WAITING_LIST}};

    use super::*;

    pub fn multifuture(deps: Deps) -> StdResult<MultifutureResp> {
        let mfts = STATES.range(deps.storage, None, None, cosmwasm_std::Order::Ascending)
        .map(|i| {
            let (k, v) = i?;
            Ok(format!("Addr: {}, MFT: {:?}", k, v))
        })
        .collect::<StdResult<Vec<String>>>()?;
        Ok(MultifutureResp{futures: mfts})
    }

    pub fn waiting_list(deps: Deps) -> StdResult<WaitingListResp> {
        let lists = WAITING_LIST.range(deps.storage, None, None, cosmwasm_std::Order::Ascending)
        .collect::<StdResult<Vec<(u32, Vec<FcrossTx>)>>>()?;
        Ok(WaitingListResp{ waiting_tx_list: lists })
    }

    pub fn pending_list(deps: Deps) -> StdResult<PendingListResp> {
        let lists = CURRENT_PENDING_NUM.range(deps.storage, None, None, cosmwasm_std::Order::Ascending)
        .collect::<StdResult<Vec<(u32, u32)>>>()?;
        Ok(PendingListResp { pending_tx_list: lists })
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
    use cosmwasm_std::{CosmosMsg, WasmMsg};

    use crate::{applications::{self, derive_scope}, error::ContractError, msg::{FcrossTx, Instruction}, state::{TimeInfo, CURRENT_PENDING_NUM, HISTORY, MAX_PENDING_LEN, MY_CHANNEL, NUM_LARGE_ENOUGH, STATES, TIME_LOGS, WAITING_LIST}, utils};

    use super::*;
    use crate::msg::{Operation, Vote};

    // #[derive(Debug, Clone, Copy)]
    #[derive(Debug, Clone)]
    pub enum ExecutionStatus {
        Success,
        Failure,
        Uncertainty,
    }

    // default to trim the inherited
    pub fn check_execution_stautus(mfs: &Vec<Option<i64>>, pos: usize) -> ExecutionStatus{
        let values = &mfs[(1<<pos)..(1<<(pos+1))];
        let has_some = values.iter().any(|v| v.is_some());
        let has_none = values.iter().any(|v| v.is_none());
        match (has_some, has_none) {
            (true, false) => ExecutionStatus::Success,
            (false, true) => ExecutionStatus::Failure,
            (true, true) => ExecutionStatus::Uncertainty,
            // if the mf vec is empty then this branch may be triggered, there is something wrong with that
            _ => unreachable!(),
        }
    }

    pub fn generate_vote(tx_id: u32, chain_id: u16, status: ExecutionStatus, channel_id: String, env: &Env) -> StdResult<IbcMsg>{
        // must eliminate case ExecutionStatus::Uncertainty before entering the function
        let my_vote = Vote{
            tx_id,
            chain_id,
            success: match status {
                ExecutionStatus::Success=>true,
                ExecutionStatus::Failure=>false,
                _=>unreachable!(),
            },
        };
        let msg = IbcMsg::SendPacket {
            channel_id,
            data: to_json_binary(&my_vote)?,
            timeout: utils::get_timeout(env),
        };
        Ok(msg)
    }

    // pub fn format_mf(mf: &Vec<Option<i64>>) -> String{
    //     mf
    //     .iter()
    //     .map(|item| {
    //         match item {
    //             Some(i)=>i.to_string(),
    //             None=>"None".to_string()
    //         }
    //     })
    //     .collect::<Vec<String>>()
    //     .join(",")
    // }

    pub fn execute_tx(
        deps: &mut DepsMut,
        env: &Env,
        tx: FcrossTx,
    ) -> Result<(Vec<(String, String)>, Vec<CosmosMsg>), ContractError> {
        let mut attrs: Vec<(String, String)> = Vec::new();
        let mut msgs: Vec<CosmosMsg> = Vec::new();

        // if any updated MFT is full, add the tx to the waiting list and return
        let tx_id = tx.tx_id;
        let mut pending = CURRENT_PENDING_NUM.may_load(deps.storage, tx.updating_state)?.unwrap_or(0);
        let full = pending as usize>=MAX_PENDING_LEN;
        if full {
            WAITING_LIST.update(deps.storage, tx.updating_state, |w|->StdResult<_> {
                match w {
                    None => {Ok(vec![tx])},
                    Some(mut waiting) => {
                        waiting.push(tx);
                        Ok(waiting)
                    },
                }
            })?;
            // log the on-chain time of tx and return
            TIME_LOGS.save(deps.storage, tx_id, &TimeInfo{
                on_chain_time: env.block.time,
                executed_time: None,
                vote_time: None,
                finalized_time: None,
            })?;
            return Ok((attrs, msgs));
        }

        // execution
        let status = match tx.operation {
            Operation::CreditBalance { amount } => {
                applications::credit_balance(deps.storage, amount, &tx)
            },
            Operation::DebitBalance { amount } => {
                applications::debit_balance(deps.storage, amount, &tx)
            }
            Operation::IntentionalFailure {  } => {
                applications::intentional_failure(deps.storage, &tx)
            }
        }?;

        // log the executed and vote time of tx
        TIME_LOGS.update(deps.storage, tx.tx_id, |t|->StdResult<_>{
            match t {
                None => {
                    match status {
                        ExecutionStatus::Success|ExecutionStatus::Failure=>{
                            Ok(TimeInfo {
                                on_chain_time: env.block.time,
                                executed_time: Some(env.block.time),
                                vote_time: Some(env.block.time),
                                finalized_time: None,
                            })
                        },
                        ExecutionStatus::Uncertainty=>{
                            Ok(TimeInfo {
                                on_chain_time: env.block.time,
                                executed_time: Some(env.block.time),
                                vote_time: None,
                                finalized_time: None,
                            })
                        },
                    }
                },
                Some(mut ts) => {
                    ts.executed_time = Some(env.block.time);
                    ts.vote_time = match status {
                        ExecutionStatus::Success|ExecutionStatus::Failure =>{
                            Some(env.block.time)
                        }
                        ExecutionStatus::Uncertainty => {None}
                    };
                    Ok(ts)
                }
            }
        })?;

        // response
        match status {
            ExecutionStatus::Success | ExecutionStatus::Failure => {
                let msg = generate_vote(tx.tx_id, CHAIN_ID.load(deps.storage)?, status, MY_CHANNEL.load(deps.storage)?.channel_id, env)?;
                attrs.push((format!("tx{}_voted", tx.tx_id), "true".to_string()));
                msgs.push(CosmosMsg::Ibc(msg));
                true
            },
            ExecutionStatus::Uncertainty => {
                // log unvoted
                false
                // attrs.push(("voted".to_string(), "false".to_string()));
            },
        };
        // update pending_list
        pending += 1;
        CURRENT_PENDING_NUM.save(deps.storage, tx.updating_state, &pending)?;
        // update history
        HISTORY.save(deps.storage, tx.tx_id, &tx.updating_state)?;
        // attrs.extend(vec![("executed_tx".to_string(), tx.tx_id.to_string()), (format!("new_mf_{}", tx.tx_id), format_mf(&old_values))]);
        // attrs.extend(vec![("executed_tx".to_string(), tx.tx_id.to_string()), (format!("new_mf_{}_len", tx.tx_id), mfs.len().to_string())]);
        Ok((attrs, msgs))
    }

    pub fn finalize_tx(
        deps: &mut DepsMut,
        env: &Env,
        instr: &Instruction,
    ) -> Result<(Vec<(String, String)>, Vec<CosmosMsg>), ContractError> {
        let mut msgs: Vec<CosmosMsg> = Vec::new();
        let mut attrs: Vec<(String, String)> = Vec::new();

        // pre-finalization check
        let updated_state = HISTORY.load(deps.storage, instr.tx_id)?;
        let mut pending = CURRENT_PENDING_NUM.load(deps.storage, updated_state)?;

        // log the end time of tx
        let mut tl = TIME_LOGS.load(deps.storage, instr.tx_id)?;
        tl.finalized_time = Some(env.block.time);
        TIME_LOGS.save(deps.storage, instr.tx_id, &tl)?;

        // finalization
        let chain_id = CHAIN_ID.load(deps.storage)?;
        let channel_id = MY_CHANNEL.load(deps.storage)?.channel_id;
        // update MFT & pending_list
        let mut garbage_collection = 0;
        let mut start = false;
        let mut last_scope: (i64, i64) = (0, 0);
        let mut old_mfs = STATES.load(deps.storage, updated_state)?;
        for (i, ru) in old_mfs.iter_mut().enumerate() {
            if ru.tx_id==instr.tx_id {
                // just start
                if instr.commitment {
                    ru.original_scope = ru.updated_scope.unwrap();
                    ru.committed = true;
                } else {
                    // maintain original value
                    ru.committed = false;
                }
                ru.updated_scope = None;
                last_scope = ru.original_scope;
                start = true;
            } else if start {
                // flush operation
                ru.original_scope = last_scope;
                let new_scope = match ru.operation {
                    Operation::CreditBalance { amount } => {(last_scope.0+amount, last_scope.1+amount)},
                    Operation::DebitBalance { amount } => {(last_scope.0-amount, last_scope.1-amount)},
                    Operation::IntentionalFailure {  } => { (last_scope.0-NUM_LARGE_ENOUGH, last_scope.1-NUM_LARGE_ENOUGH) }
                };
                if ru.updated_scope.is_none() {
                    // finalized
                    if ru.committed {
                        // committed
                        ru.original_scope = new_scope;
                    } else {
                        // aborted
                    }
                } else {
                    // pending
                    ru.updated_scope = Some(new_scope);
                    if !ru.voted {
                        let status = match (new_scope.0>=0, new_scope.1>=0) {
                            (true, true) => {ExecutionStatus::Success},
                            (false, true) => {ExecutionStatus::Uncertainty},
                            (false, false) => {ExecutionStatus::Failure},
                            (true, false) => {return Err(ContractError::Unexpected())},
                        };
                        match status {
                            ExecutionStatus::Success|ExecutionStatus::Failure => {
                                let msg = generate_vote(ru.tx_id, chain_id, status, channel_id.clone(), env)?;
                                attrs.push((format!("tx{}_voted", ru.tx_id), "true".to_string()));
                                msgs.push(CosmosMsg::Ibc(msg));
                                ru.voted = true;
                                // log the voted time of ru.tx_id
                                let mut tl = TIME_LOGS.load(deps.storage, ru.tx_id)?;
                                tl.vote_time = Some(env.block.time);
                                TIME_LOGS.save(deps.storage, ru.tx_id, &tl)?;
                            },
                            ExecutionStatus::Uncertainty => {},
                        }
                    }
                }
                last_scope = derive_scope(&ru);
            } else {
                // not start
            }

            // garbage collection check
            if i==(garbage_collection+1) && ru.updated_scope.is_none() {
                garbage_collection+=1;
            }
        }
        let updated_mfs = old_mfs.split_off(garbage_collection);
        STATES.save(deps.storage, updated_state, &updated_mfs)?;

        // update pending_list
        pending-=1;
        CURRENT_PENDING_NUM.save(deps.storage, updated_state, &pending)?;

        // execute a new waiting tx
        // TODO: considering turn it into a sub-message that reply on error
        let mut waiting_txs = WAITING_LIST.may_load(deps.storage, updated_state)?.unwrap_or(vec![]);
        if waiting_txs.len()!=0{
            let next_tx = waiting_txs.remove(0);
            let tx_msg = to_json_binary(&ExecuteMsg::ExecuteTxs {
                fcross_txs: vec![next_tx],
            })?;
            msgs.push(CosmosMsg::Wasm(WasmMsg::Execute {
                contract_addr: env.contract.address.to_string(),
                msg: tx_msg,
                funds: vec![],
            }));
            // update waiting_tx_list
            WAITING_LIST.save(deps.storage, updated_state, &waiting_txs)?;
        }

        // resp
        attrs.extend(vec![("finalized_tx".to_string(), instr.tx_id.to_string()), ("committed".to_string(), instr.commitment.to_string())]);
        Ok((attrs, msgs))
    }
}