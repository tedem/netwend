use std::net::SocketAddr;

use crate::config::{AppRule, Config, Profile, Route};
use crate::error::{Error, Result};
use crate::mode::Mode;
use crate::strategy::Strategy;
use crate::tunnel::Exit;

/// What the engine asks a platform adapter to enforce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    pub mode: Mode,
    /// Enabled apps only. Empty unless the mode is application.
    pub apps: Vec<AppRule>,
    pub strategy: Strategy,
    /// Where an adapter that works as a local proxy should listen.
    pub proxy_listen: SocketAddr,
    /// Use Cloudflare WARP instead of Netwend's proxy: for the whole computer
    /// in global mode, as a local proxy for the listed apps in application
    /// mode.
    pub warp: bool,
    /// Use Netwend Tunnel: for the whole computer, through its proxy
    /// settings, in global mode, and for the listed apps in application mode.
    /// Tor runs the same way, with [`Exit::Tor`].
    pub tunnel: bool,
    /// Point this computer's proxy settings at Netwend's own proxy.
    pub system: bool,
    /// Where Netwend Tunnel goes out: the user's choice, or Tor for a Tor
    /// profile, whatever that choice is. Anything but WARP also carries the
    /// chosen apps of a WARP profile, in place of WARP.
    pub exit: Exit,
}

impl Policy {
    pub fn new(config: &Config, profile: &Profile) -> Self {
        let apps = if profile.mode == Mode::Application {
            profile
                .apps
                .iter()
                .filter(|app| app.enabled)
                .cloned()
                .collect()
        } else {
            Vec::new()
        };
        Policy {
            mode: profile.mode,
            apps,
            strategy: profile.strategy,
            proxy_listen: config.proxy.listen,
            warp: profile.route == Route::Warp,
            tunnel: matches!(profile.route, Route::Tunnel | Route::Tor),
            system: profile.route == Route::NoTunnel,
            exit: if profile.route == Route::Tor {
                Exit::Tor
            } else {
                config.tunnel.exit()
            },
        }
    }
}

/// The layer that actually handles traffic: today the local proxy of
/// [`crate::proxy`], on every system. The engine only talks to this trait.
pub trait NetworkAdapter {
    fn name(&self) -> &'static str;

    /// Starts enforcing `policy`, replacing any previous one. On error the
    /// adapter must be left as it was before the call.
    fn apply(&mut self, policy: &Policy) -> Result<()>;

    /// Stops processing traffic entirely, returning the system to direct
    /// connections.
    fn clear(&mut self) -> Result<()>;

    /// The local address apps should use as their proxy, for adapters that
    /// work as one.
    fn listening(&self) -> Option<SocketAddr> {
        None
    }
}

/// An adapter that records what it was asked to do and touches nothing. Used
/// until the platform adapters exist, and in tests.
#[derive(Debug, Default)]
pub struct SimulatedAdapter {
    applied: Option<Policy>,
    fail_next_apply: bool,
}

impl SimulatedAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn applied(&self) -> Option<&Policy> {
        self.applied.as_ref()
    }

    /// Makes the next `apply` call fail, to exercise fallback paths.
    pub fn fail_next_apply(&mut self) {
        self.fail_next_apply = true;
    }
}

impl NetworkAdapter for SimulatedAdapter {
    fn name(&self) -> &'static str {
        "simulated"
    }

    fn apply(&mut self, policy: &Policy) -> Result<()> {
        if std::mem::take(&mut self.fail_next_apply) {
            return Err(Error::Adapter("simulated failure".into()));
        }
        self.applied = Some(policy.clone());
        Ok(())
    }

    fn clear(&mut self) -> Result<()> {
        self.applied = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{tor_profile, tunnel_profile};
    use crate::tunnel::Provider;

    /// A Tor profile must never go out another way, such as the WireGuard
    /// server chosen for Netwend Tunnel.
    #[test]
    fn a_tor_profile_takes_tor_whatever_the_tunnel_is_set_to() {
        let mut config = Config::default();
        for provider in [Provider::Warp, Provider::Wireguard] {
            config.tunnel.provider = provider;
            let policy = Policy::new(&config, &tor_profile());
            assert!(policy.tunnel && !policy.warp && !policy.system);
            assert_eq!(policy.exit, Exit::Tor);
            assert_ne!(Policy::new(&config, &tunnel_profile()).exit, Exit::Tor);
        }
    }
}
