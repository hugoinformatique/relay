//! Terminaux persistants. Les programmes vivent dans tmux ; l'agent ne fait que les relayer.

pub mod control;
pub mod filter;
pub mod hub;
pub mod ring;
pub mod server;
pub mod snapshot;
