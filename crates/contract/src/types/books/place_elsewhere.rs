use serde::{Deserialize, Serialize};

use crate::wire::Wire;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Wire)]
pub struct PlaceElsewhere {
    pub href: String,
    #[wire(minimum = 0)]
    pub offset: i64,
}
