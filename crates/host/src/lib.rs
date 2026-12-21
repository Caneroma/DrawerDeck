//! Core host functionality for Deck: identity, pairing, device storage, QR payloads, usage, and telemetry.

pub mod config;
pub mod devices;
pub mod discovery;
pub mod error;
pub mod health;
pub mod identity;
pub mod input;
pub mod layout;
pub mod macros;
pub mod media;
pub mod pairing;
pub mod power;
pub mod qr;
pub mod router;
pub mod server;
pub mod system;
pub mod update;
pub mod usage;
pub mod watchers;
pub mod web;
