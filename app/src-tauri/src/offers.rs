//! Asks poe.ninja what items cost that the Currency Exchange does not trade. Only the league's name leaves the computer.

use crate::Shared;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tracker_core::market::Market;

const LOOK: Duration = Duration::from_secs(60);
/// After the site could not be reached.
const WAIT: Duration = Duration::from_secs(15 * 60);
/// Between two pages, for the site's sake.
const PAUSE: Duration = Duration::from_millis(400);
const LARGEST: u64 = 32 * 1024 * 1024;

pub fn agent() -> ureq::Agent {
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).root_certs(RootCerts::PlatformVerifier).build();
    ureq::Agent::config_builder().https_only(true).timeout_global(Some(Duration::from_secs(30))).tls_config(tls).build().into()
}

pub fn page(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, ureq::Error> {
    std::thread::sleep(PAUSE);
    agent.get(url).call()?.body_mut().with_config().limit(LARGEST).read_to_vec()
}

/// Runs for as long as the program does. The engine sees the new file by itself.
pub fn keep(app: &AppHandle) {
    let agent = agent();
    loop {
        let (file, leagues) = app.state::<Shared>().desk().offers_wanted();
        let mut wait = LOOK;
        if !leagues.is_empty() {
            let mut market = Market::read(&file).unwrap_or_default();
            let before = market.clone();
            let asked = market.renew(&leagues, crate::now(), |url| page(&agent, url));
            // What came before a failure is kept.
            if market != before
                && let Err(e) = market.write(&file)
            {
                eprintln!("offers: {e}");
                wait = WAIT;
            }
            if let Err(e) = asked {
                eprintln!("offers: {e}");
                wait = WAIT;
            }
        }
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Goes online: `cargo test -p vaalforged-tracker -- --ignored the_site`
    #[test]
    #[ignore]
    fn the_site_still_answers_as_expected() {
        let agent = agent();
        let mut market = Market::default();
        assert!(market.renew(&["Standard".into()], crate::now(), |url| page(&agent, url)).unwrap());
        assert!(market.leagues["Standard"].uniques.len() > 500, "{}", market.leagues["Standard"].uniques.len());
        assert!(market.last.find("Obscured Delirium Orb", false).is_some());
        if let Some(file) = std::env::var_os("TRACKER_MARKET_OUT") {
            market.renew(&["Allflame".into()], crate::now(), |url| page(&agent, url)).unwrap();
            market.write(file.as_ref()).unwrap();
        }
    }
}
