use serde::{Deserialize, Serialize};

use crate::adapter::{NetworkAdapter, Policy};
use crate::config::Config;
use crate::error::Result;
use crate::mode::Mode;

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum EngineState {
    #[default]
    Stopped,
    Running {
        profile: String,
        mode: Mode,
        /// Where the local proxy listens, when the adapter runs one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        proxy: Option<String>,
    },
}

/// Engine lifecycle. Owns the adapter and guarantees that a failed change
/// never leaves a half-applied policy behind.
#[derive(Debug)]
pub struct Engine<A> {
    adapter: A,
    state: EngineState,
    policy: Option<Policy>,
}

impl<A: NetworkAdapter> Engine<A> {
    pub fn new(adapter: A) -> Self {
        Engine {
            adapter,
            state: EngineState::Stopped,
            policy: None,
        }
    }

    pub fn state(&self) -> &EngineState {
        &self.state
    }

    pub fn adapter(&self) -> &A {
        &self.adapter
    }

    pub fn adapter_mut(&mut self) -> &mut A {
        &mut self.adapter
    }

    /// Starts the engine with `profile`, or the config's active profile.
    /// Calling this while running switches profiles.
    ///
    /// If the adapter rejects the new policy, the engine keeps what it had:
    /// the previous policy when it was running, direct connections otherwise.
    pub fn start(&mut self, config: &Config, profile: Option<&str>) -> Result<&EngineState> {
        config.validate()?;
        let name = profile.unwrap_or(&config.active_profile);
        let policy = Policy::new(config, config.profile(name)?);

        // Direct mode means the adapter must not process anything.
        let applied = if policy.mode == Mode::Direct {
            self.adapter.clear()
        } else {
            self.adapter.apply(&policy)
        };
        if let Err(error) = applied {
            if self.policy.is_none() {
                // Best effort: the original error is the one worth reporting.
                let _ = self.adapter.clear();
            }
            return Err(error);
        }

        self.state = EngineState::Running {
            profile: name.to_owned(),
            mode: policy.mode,
            proxy: self.adapter.listening().map(|address| address.to_string()),
        };
        self.policy = Some(policy);
        Ok(&self.state)
    }

    /// Stops the engine and returns the system to direct connections.
    /// Stopping a stopped engine is not an error.
    pub fn stop(&mut self) -> Result<&EngineState> {
        self.adapter.clear()?;
        self.state = EngineState::Stopped;
        self.policy = None;
        Ok(&self.state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::SimulatedAdapter;
    use crate::error::Error;

    fn config() -> Config {
        Config::parse(
            r#"
schema_version = 1
active_profile = "default"

[profiles.default]

[profiles.everything]
mode = "global"

[profiles.chat]
mode = "application"

[[profiles.chat.apps]]
name = "Discord"
executable = "/Applications/Discord.app"

[[profiles.chat.apps]]
name = "Paused"
executable = "/Applications/Paused.app"
enabled = false
"#,
        )
        .unwrap()
    }

    fn engine() -> Engine<SimulatedAdapter> {
        Engine::new(SimulatedAdapter::new())
    }

    #[test]
    fn starts_stopped() {
        assert_eq!(engine().state(), &EngineState::Stopped);
    }

    #[test]
    fn direct_profile_runs_without_touching_traffic() {
        let mut engine = engine();
        engine.start(&config(), None).unwrap();
        assert_eq!(
            engine.state(),
            &EngineState::Running {
                profile: "default".into(),
                mode: Mode::Direct,
                proxy: None,
            }
        );
        assert!(engine.adapter().applied().is_none());
    }

    #[test]
    fn application_profile_applies_only_enabled_apps() {
        let mut engine = engine();
        engine.start(&config(), Some("chat")).unwrap();
        let policy = engine.adapter().applied().unwrap();
        assert_eq!(policy.mode, Mode::Application);
        let names: Vec<_> = policy.apps.iter().map(|app| app.name.as_str()).collect();
        assert_eq!(names, ["Discord"]);
    }

    #[test]
    fn stop_clears_the_adapter() {
        let mut engine = engine();
        engine.start(&config(), Some("everything")).unwrap();
        engine.stop().unwrap();
        assert_eq!(engine.state(), &EngineState::Stopped);
        assert!(engine.adapter().applied().is_none());
        engine.stop().unwrap();
    }

    #[test]
    fn unknown_profile_changes_nothing() {
        let mut engine = engine();
        let error = engine.start(&config(), Some("nope")).unwrap_err();
        assert!(matches!(error, Error::UnknownProfile(_)));
        assert_eq!(engine.state(), &EngineState::Stopped);
    }

    #[test]
    fn failed_start_falls_back_to_direct() {
        let mut engine = engine();
        engine.adapter_mut().fail_next_apply();
        let error = engine.start(&config(), Some("everything")).unwrap_err();
        assert!(matches!(error, Error::Adapter(_)));
        assert_eq!(engine.state(), &EngineState::Stopped);
        assert!(engine.adapter().applied().is_none());
    }

    #[test]
    fn failed_switch_keeps_the_previous_policy() {
        let mut engine = engine();
        engine.start(&config(), Some("everything")).unwrap();
        engine.adapter_mut().fail_next_apply();
        engine.start(&config(), Some("chat")).unwrap_err();
        assert_eq!(
            engine.state(),
            &EngineState::Running {
                profile: "everything".into(),
                mode: Mode::Global,
                proxy: None,
            }
        );
        assert_eq!(engine.adapter().applied().unwrap().mode, Mode::Global);
    }
}
