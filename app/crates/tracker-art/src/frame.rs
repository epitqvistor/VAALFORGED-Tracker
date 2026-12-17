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
    Abyss,
    Breach,
    Maven,
    Delirium,
}

impl Theme {
    pub const ALL: [Theme; 6] = [Theme::Red, Theme::Stars, Theme::Abyss, Theme::Breach, Theme::Maven, Theme::Delirium];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Red => "red",
            Theme::Stars => "stars",
            Theme::Abyss => "abyss",
            Theme::Breach => "breach",
            Theme::Maven => "maven",
            Theme::Delirium => "delirium",
        }
    }

    pub fn named(name: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|t| t.name() == name)
    }
}

/// Gives the frame's blue crystals the colour of the theme; bronze and steel stay. Stars keeps the picture as it is.
pub fn recolour(img: &mut RgbaImage, theme: Theme) {
    // How much of the crystal's light each colour takes.
    let lit = match theme {
        Theme::Red => None,
        Theme::Stars => return,
        Theme::Abyss => Some([0.54, 1.2, 0.22]),
        Theme::Breach => Some([0.86, 0.34, 1.2]),
        Theme::Maven => Some([0.42, 0.72, 1.2]),
        Theme::Delirium => Some([0.98, 1.03, 1.14]),
    };
    for p in img.pixels_mut() {
        let [r, g, b] = [p.0[0], p.0[1], p.0[2]].map(|c| f32::from(c) / 255.0);
        let blue = ((b - r - 0.05) * 5.0).clamp(0.0, 1.0);
        let new = match lit {
            None => [0.6 * g + 0.42 * b, 0.85 * g - 0.14 * b, 0.35 * r + 0.1 * g - 0.08 * b],
            Some(lit) => lit.map(|k| k * (0.2 * r + 0.5 * g + 0.45 * b)),
        };
        for (i, old) in [r, g, b].into_iter().enumerate() {
            p.0[i] = byte(old + (new[i].clamp(0.0, 1.0) - old) * blue);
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
            Theme::Stars | Theme::Maven => [0.95, 0.92, 0.85],
            Theme::Abyss => [0.74, 0.86, 0.5],
            Theme::Breach => [0.86, 0.68, 0.98],
            Theme::Delirium => [0.8, 0.88, 1.1],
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
            Theme::Stars | Theme::Maven => "AtlasScreen/4k/AtlasMapBackingHeaderMaven",
            Theme::Abyss => "AtlasScreen/4k/AtlasMapBackingHeaderAbyss",
            Theme::Breach => "AtlasScreen/4k/AtlasMapBackingHeaderBreachlord",
            Theme::Delirium => "AtlasScreen/4k/AtlasMapBackingHeaderSimulacrum",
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
    // The picture, and how much light it needs to sit beside the others.
    let (name, light) = match theme {
        Theme::Red => ("Maps", 1.0),
        Theme::Stars => ("ShaperMaps", 1.0),
        Theme::Abyss => ("AbyssBoss", 1.0),
        Theme::Breach => ("BreachSkyHive", 1.75),
        Theme::Maven => ("Maven", 1.0),
        Theme::Delirium => ("Delirium", 0.7),
    };
    let whole = picture(game, &format!("Art/Textures/Interface/LoadingImages/{name}.dds"))?;
    let top = imageops::crop_imm(&whole, 0, 0, whole.width(), whole.height() * 7 / 10).to_image();
    let height = (f64::from(top.height()) * 1800.0 / f64::from(top.width())).round() as u32;
    let mut img = imageops::resize(&top, 1800, height, imageops::FilterType::Lanczos3);
    if light != 1.0 {
        for p in img.pixels_mut() {
            for c in &mut p.0[..3] {
                *c = byte(f32::from(*c) / 255.0 * light);
            }
        }
    }
    Some(img)
}

pub(crate) fn picture(game: &Bundles, path: &str) -> Option<RgbaImage> {
    decode_dds(&game.read(path).ok()??).ok()
}

/// A gem or a flask: three layers side by side, a column apart, the front one first. Others are one picture and stay as they are.
pub(crate) fn stacked(img: RgbaImage) -> RgbaImage {
    const WIDTH: u32 = 78;
    if img.width() != 3 * WIDTH + 2 {
        return img;
    }
    let layer = |n: u32| imageops::crop_imm(&img, n * (WIDTH + 1), 0, WIDTH, img.height()).to_image();
    let mut whole = layer(2);
    imageops::overlay(&mut whole, &layer(1), 0, 0);
    imageops::overlay(&mut whole, &layer(0), 0, 0);
    whole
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

    #[test]
    fn layers_are_put_on_each_other() {
        let mut img = RgbaImage::new(236, 4);
        for (n, colour) in [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]].into_iter().enumerate() {
            for x in 0..78 - 20 * (2 - n as u32) {
                img.put_pixel(n as u32 * 79 + x, 1, Rgba(colour));
            }
        }
        let whole = stacked(img);
        assert_eq!(whole.dimensions(), (78, 4));
        let at = |x| whole.get_pixel(x, 1).0;
        assert_eq!([at(0), at(45), at(70)], [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]]);
        assert_eq!(stacked(RgbaImage::new(80, 80)).dimensions(), (80, 80));
    }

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
    fn every_theme_has_a_crystal_of_its_own() {
        let lit = |theme| one([60, 120, 255, 255], theme);
        let [r, g, b, _] = lit(Theme::Abyss);
        assert!(g > r && r > b, "green: {r} {g} {b}");
        let [r, g, b, _] = lit(Theme::Breach);
        assert!(b > r && r > g, "violet: {r} {g} {b}");
        let [r, g, b, _] = lit(Theme::Delirium);
        assert!(b - r < 40 && b >= g && g >= r, "silver: {r} {g} {b}");
        for theme in Theme::ALL {
            assert_eq!(one([150, 110, 60, 200], theme), [150, 110, 60, 200], "bronze stays in {theme:?}");
            assert_eq!(Theme::named(theme.name()), Some(theme));
            assert_eq!(format!("{theme:?}").to_lowercase(), theme.name(), "the name in the settings");
        }
        assert_eq!(Theme::named("nope"), None);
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
