//! Talks to a Cherry Xtrfy M68 Pro connected by cable. See `docs/protocol.md`.

pub mod backup;
pub mod mouse;
pub mod protocol;
pub mod rate;
pub mod remap;
pub mod store;
pub mod update;

#[cfg(windows)]
pub mod hid;
#[cfg(all(windows, feature = "gui"))]
pub mod apps;
#[cfg(all(windows, feature = "gui"))]
pub mod hook;
