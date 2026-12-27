//! Lets the window end a network test that is still running: the route
//! trace and the load test take up to half a minute.
//!
//! Each run has a mark of its own, so a run that begins while another of
//! its kind is still ending starts unmarked, and takes nothing from the
//! other: That one stays canceled.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::Deserialize;

/// The tests that can be canceled, as the window names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Route,
    Load,
}

/// The runs in progress, by kind.
#[derive(Default)]
pub struct Runs {
    route: Mutex<Vec<Arc<AtomicBool>>>,
    load: Mutex<Vec<Arc<AtomicBool>>>,
}

impl Runs {
    fn of(&self, kind: Kind) -> MutexGuard<'_, Vec<Arc<AtomicBool>>> {
        let runs = match kind {
            Kind::Route => &self.route,
            Kind::Load => &self.load,
        };
        runs.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// A run of `kind` begins, not canceled. It counts as running until
    /// what comes back is let go of.
    pub fn begin(&self, kind: Kind) -> Run<'_> {
        let canceled = Arc::new(AtomicBool::new(false));
        self.of(kind).push(Arc::clone(&canceled));
        Run {
            runs: self,
            kind,
            canceled,
        }
    }

    /// Cancels every run of `kind` in progress. One that begins afterwards
    /// isn't touched.
    pub fn cancel(&self, kind: Kind) {
        for canceled in self.of(kind).iter() {
            canceled.store(true, Ordering::SeqCst);
        }
    }
}

/// A run in progress.
pub struct Run<'a> {
    runs: &'a Runs,
    kind: Kind,
    canceled: Arc<AtomicBool>,
}

impl Run<'_> {
    /// Set once the run was canceled; the test looks at it as it goes.
    pub fn canceled(&self) -> &AtomicBool {
        &self.canceled
    }
}

impl Drop for Run<'_> {
    fn drop(&mut self) {
        self.runs
            .of(self.kind)
            .retain(|canceled| !Arc::ptr_eq(canceled, &self.canceled));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn canceled(run: &Run<'_>) -> bool {
        run.canceled().load(Ordering::SeqCst)
    }

    #[test]
    fn a_cancel_ends_the_runs_of_its_kind_only() {
        let runs = Runs::default();
        let route = runs.begin(Kind::Route);
        let load = runs.begin(Kind::Load);
        runs.cancel(Kind::Route);
        assert!(canceled(&route));
        assert!(!canceled(&load));
    }

    #[test]
    fn a_new_run_starts_clean_and_leaves_the_first_one_canceled() {
        let runs = Runs::default();
        let first = runs.begin(Kind::Load);
        runs.cancel(Kind::Load);
        // Started again before the first has noticed.
        let second = runs.begin(Kind::Load);
        assert!(canceled(&first));
        assert!(!canceled(&second));

        // The first ends; a cancel now reaches the second alone.
        drop(first);
        assert_eq!(runs.of(Kind::Load).len(), 1);
        runs.cancel(Kind::Load);
        assert!(canceled(&second));
        drop(second);
        assert!(runs.of(Kind::Load).is_empty());
        // With nothing running, a cancel does nothing, and marks nothing
        // for later.
        runs.cancel(Kind::Load);
        assert!(!canceled(&runs.begin(Kind::Load)));
    }

    #[test]
    fn the_window_names_the_kinds_in_lowercase() {
        assert_eq!(
            serde_json::from_str::<Kind>(r#""route""#).unwrap(),
            Kind::Route
        );
        assert_eq!(
            serde_json::from_str::<Kind>(r#""load""#).unwrap(),
            Kind::Load
        );
        assert!(serde_json::from_str::<Kind>(r#""other""#).is_err());
    }
}
