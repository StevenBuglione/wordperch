//! Wire types first used by the `loans` routes.

#![allow(
    unused_imports,
    clippy::wildcard_imports,
    reason = "each area uses the types of the others"
)]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::*;
use crate::wire::Wire;

/// A loan as the borrower sees it (#100).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Wire)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BorrowedLoan {
    #[wire(min_length = 36, max_length = 36)]
    pub id: String,
    /// The lender's name
    pub lender: String,
    /// When the loan ends, in epoch seconds
    #[wire(format = "int64")]
    pub due_at: i64,
    /// A loan renews once, for 21 more days
    pub can_renew: bool,
}
