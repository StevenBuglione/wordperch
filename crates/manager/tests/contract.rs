#![cfg(test)]

use workspace_hack as _;

mod common;

use common::Home;
use wordperch_manager_api::manager_contract;

manager_contract!(Home::new().manager());
