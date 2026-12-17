//! Pictures ready for the window, kept on disk so the game's files are read once.

use crate::bundles::{Bundles, path_hash};
use crate::frame::{Theme, monster, painting, picture, piece, stacked};
use crate::sprites::SpriteList;
use std::collections::HashSet;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Raised when the same game files give other pictures than before.
const VERSION: u32 = 2;

/// Where the pictures of items lie that the game puts together from layers.
const LAYERED: [&str; 2] = ["Art/2DItems/Gems/", "Art/2DItems/Flasks/"];

pub struct ArtCache {
    client: PathBuf,
    dir: PathBuf,
    state: Mutex<State>,
}

pub struct Outline {
    pub width: u32,
    pub rows: Vec<Option<(u32, u32)>>,
}

#[derive(Default)]
struct State {
    game: Option<Game>,
    missing: HashSet<String>,
}

/// Open only while pictures are being made: the index is large.
struct Game {
    bundles: Bundles,
    sprites: Option<SpriteList>,
    cards: Option<SpriteList>,
    used: Instant,
}

impl ArtCache {
    /// `client_dir` is the folder that holds `Bundles2`. Pictures of another game version are dropped from `cache_dir`.
    pub fn new(client_dir: &Path, cache_dir: &Path) -> Self {
        let stamp_file = cache_dir.join("version.txt");
        let stamp = stamp(client_dir);
        if fs::read_to_string(&stamp_file).ok() != Some(stamp.clone()) {
            for entry in fs::read_dir(cache_dir).into_iter().flatten().flatten() {
                if entry.path().extension().is_some_and(|e| e == "webp" || e == "ttf" || e == "new") {
                    let _ = fs::remove_file(entry.path());
                }
            }
            let _ = fs::create_dir_all(cache_dir).and_then(|()| fs::write(&stamp_file, stamp));
        }
        Self { client: client_dir.into(), dir: cache_dir.into(), state: Mutex::default() }
    }

    /// The bytes and MIME type of a key such as `icon/<path in the game>`, `card/<painting>` or `ui/red/jewel`. `None` when the game has no
    /// such picture; that is remembered until the program restarts.
    pub fn get(&self, key: &str) -> Option<(Vec<u8>, &'static str)> {
        let (ending, mime) = if key.starts_with("font/") { ("ttf", "font/ttf") } else { ("webp", "image/webp") };
        let file = self.dir.join(format!("{:016x}.{ending}", path_hash(key)));
        if let Ok(bytes) = fs::read(&file) {
            return Some((bytes, mime));
        }
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.missing.contains(key) {
            return None;
        }
        if let Ok(bytes) = fs::read(&file) {
            return Some((bytes, mime)); // made while this call waited
        }
        let Some(bytes) = self.make(&mut state, key) else {
            state.missing.insert(key.into());
            return None;
        };
        // Under another name first: a half-written picture must never be found.
        let new = file.with_extension("new");
        let _ = fs::write(&new, &bytes).and_then(|()| fs::rename(&new, &file));
        Some((bytes, mime))
    }

    /// A picture's size, and for each of its rows the first and last column that is not see-through.
    pub fn outline(&self, key: &str) -> Option<Outline> {
        let img = image::load_from_memory(&self.get(key)?.0).ok()?.into_rgba8();
        let rows = img.rows().map(|row| {
            let solid: Vec<u32> = (0..).zip(row).filter(|(_, p)| p.0[3] > 16).map(|(x, _)| x).collect();
            Some((*solid.first()?, *solid.last()?))
        });
        Some(Outline { width: img.width(), rows: rows.collect() })
    }

    /// Frees the game's index when no new picture was needed for a while.
    pub fn rest(&self) {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.game.as_ref().is_some_and(|g| g.used.elapsed() > Duration::from_secs(60)) {
            state.game = None;
        }
    }

    fn make(&self, state: &mut State, key: &str) -> Option<Vec<u8>> {
        if state.game.is_none() {
            let bundles = Bundles::open(&self.client).ok()?;
            state.game = Some(Game { bundles, sprites: None, cards: None, used: Instant::now() });
        }
        let game = state.game.as_mut()?;
        game.used = Instant::now();
        let (kind, rest) = key.split_once('/')?;
        let img = match kind {
            "font" => {
                let name = match rest {
                    "regular" => "Regular",
                    "smallcaps" => "SmallCaps",
                    _ => return None,
                };
                return game.bundles.read(&format!("Art/2DArt/Fonts/Fontin-{name}.ttf")).ok()?;
            }
            "icon" | "rune" if rest.starts_with("Art/") && rest.to_lowercase().ends_with(".dds") => {
                let (front, behind) = rest.split_once('+').map_or((rest, None), |(front, behind)| (front, Some(behind)));
                let img = picture(&game.bundles, front)?;
                // A sign without what it lies on is better than nothing.
                let img = match behind.and_then(|b| picture(&game.bundles, b)) {
                    Some(mut whole) => {
                        image::imageops::overlay(&mut whole, &img, 0, 0);
                        whole
                    }
                    None => img,
                };
                if LAYERED.iter().any(|folder| rest.starts_with(folder)) { stacked(img) } else { img }
            }
            "card" => {
                if game.cards.is_none() {
                    game.cards = Some(SpriteList::parse(&game.bundles.read("Art/UIDivinationImages.txt").ok()??));
                }
                let sprite = game.cards.as_ref()?.find(&format!("Art/2DItems/Divination/Images/{rest}"))?;
                sprite.cut(&picture(&game.bundles, &sprite.sheet)?)?
            }
            "painting" => painting(&game.bundles, theme(rest)?)?,
            "ui" => {
                let (of, name) = rest.split_once('/')?;
                piece(&game.bundles, ui_images(&game.bundles, &mut game.sprites)?, theme(of)?, name)?
            }
            "monster" => monster(&game.bundles, ui_images(&game.bundles, &mut game.sprites)?, rest)?,
            _ => return None,
        };
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::WebP).ok()?;
        Some(out.into_inner())
    }
}

fn ui_images<'a>(game: &Bundles, known: &'a mut Option<SpriteList>) -> Option<&'a SpriteList> {
    if known.is_none() {
        *known = Some(SpriteList::parse(&game.read("Art/UIImages1.txt").ok()??));
    }
    known.as_ref()
}

fn theme(name: &str) -> Option<Theme> {
    match name {
        "red" => Some(Theme::Red),
        "stars" => Some(Theme::Stars),
        _ => None,
    }
}

fn stamp(client: &Path) -> String {
    let index = fs::metadata(client.join("Bundles2/_.index.bin"));
    let written = index.as_ref().ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok());
    format!("{VERSION} {} {}", index.map_or(0, |m| m.len()), written.unwrap_or_default().as_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bundles::path_hash;
    use std::fs;

    /// A client whose bundles hold just these files.
    fn client(dir: &Path, files: &[(&str, Vec<u8>)]) {
        let bundle = |data: &[u8]| {
            let mut b = vec![0u8; 60];
            b[0..4].copy_from_slice(&(data.len() as u32).to_le_bytes());
            b[36..40].copy_from_slice(&1u32.to_le_bytes());
            b[40..44].copy_from_slice(&(data.len() as u32).to_le_bytes());
            b.extend((data.len() as u32).to_le_bytes());
            b.extend(data);
            b
        };
        let mut content = Vec::new();
        let mut index = Vec::new();
        index.extend(1u32.to_le_bytes());
        index.extend(3u32.to_le_bytes());
        index.extend(b"one");
        index.extend(0u32.to_le_bytes());
        index.extend((files.len() as u32).to_le_bytes());
        for (path, bytes) in files {
            index.extend(path_hash(path).to_le_bytes());
            index.extend(0u32.to_le_bytes());
            index.extend((content.len() as u32).to_le_bytes());
            index.extend((bytes.len() as u32).to_le_bytes());
            content.extend(bytes);
        }
        fs::create_dir_all(dir.join("Bundles2")).unwrap();
        fs::write(dir.join("Bundles2/one.bundle.bin"), bundle(&content)).unwrap();
        fs::write(dir.join("Bundles2/_.index.bin"), bundle(&index)).unwrap();
    }

    fn dds(colour: [u8; 4]) -> Vec<u8> {
        use image_dds::ddsfile::{AlphaMode, D3D10ResourceDimension, Dds, DxgiFormat, NewDxgiParams};
        let mut dds = Dds::new_dxgi(NewDxgiParams {
            height: 4,
            width: 4,
            depth: None,
            format: DxgiFormat::R8G8B8A8_UNorm,
            mipmap_levels: None,
            array_layers: None,
            caps2: None,
            is_cubemap: false,
            resource_dimension: D3D10ResourceDimension::Texture2D,
            alpha_mode: AlphaMode::Straight,
        })
        .unwrap();
        dds.data = colour.repeat(16);
        let mut out = Vec::new();
        dds.write(&mut out).unwrap();
        out
    }

    fn colour(cache: &ArtCache) -> [u8; 4] {
        let (bytes, mime) = cache.get("icon/Art/2DItems/Orb.dds").unwrap();
        assert_eq!(mime, "image/webp");
        image::load_from_memory(&bytes).unwrap().to_rgba8().get_pixel(1, 1).0
    }

    #[test]
    fn pictures_are_converted_once() {
        let dir = tempfile::tempdir().unwrap();
        let (game, kept) = (dir.path().join("Client"), dir.path().join("cache"));
        client(&game, &[("Art/2DItems/Orb.dds", dds([1, 2, 3, 255]))]);
        assert_eq!(colour(&ArtCache::new(&game, &kept)), [1, 2, 3, 255]);
        fs::remove_file(game.join("Bundles2/one.bundle.bin")).unwrap();
        assert_eq!(colour(&ArtCache::new(&game, &kept)), [1, 2, 3, 255], "from the cache");
    }

    #[test]
    fn a_picture_lies_on_another() {
        let dir = tempfile::tempdir().unwrap();
        let (game, kept) = (dir.path().join("Client"), dir.path().join("cache"));
        client(&game, &[("Art/Sign.dds", dds([0; 4])), ("Art/Base.dds", dds([1, 2, 3, 255]))]);
        let cache = ArtCache::new(&game, &kept);
        let at = |key| image::load_from_memory(&cache.get(key).unwrap().0).unwrap().to_rgba8().get_pixel(1, 1).0;
        assert_eq!(at("icon/Art/Sign.dds+Art/Base.dds"), [1, 2, 3, 255]);
        assert_eq!(at("icon/Art/Sign.dds+Art/None.dds")[3], 0);
    }

    #[test]
    fn cache_is_rebuilt_when_the_client_changes() {
        let dir = tempfile::tempdir().unwrap();
        let (game, kept) = (dir.path().join("Client"), dir.path().join("cache"));
        client(&game, &[("Art/2DItems/Orb.dds", dds([1, 2, 3, 255]))]);
        colour(&ArtCache::new(&game, &kept));
        client(&game, &[("Art/2DItems/Orb.dds", dds([9, 9, 9, 255])), ("Art/New.dds", dds([0; 4]))]);
        assert_eq!(colour(&ArtCache::new(&game, &kept)), [9, 9, 9, 255]);
    }

    #[test]
    fn missing_art_is_none_and_not_retried() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("Client");
        client(&game, &[]);
        let cache = ArtCache::new(&game, &dir.path().join("cache"));
        assert!(cache.get("icon/Art/2DItems/Orb.dds").is_none());
        client(&game, &[("Art/2DItems/Orb.dds", dds([1, 2, 3, 255]))]);
        assert!(cache.get("icon/Art/2DItems/Orb.dds").is_none());
        assert!(ArtCache::new(&game, &dir.path().join("cache")).get("icon/Art/2DItems/Orb.dds").is_some());
    }

    #[test]
    fn only_known_keys_are_answered() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("Client");
        client(&game, &[("Data/secret.txt", b"x".to_vec()), ("Art/2DItems/Orb.dds", dds([1, 2, 3, 255]))]);
        let cache = ArtCache::new(&game, &dir.path().join("cache"));
        for key in [
            "",
            "icon/../../x",
            "icon/Data/secret.txt",
            "ui/red/nothing",
            "ui/pink/jewel",
            "font/bold",
            "other/Art/2DItems/Orb.dds",
        ] {
            assert!(cache.get(key).is_none(), "{key}");
        }
        assert!(cache.get("rune/Art/2DItems/Orb.dds").is_some());
    }

    #[test]
    fn a_card_is_found_by_its_name_and_cut_out_of_its_sheet() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("Client");
        let list = "\"Art/2DItems/Divination/Images/Fox\" \"Art/Sheets/3.dds\" 0 0 2 1\r\n";
        let list: Vec<u8> = list.encode_utf16().flat_map(u16::to_le_bytes).collect();
        client(&game, &[("Art/UIDivinationImages.txt", list), ("Art/Sheets/3.dds", dds([1, 2, 3, 255]))]);
        let cache = ArtCache::new(&game, &dir.path().join("cache"));
        let (bytes, _) = cache.get("card/Fox").unwrap();
        assert_eq!(image::load_from_memory(&bytes).unwrap().to_rgba8().dimensions(), (3, 2));
        assert!(cache.get("card/Wolf").is_none());
    }

    #[test]
    fn no_client_means_no_art() {
        let dir = tempfile::tempdir().unwrap();
        assert!(ArtCache::new(&dir.path().join("Client"), &dir.path().join("cache")).get("font/regular").is_none());
    }
}
