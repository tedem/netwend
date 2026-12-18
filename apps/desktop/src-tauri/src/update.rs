//! Replaces Netwend with its latest release: downloads it from GitHub, checks
//! that it was signed with Netwend's key, and opens it in place of this one.
//! The address and the public key are in `tauri.conf.json`; a download that
//! does not carry the matching signature is never installed.

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

use crate::backend::Backend;

/// How far the download is, sent to the window as it grows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
struct Progress {
    /// 0 to 100, or `None` when the size is not known.
    percent: Option<u8>,
}

/// Installs the latest release and opens it. Comes back only on a failure;
/// until the download is whole and its signature right, nothing has changed
/// and a running route keeps running.
pub async fn install(app: AppHandle) -> Result<(), String> {
    let before_exit = app.clone();
    let update = app
        .updater_builder()
        // On Windows the installer takes over and this process ends at once,
        // without the app's own exit: put everything back before that.
        .on_before_exit(move || {
            leave_route(&before_exit);
            before_exit.cleanup_before_exit();
        })
        .build()
        .map_err(|error| error.to_string())?
        .check()
        .await
        .map_err(|error| error.to_string())?
        .ok_or("this is already the latest version")?;

    let mut received = 0;
    let mut told = None;
    let bytes = update
        .download(
            |chunk, total| {
                received += chunk as u64;
                let percent = percent(received, total);
                if told != Some(percent) {
                    told = Some(percent);
                    let _ = app.emit("update-progress", Progress { percent });
                }
            },
            || {},
        )
        .await
        .map_err(|error| error.to_string())?;

    // Putting the app in place and stopping a route both wait.
    let installing = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        update.install(bytes).map_err(|error| error.to_string())?;
        // Reached on macOS only: the new app is in place, so the route can go.
        leave_route(&installing);
        Ok::<(), String>(())
    })
    .await
    .map_err(|error| error.to_string())??;
    app.restart()
}

/// Stops a running route, and opens the apps that went through it again
/// without it: they could not connect once this process is gone.
fn leave_route(app: &AppHandle) {
    let backend = app.state::<Backend>();
    let _ = backend.stop();
    backend.restart_apps_directly();
}

fn percent(received: u64, total: Option<u64>) -> Option<u8> {
    let total = total.filter(|total| *total > 0)?;
    u8::try_from((received.saturating_mul(100) / total).min(100)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_needs_a_size_and_stays_within_a_hundred() {
        assert_eq!(percent(50, Some(200)), Some(25));
        assert_eq!(percent(300, Some(200)), Some(100));
        assert_eq!(percent(50, None), None);
        assert_eq!(percent(50, Some(0)), None);
    }
}
