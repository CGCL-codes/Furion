
// in charge of update noting
pub fn credit_balance(old_value: i64, amount: i64) -> Option<i64>{
    Some(old_value+amount)
}

pub fn debit_balance(old_value: i64, amount: i64) -> Option<i64>{
    match old_value>=amount {
        true => {Some(old_value-amount)},
        false => {None},
    }
}

pub fn intentional_failure(_old_value: i64) -> Option<i64>{
    None
}

// pub fn derive_latest_value(store: &mut dyn Storage, addr: u32) -> Result<i64, ContractError> {
//     let values = STATES.may_load(store, addr)?.unwrap_or(vec![(0, ORIGINAL_VALUE)]);
//     return Ok(values[values.len()-1].1)
// }

