//! Newer versions of the program, from the releases on GitHub. Only an installer signed with the publisher's key is run, and
//! only after a click.

use serde::Serialize;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

/// The version the last check found.
#[derive(Default)]
pub struct Found(Mutex<Option<Update>>);

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct News {
    version: String,
    /// What changed, one entry per line.
    notes: String,
}

fn tell(e: &Error) -> String {
    match e {
        Error::ReleaseNotFound => "GitHub has no published version, or could not be read. Try again later.".into(),
        Error::Reqwest(_) | Error::Network(_) => "GitHub could not be reached. Check your connection and try again.".into(),
        Error::Minisign(_) | Error::Base64(_) | Error::SignatureUtf8(_) => {
            "The download is not signed by Vaalytics, so it was not installed.".into()
        }
        other => format!("The update did not work: {other}"),
    }
}

/// `None` when this is the newest version.
#[tauri::command]
pub async fn check_update(app: AppHandle, found: State<'_, Found>) -> Result<Option<News>, String> {
    let leaving = app.clone();
    let updater = app.updater_builder().timeout(Duration::from_secs(30)).on_before_exit(move || leave(&leaving)).build();
    let update = match updater {
        Ok(updater) => updater.check().await,
        Err(e) => Err(e),
    }
    .map_err(|e| tell(&e))?;
    let news = update.as_ref().map(|u| News { version: u.version.clone(), notes: u.body.clone().unwrap_or_default() });
    *found.0.lock().unwrap_or_else(PoisonError::into_inner) = update;
    Ok(news)
}

/// Downloads what `check_update` found and hands over to its installer, which starts the new version. Comes back only when
/// something went wrong.
#[tauri::command]
pub async fn install_update(app: AppHandle, found: State<'_, Found>) -> Result<(), String> {
    let update = found.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let update = update.ok_or("Check for updates first.")?;
    let mut got = 0;
    let mut told = None;
    let progress = |piece: usize, all: Option<u64>| {
        got += piece as u64;
        let percent = all.filter(|&all| all > 0).map(|all| (got * 100 / all).min(100));
        if percent != told {
            told = percent;
            let _ = app.emit_to("main", "update-progress", percent);
        }
    };
    // Checks the signature, too.
    let installer = update.download(progress, || ()).await.map_err(|e| tell(&e))?;
    update.install(installer).map_err(|e| tell(&e))
}

/// The program ends without closing its window.
fn leave(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        crate::remember_place(&window);
    }
    app.cleanup_before_exit();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_configured_key_and_address_are_usable() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        let updater = &config["plugins"]["updater"];
        assert!(
            updater["endpoints"][0].as_str().unwrap().starts_with("https://github.com/epitqvistor/VAALFORGED-Tracker/releases/")
        );
        assert!(updater["pubkey"].as_str().unwrap().len() > 100);
        assert!(updater.get("dangerousInsecureTransportProtocol").is_none());
    }

    #[test]
    fn a_wrong_signature_is_said_plainly() {
        assert!(tell(&Error::SignatureUtf8("x".into())).contains("not signed by Vaalytics"));
        assert!(tell(&Error::ReleaseNotFound).contains("no published version"));
    }
}
