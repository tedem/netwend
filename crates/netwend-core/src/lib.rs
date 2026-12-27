//! Netwend core: the engine shared by the CLI and the desktop app.
//!
//! Traffic handling lives behind [`adapter::NetworkAdapter`]. The one real
//! adapter so far is [`proxy::ProxyAdapter`], a local proxy; the platform
//! adapters that work below the app level come later.

pub mod adapter;
mod admin;
pub mod cache;
pub mod config;
pub mod diag;
pub mod dns;
pub mod dns_settings;
pub mod encrypted_dns;
pub mod engine;
pub mod error;
pub mod files;
pub mod loaded;
pub mod mode;
pub mod net;
pub mod netinfo;
mod netservice;
pub mod process;
pub mod proxy;
pub mod relay;
pub mod store;
pub mod strategy;
pub mod system_proxy;
pub mod trace;
pub mod tunnel;
pub mod warp;
pub mod warp_builtin;

pub use adapter::{NetworkAdapter, Policy, SimulatedAdapter};
pub use config::{AppRule, Config, Profile, ProxySettings, Route, SCHEMA_VERSION};
pub use engine::{Engine, EngineState};
pub use error::{Error, Result};
pub use mode::Mode;
pub use proxy::ProxyAdapter;
pub use strategy::Strategy;
