//! Reads pictures and fonts from the player's own game client. Nothing here is shipped with the program.

mod bundles;
mod cache;
mod dds;
mod frame;
mod sprites;

pub use bundles::{Bundles, path_hash};
pub use cache::{ArtCache, Outline};
pub use dds::decode_dds;
pub use frame::{Theme, recolour};
pub use sprites::{Sprite, SpriteList};

#[derive(Debug, thiserror::Error)]
pub enum ArtError {
    #[error("cannot read {path}: {source}")]
    Io { path: String, source: std::io::Error },
    #[error("damaged game file: {0}")]
    Damaged(String),
}
