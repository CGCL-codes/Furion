use cosmwasm_std::{Storage};

use crate::{contract::exec::ExecutionStatus, error::ContractError, msg::FcrossTx, state::{RepresentativeUnit, NUM_LARGE_ENOUGH, ORIGINAL_VALUE, STATES}};

pub fn credit_balance(store: &mut dyn Storage, amount: i64, tx: &FcrossTx) -> Result<ExecutionStatus, ContractError>{
    let mut versions = STATES.may_load(store, tx.updating_state)?.unwrap_or(vec![RepresentativeUnit{
        tx_id: 0,
        voted: true,
        operation: crate::msg::Operation::IntentionalFailure {},
        original_scope: (ORIGINAL_VALUE, ORIGINAL_VALUE),
        updated_scope: None,
        committed: false
    }]);
    let old_version = &versions[versions.len()-1];
    let old_scope = derive_scope(&old_version);
    let (new_l, new_u) = (old_scope.0+amount, old_scope.1+amount);
    versions.push(RepresentativeUnit{
        tx_id: tx.tx_id,
        voted: true,
        operation: tx.operation.clone(),
        original_scope: old_scope,
        updated_scope: Some((new_l, new_u)),
        committed: false,
    });
    STATES.save(store, tx.updating_state, &versions)?;
    
    Ok(ExecutionStatus::Success)
}

pub fn debit_balance(store: &mut dyn Storage, amount: i64, tx: &FcrossTx) -> Result<ExecutionStatus, ContractError>{
    let mut versions = STATES.may_load(store, tx.updating_state)?.unwrap_or(vec![RepresentativeUnit{
        tx_id: 0,
        voted: true,
        operation: crate::msg::Operation::IntentionalFailure {},
        original_scope: (ORIGINAL_VALUE, ORIGINAL_VALUE),
        updated_scope: None,
        committed: false
    }]);
    let old_version = &versions[versions.len()-1];
    let old_scope = derive_scope(&old_version);
    let (new_l, new_u) = (old_scope.0-amount, old_scope.1-amount);
    let status = match (new_l>=0, new_u>=0) {
        (true, true) => {ExecutionStatus::Success},
        (false, true) => {ExecutionStatus::Uncertainty},
        (false, false) => {ExecutionStatus::Failure},
        (true, false) => {
            return Err(ContractError::Unexpected())
        },
    };
    versions.push(RepresentativeUnit{
        tx_id: tx.tx_id,
        voted: match status {
            ExecutionStatus::Success|ExecutionStatus::Failure => {true},
            ExecutionStatus::Uncertainty => {false},
        },
        operation: tx.operation.clone(),
        original_scope: old_scope,
        updated_scope: Some((new_l, new_u)),
        committed: false,
    });
    STATES.save(store, tx.updating_state, &versions)?;

    Ok(status)
}

pub fn intentional_failure(store: &mut dyn Storage, tx: &FcrossTx) -> Result<ExecutionStatus, ContractError>{
    let mut versions = STATES.may_load(store, tx.updating_state)?.unwrap_or(vec![RepresentativeUnit{
        tx_id: 0,
        voted: true,
        operation: crate::msg::Operation::IntentionalFailure {},
        original_scope: (ORIGINAL_VALUE, ORIGINAL_VALUE),
        updated_scope: None,
        committed: false
    }]);
    let old_version = &versions[versions.len()-1];
    let old_scope = derive_scope(&old_version);
    let (new_l, new_u) = (old_scope.0-NUM_LARGE_ENOUGH, old_scope.1-NUM_LARGE_ENOUGH);
    versions.push(RepresentativeUnit{
        tx_id: tx.tx_id,
        voted: true,
        operation: tx.operation.clone(),
        original_scope: old_scope,
        updated_scope: Some((new_l, new_u)),
        committed: false,
    });
    STATES.save(store, tx.updating_state, &versions)?;
    
    Ok(ExecutionStatus::Failure)
}

// returns >=0
pub fn derive_scope(ru: &RepresentativeUnit) -> (i64, i64){
    match ru.updated_scope {
        None => { ru.original_scope },
        Some((l,u)) => {
            if u<0 {
                ru.original_scope
            } else {
                (l.min(ru.original_scope.0).max(0), u.max(ru.original_scope.1))
            }
        },
    }
}

