use cosmwasm_std::{Storage};

use crate::{error::ContractError, state::{ORIGINAL_VALUE, STATES}};

// in charge of update noting
pub fn credit_balance(store: &mut dyn Storage, addr: u32, amount: i64) -> Result<Option<i64>, ContractError>{
    let old_value = STATES.may_load(store, addr)?.unwrap_or(ORIGINAL_VALUE);
    let new_value = old_value+amount;
    Ok(Some(new_value))
}

pub fn debit_balance(store: &mut dyn Storage, addr: u32, amount: i64) -> Result<Option<i64>, ContractError>{
    let old_value = STATES.may_load(store, addr)?.unwrap_or(ORIGINAL_VALUE);
    match old_value>=amount {
        true => { Ok(Some(old_value-amount)) },
        false => { Ok(None) },
    }
}

pub fn intentional_failure(store: &mut dyn Storage, addr: u32) -> Result<Option<i64>, ContractError>{
    let _old_value = STATES.may_load(store, addr)?.unwrap_or(ORIGINAL_VALUE);
    Ok(None)
}

