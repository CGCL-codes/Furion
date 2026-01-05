use cosmwasm_std::{Storage};

use crate::{contract::exec::ExecutionStatus, error::ContractError, state::{ORIGINAL_VALUE, STATES}};

pub fn credit_balance(store: &mut dyn Storage, addr: u32, amount: i64, tx_id: u32) -> Result<ExecutionStatus, ContractError>{
    let mut all_mfts = STATES.may_load(store, addr)?.unwrap_or(vec![(0, vec![Some(ORIGINAL_VALUE)])]);
    let mut versions = all_mfts[all_mfts.len()-1].1.clone();
    let new_versions = versions
        .iter()
        .map(|&i| {
            match i {
                None => None,
                Some(v) => Some(v+amount),
            }
        })
        .collect::<Vec<Option<i64>>>();
    versions.extend(new_versions);
    all_mfts.push((tx_id, versions));
    STATES.save(store, addr, &all_mfts)?;
    
    Ok(ExecutionStatus::Success)
}

pub fn debit_balance(store: &mut dyn Storage, addr: u32, amount: i64, tx_id: u32) -> Result<ExecutionStatus, ContractError>{
    let mut all_mfts = STATES.may_load(store, addr)?.unwrap_or(vec![(0, vec![Some(ORIGINAL_VALUE)])]);
    let mut versions = all_mfts[all_mfts.len()-1].1.clone();
    let mut success_case= false;
    let mut failure_case = false;
    let new_versions = versions
        .iter()
        .map(|&i| {
            match i {
                None => None,
                Some(v) => match v>=amount {
                    true => {
                        success_case = true;
                        Some(v-amount)
                    },
                    false => {
                        failure_case = true;
                        None
                    },
                },
            }
        })
        .collect::<Vec<Option<i64>>>();
    versions.extend(new_versions);
    all_mfts.push((tx_id, versions));
    STATES.save(store, addr, &all_mfts)?;
    
    match (success_case, failure_case) {
        (true, true) => Ok(ExecutionStatus::Uncertainty),
        (true, false) => Ok(ExecutionStatus::Success),
        (false, true) => Ok(ExecutionStatus::Failure),
        (false, false) => Err(ContractError::Unexpected()),
    }
}

pub fn intentional_failure(store: &mut dyn Storage, addr: u32, tx_id: u32) -> Result<ExecutionStatus, ContractError>{
    let mut all_mfts = STATES.may_load(store, addr)?.unwrap_or(vec![(0, vec![Some(ORIGINAL_VALUE)])]);
    let mut versions = all_mfts[all_mfts.len()-1].1.clone();
    let new_versions = versions
        .iter()
        .map(|&i| {
            match i {
                None => None,
                Some(_v) => None,
            }
        })
        .collect::<Vec<Option<i64>>>();
    versions.extend(new_versions);
    all_mfts.push((tx_id, versions));
    STATES.save(store, addr, &all_mfts)?;
    
    Ok(ExecutionStatus::Failure)
}

