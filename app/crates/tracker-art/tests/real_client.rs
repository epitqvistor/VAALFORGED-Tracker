//! Against an installed game: `TRACKER_LOCALEXILE=D:/LocalExile-src cargo test -- --include-ignored`.
use std::path::PathBuf;
use tracker_art::{Bundles, decode_dds};

fn client() -> Bundles {
    let root = PathBuf::from(std::env::var("TRACKER_LOCALEXILE").expect("set TRACKER_LOCALEXILE"));
    Bundles::open(&root.join("Client")).unwrap()
}

#[test]
#[ignore = "needs the game client"]
fn reads_the_real_client() {
    let b = client();
    let size = |path: &str| {
        let img = decode_dds(&b.read(path).unwrap().unwrap_or_else(|| panic!("{path} is missing"))).unwrap();
        assert!(img.pixels().any(|p| p.0[3] > 0 && p.0[..3] != [0, 0, 0]), "{path} is empty");
        img.dimensions()
    };
    assert_eq!(size("Art/2DItems/Currency/CurrencyModValues.dds"), (80, 80));
    assert_eq!(size("Art/Textures/Interface/LoadingImages/Maps.dds"), (2844, 1600));
    assert!(!b.read("Art/2DArt/Fonts/Fontin-Regular.ttf").unwrap().unwrap().is_empty());
    assert_eq!(b.read("Art/UIImages1.txt").unwrap().unwrap()[..4], *b"\"\0A\0"); // UTF-16LE, no byte order mark
    assert!(b.read("Art/Nope.dds").unwrap().is_none());
}

#[test]
#[ignore = "needs the game client"]
fn every_piece_of_the_window_exists() {
    let dir = tempfile::tempdir().unwrap();
    let root = PathBuf::from(std::env::var("TRACKER_LOCALEXILE").expect("set TRACKER_LOCALEXILE"));
    let cache = tracker_art::ArtCache::new(&root.join("Client"), dir.path());
    let out = std::env::var("TRACKER_PIECES").ok().map(PathBuf::from);
    let mut expect = vec![("font/regular".to_string(), None), ("font/smallcaps".to_string(), None)];
    expect.push(("card/Acclimatisation".into(), Some((390, 280))));
    for (name, size) in [("normal", 72), ("magic", 72), ("rare", 76), ("boss", 76), ("skull", 78)] {
        expect.push((format!("monster/{name}"), Some((size, size))));
    }
    for theme in tracker_art::Theme::ALL.map(tracker_art::Theme::name) {
        expect.push((format!("painting/{theme}"), Some((1800, 709))));
        for (piece, size) in [
            ("corner-tl", (550, 550)),
            ("corner-tr", (550, 550)),
            ("side-l", (56, 250)),
            ("side-r", (56, 250)),
            ("top", (250, 40)),
            ("jewel", (482, 131)),
            ("crest-top", (796, 64)),
            ("crest-bottom", (496, 36)),
            ("plate", (638, 108)),
        ] {
            expect.push((format!("ui/{theme}/{piece}"), Some(size)));
        }
    }
    for (key, size) in expect {
        let (bytes, mime) = cache.get(&key).unwrap_or_else(|| panic!("{key} is missing"));
        match size {
            None => assert_eq!(mime, "font/ttf"),
            Some(size) => {
                let img = image::load_from_memory(&bytes).unwrap();
                assert_eq!((img.width(), img.height()), size, "{key}");
                if let Some(out) = &out {
                    img.save(out.join(key.replace('/', "_") + ".png")).unwrap();
                }
            }
        }
    }
}
