use std::marker::PhantomData;

use workspace_hack as _;

pub mod account;
pub mod again;
pub mod archive;
mod called;
pub mod display;
pub mod edition;
pub mod evidence;
pub mod export;
pub mod feedback;
pub mod forget;
pub mod inbox;
mod inflate;
pub mod marks;
mod music;
pub mod position;
pub mod prepared;
mod printed;
pub mod remote;
pub mod restore;
pub mod shared;
pub mod starts;
pub mod stats;
mod text;
mod unzip;

#[derive(Debug, Clone, Copy, Default)]
pub struct Reading<L>(PhantomData<fn() -> L>);
