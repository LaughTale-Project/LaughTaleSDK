//! LTSDK-2.0: thin OPPW4 contract layer over `RustTS`.
//!
//! The crate intentionally keeps runtime code small. The value lives in named
//! OPPW4 contracts, their TypeScript schemas, and a tiny data surface that lets
//! those contracts be exercised before the real game adapters arrive.

pub mod active_character;
pub mod contracts;
pub mod data;
pub mod diagnostics;
pub mod dialogue;
pub mod discovery;
pub mod ffi;
pub mod fps;
pub mod fx;
pub mod game;
pub mod koby;
pub mod legacy;
pub mod limits;
pub mod linkdata;
pub mod manifest;
pub mod mission;
pub mod nightly;
pub mod overlay;
pub mod rank;
pub mod rdb;
pub mod result;
pub mod rewards;
pub mod runtime;

pub use contracts::register_ltsdk_contracts;
pub use runtime::{LtsdkRuntime, LtsdkRuntimeOptions};
