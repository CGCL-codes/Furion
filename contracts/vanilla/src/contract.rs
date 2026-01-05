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
        WaitingList{} => to_json_binary(&query::waiting_list(deps)?),
        MyErrLogs{} => to_json_binary(&query::my_err_logs(deps)?),
        MyTimeLogs{} => to_json_binary(&query::my_time_logs(deps)?),
    }
}

mod query {
    use crate::{msg::{FcrossTx, MyErrLogsResp, MyTimeLogsResp, WaitingListResp}, state::{TIME_LOGS, WAITING_LIST}};

    use super::*;

    // pub fn history_txs(deps: Deps) -> StdResult<HistoryTxsResp> {
    //     let history = HISTORY_TXS_LIST.load(deps.storage)?;
    //     Ok(HistoryTxsResp{ history })
    // }

    pub fn waiting_list(deps: Deps) -> StdResult<WaitingListResp> {
        let lists = WAITING_LIST.range(deps.storage, None, None, cosmwasm_std::Order::Ascending)
        .collect::<StdResult<Vec<(u32, Vec<FcrossTx>)>>>()?;
        Ok(WaitingListResp{ waiting_tx_list: lists })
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

    use crate::{applications, error::ContractError, msg::{FcrossTx, Instruction}, state::{TimeInfo, HISTORY, MY_CHANNEL, PROCESSING_TXS, STATES, TIME_LOGS, WAITING_LIST}};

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
    pub fn pull_execution_request(deps: &mut DepsMut, env: &Env, addr: u32) -> StdResult<Option<CosmosMsg>>{
        let mut waiting_txs = WAITING_LIST.may_load(deps.storage, addr)?.unwrap_or(vec![]);
        if waiting_txs.len()==0{
            return Ok(None)
        }
        let next_tx = waiting_txs.remove(0);
        WAITING_LIST.save(deps.storage, addr, &waiting_txs)?;

        let tx_msg = to_json_binary(&ExecuteMsg::ExecuteTxs {
            fcross_txs: vec![next_tx],
        })?;
        Ok(Some(CosmosMsg::Wasm(WasmMsg::Execute {
            contract_addr: env.contract.address.to_string(),
            msg: tx_msg,
            funds: vec![],
        })))
    }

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

        // if already have pending tx, add to waiting_list and return
        let processing = PROCESSING_TXS.may_load(deps.storage, addr)?;
        if processing.is_some() {
            let mut waiting = WAITING_LIST.may_load(deps.storage, addr)?.unwrap_or(vec![]);
            waiting.push(tx);
            WAITING_LIST.save(deps.storage, addr, &waiting)?;
            // log the on-chain time of tx and return
            TIME_LOGS.save(deps.storage, tx_id, &TimeInfo{
                on_chain_time: env.block.time,
                executed_time: None,
                vote_time: None,
                finalized_time: None,
            })?;
            // attrs.extend(vec![("state_locked".to_string(), pending_tx.unwrap().0.tx_id.to_string()), ("cached_tx".to_string(), tx_id.to_string())]);
            return Ok((attrs, msgs))
        }

        // log the executed time of tx
        TIME_LOGS.update(deps.storage, tx.tx_id, |t|->StdResult<_>{
            match t {
                None => Ok(TimeInfo {
                    on_chain_time: env.block.time,
                    executed_time: Some(env.block.time),
                    vote_time: Some(env.block.time),
                    finalized_time: None,
                }),
                Some(mut ts) => {
                    ts.executed_time = Some(env.block.time);
                    ts.vote_time = Some(env.block.time);
                    Ok(ts)
                }
            }
        })?;

        // execute
        let new_value = match tx.operation {
            Operation::CreditBalance { amount } => {
                applications::credit_balance(deps.storage, tx.updating_state, amount)
            },
            Operation::DebitBalance { amount } => {
                applications::debit_balance(deps.storage, tx.updating_state, amount)
            }
            Operation::IntentionalFailure {  } => {
                applications::intentional_failure(deps.storage, tx.updating_state)
            }
        }?;

        // add vote
        let vote_msg = give_vote(tx_id, CHAIN_ID.load(deps.storage)?, new_value.is_some(), MY_CHANNEL.load(deps.storage)?.channel_id, env)?;
        msgs.push(CosmosMsg::Ibc(vote_msg));

        // early abort disabled
        if new_value.is_none() {
        }

        // update history
        HISTORY.save(deps.storage, tx_id, &tx.updating_state)?;
        // add as processing_tx
        PROCESSING_TXS.save(deps.storage, addr, &(tx, new_value))?;

        // // if instruction already received, finalize it
        // match new_finalization_request(deps, env, tx_id)? {
        //     None => {},
        //     Some(new_finalization_msg) => {
        //         msgs.push(new_finalization_msg);
        //     }
        // }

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

        // pre-finalization check, check tx_id match
        let processing = PROCESSING_TXS.load(deps.storage, addr)?;
        if processing.0.tx_id!=tx_id {
            return Err(ContractError::UnexpectedTxFinalization { expected: processing.0.tx_id, received: tx_id })
        }
        if instr.commitment && processing.1.is_none()  {
            return Err(ContractError::ContradictoryFinaliazationDecision)
        }

        // finalization
        // update current state
        if instr.commitment {
            let new_value = processing.1.unwrap();
            STATES.save(deps.storage, addr, &new_value)?;
        }
        // clear pending tx
        PROCESSING_TXS.remove(deps.storage, addr);
        // pull next execution tx
        match pull_execution_request(deps, env, addr)? {
            None => {},
            Some(new_execution_msg) => {
                msgs.push(new_execution_msg);
            }, 
        }
        // log the end time of tx
        let mut tl = TIME_LOGS.load(deps.storage, tx_id)?;
        tl.finalized_time = Some(env.block.time);
        TIME_LOGS.save(deps.storage, tx_id, &tl)?;

        // resp
        attrs.extend(vec![("finalized_tx".to_string(), instr.tx_id.to_string()), ("committed".to_string(), instr.commitment.to_string())]);
        Ok((attrs, msgs))
    }
}