//! Shared Deck wire protocol types, generated from `protocol/deck/v1/deck.proto`.

pub const PROTOCOL_VERSION: u32 = 1;

pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/deck.v1.rs"));
}

pub use v1::*;
