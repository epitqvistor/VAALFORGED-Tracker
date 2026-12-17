//! The window's frame, plates and paintings, in the colours of a theme.

use crate::bundles::Bundles;
use crate::dds::decode_dds;
use crate::sprites::SpriteList;
use image::{RgbaImage, imageops};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    Red,
    Stars,
}

/// Turns the frame's blue crystals into embers for Red; bronze and steel stay. Stars keeps the picture as it is.
pub fn recolour(img: &mut RgbaImage, theme: Theme) {
    if theme == Theme::Stars {
        return;
    }
    for p in img.pixels_mut() {
        let [r, g, b] = [p.0[0], p.0[1], p.0[2]].map(|c| f32::from(c) / 255.0);
        let blue = ((b - r - 0.05) * 5.0).clamp(0.0, 1.0);
        let warm = [0.6 * g + 0.42 * b, 0.85 * g - 0.14 * b, 0.35 * r + 0.1 * g - 0.08 * b];
        for (i, old) in [r, g, b].into_iter().enumerate() {
            p.0[i] = byte(old + (warm[i].clamp(0.0, 1.0) - old) * blue);
        }
    }
}

const GAME: &str = "Art/2DArt/UIImages/InGame/";

/// One piece of the window by its name in a theme.
pub(crate) fn piece(game: &Bundles, sprites: &SpriteList, theme: Theme, name: &str) -> Option<RgbaImage> {
    let sprite = |path: &str| {
        let s = sprites.find(&format!("{GAME}{path}"))?;
        s.cut(&picture(game, &s.sheet)?)
    };
    let frame = |part: &str| {
        let mut img = sprite(&format!("Synthesis/Tiles/SynthesisMapFrame{part}"))?;
        recolour(&mut img, theme);
        Some(img)
    };
    let crest = |from: u32, rows: u32| {
        let whole = sprite("EnemyHealthBars/ActBossOrnament")?;
        let mut img = trim(&imageops::crop_imm(&whole, 0, from, whole.width(), rows).to_image());
        let tint = match theme {
            Theme::Red => [1.0, 0.72, 0.55],
            Theme::Stars => [0.95, 0.92, 0.85],
        };
        for p in img.pixels_mut() {
            for (c, k) in p.0.iter_mut().zip(tint) {
                *c = byte(f32::from(*c) / 255.0 * k);
            }
        }
        Some(img)
    };
    match name {
        "corner-tl" => frame("TopLeft"),
        "corner-tr" => frame("TopRight"),
        "side-l" => frame("Left"),
        "side-r" => frame("Right"),
        "top" => frame("Top"),
        "jewel" => frame("TopCentre"),
        "crest-top" => crest(0, 74),
        "crest-bottom" => crest(100, 56),
        "plate" => sprite(match theme {
            Theme::Red => "AtlasScreen/4k/AtlasMapBackingHeaderSirus",
            Theme::Stars => "AtlasScreen/4k/AtlasMapBackingHeaderMaven",
        }),
        _ => None,
    }
}

/// The portraits of the kill counter, from the game's own pictures of monster packs, and the skull above them.
pub(crate) fn monster(game: &Bundles, sprites: &SpriteList, name: &str) -> Option<RgbaImage> {
    const PACKS: &str = "Necropolis/Pack Icons/";
    // Where the head is: its corner and its size.
    let (folder, of, (x, y, size)) = match name {
        "normal" => (PACKS, "LanternMonsterIconLargeSkeletonMelee", (26, 2, 72)),
        "magic" => (PACKS, "LanternMonsterIconCasterSkeleton", (24, 7, 72)),
        "rare" => (PACKS, "LanternMonsterIconFireSkeletonCasterExtra", (40, 9, 76)),
        "boss" => (PACKS, "AllFlameUntaintedRootspiderBoss", (39, 25, 76)),
        "skull" => ("Ritual/", "killpointicon", (0, 0, 78)),
        _ => return None,
    };
    let s = sprites.find(&format!("{GAME}{folder}{of}"))?;
    Some(imageops::crop_imm(&s.cut(&picture(game, &s.sheet)?)?, x, y, size, size).to_image())
}

/// The loading screen behind everything, without the panel in its lower part.
pub(crate) fn painting(game: &Bundles, theme: Theme) -> Option<RgbaImage> {
    let name = match theme {
        Theme::Red => "Maps",
        Theme::Stars => "ShaperMaps",
    };
    let whole = picture(game, &format!("Art/Textures/Interface/LoadingImages/{name}.dds"))?;
    let top = imageops::crop_imm(&whole, 0, 0, whole.width(), whole.height() * 7 / 10).to_image();
    let height = (f64::from(top.height()) * 1800.0 / f64::from(top.width())).round() as u32;
    Some(imageops::resize(&top, 1800, height, imageops::FilterType::Lanczos3))
}

pub(crate) fn picture(game: &Bundles, path: &str) -> Option<RgbaImage> {
    decode_dds(&game.read(path).ok()??).ok()
}

/// Without the empty rows and columns around it.
fn trim(img: &RgbaImage) -> RgbaImage {
    let filled = || img.enumerate_pixels().filter(|(_, _, p)| p.0[3] > 0);
    let Some(left) = filled().map(|(x, _, _)| x).min() else { return img.clone() };
    let (right, top, bottom) = filled().fold((0, u32::MAX, 0), |(r, t, b), (x, y, _)| (r.max(x), t.min(y), b.max(y)));
    imageops::crop_imm(img, left, top, right - left + 1, bottom - top + 1).to_image()
}

fn byte(c: f32) -> u8 {
    (c * 255.0).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn one(pixel: [u8; 4], theme: Theme) -> [u8; 4] {
        let mut img = RgbaImage::from_pixel(1, 1, Rgba(pixel));
        recolour(&mut img, theme);
        img.get_pixel(0, 0).0
    }

    #[test]
    fn bronze_stays_bronze() {
        assert_eq!(one([150, 110, 60, 200], Theme::Red), [150, 110, 60, 200]);
        assert_eq!(one([100, 100, 100, 255], Theme::Red), [100, 100, 100, 255]);
    }

    #[test]
    fn blue_crystal_turns_warm() {
        let [r, g, b, a] = one([60, 120, 255, 90], Theme::Red);
        assert!(r > g && g > b, "{r} {g} {b}");
        assert_eq!(a, 90);
    }

    #[test]
    fn stars_keep_their_blue() {
        assert_eq!(one([60, 120, 255, 255], Theme::Stars), [60, 120, 255, 255]);
    }

    #[test]
    fn trim_cuts_empty_edges() {
        let mut img = RgbaImage::new(10, 8);
        img.put_pixel(3, 2, Rgba([1, 1, 1, 255]));
        img.put_pixel(6, 5, Rgba([1, 1, 1, 255]));
        assert_eq!(trim(&img).dimensions(), (4, 4));
        assert_eq!(trim(&RgbaImage::new(5, 5)).dimensions(), (5, 5));
    }
}
