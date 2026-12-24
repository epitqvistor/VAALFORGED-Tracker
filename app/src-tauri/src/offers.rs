//! Asks GGG what was traded on the Currency Exchange, and poe.ninja what items cost that it does not trade. Only the hour and
//! the league's name leave the computer.

use crate::Shared;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tracker_core::exchange;
use tracker_core::market::Market;

const LOOK: Duration = Duration::from_secs(60);
/// After the site could not be reached.
const WAIT: Duration = Duration::from_secs(15 * 60);
/// Between two pages, for the site's sake.
const PAUSE: Duration = Duration::from_millis(400);
const LARGEST: u64 = 32 * 1024 * 1024;
const MINUTE: i64 = 60_000;
/// How long after its end an hour is published.
const PUBLISHED: i64 = 5 * MINUTE;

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

/// What GGG published for an hour; `None` when it has nothing there.
fn hour(agent: &ureq::Agent, url: &str) -> Result<Option<Vec<u8>>, String> {
    match page(agent, url) {
        Ok(answer) => Ok(Some(answer)),
        Err(ureq::Error::StatusCode(403 | 404 | 410)) => Ok(None),
        Err(ureq::Error::StatusCode(429)) => Err("it is asked too often, the program tries again later".into()),
        Err(ureq::Error::StatusCode(code)) => Err(format!("it answered with error {code}")),
        Err(e) => Err(format!("it could not be reached ({e})")),
    }
}

/// When to ask again: by the clock, as the computer may sleep in between.
fn next_look(now: i64, asked: &Result<bool, String>) -> i64 {
    match asked {
        Ok(true) => now - now % (60 * MINUTE) + 60 * MINUTE + PUBLISHED,
        Ok(false) => now + 5 * MINUTE,
        Err(_) => now + 15 * MINUTE,
    }
}

/// Runs for as long as the program does and keeps the Currency Exchange's prices up to date.
pub fn keep_exchange(app: &AppHandle) {
    let agent = agent();
    let mut next = 0;
    loop {
        if crate::now() >= next && app.state::<Shared>().desk().folder().is_some() {
            let (dir, out) = app.state::<Shared>().desk().exchange_files();
            let asked = exchange::renew(&dir, &out, crate::now(), |url| hour(&agent, url));
            next = next_look(crate::now(), &asked);
            if let Err(e) = &asked {
                eprintln!("exchange: {e}");
            }
            app.state::<Shared>().desk().no_new_prices = asked.err();
        }
        std::thread::sleep(Duration::from_secs(5));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_soon_after_the_hour_and_waits_after_a_failure() {
        let now = 100 * 60 * MINUTE + 20 * MINUTE;
        assert_eq!(next_look(now, &Ok(true)), 101 * 60 * MINUTE + 5 * MINUTE);
        assert_eq!(next_look(now, &Ok(false)), now + 5 * MINUTE);
        assert_eq!(next_look(now, &Err("x".into())), now + 15 * MINUTE);
    }

    /// Goes online: `cargo test -p vaalforged-tracker -- --ignored the_exchange`. Stops after a few hours of the week.
    #[test]
    #[ignore]
    fn the_exchange_still_answers_as_expected() {
        let agent = agent();
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("exchange.json");
        let mut left = 6;
        let asked = exchange::renew(&dir.path().join("exchange"), &out, crate::now(), |url| {
            left -= 1;
            if left < 0 { Err("enough".into()) } else { hour(&agent, url) }
        });
        assert_eq!(asked, Err("enough".into()));
        let mut prices = tracker_core::prices::Prices::new("Z:/nowhere".into()).with_own(out);
        assert!(prices.refresh());
        assert!(prices.divine(tracker_core::events::PriceTable::Standard, crate::now()).unwrap() > 10.0);
    }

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
