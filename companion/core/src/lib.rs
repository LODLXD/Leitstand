//! Core of the Leitstand Mac app: everything that decides something, without
//! touching the device, the window or the clock. The app feeds it events and
//! the current time and carries out what it returns (docs/COMPANION.md).

pub mod approval;
pub mod assist;
pub mod changelog;
pub mod claude_hooks;
pub mod colors;
pub mod controller;
pub mod engine;
pub mod pairing;
pub mod project_manager;
pub mod protocol;
pub mod store;
pub mod time;
