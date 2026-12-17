use image::{RgbaImage, imageops};
use std::collections::HashMap;

/// A part of a sheet. `x2` and `y2` are its last column and row.
#[derive(Clone, Debug)]
pub struct Sprite {
    pub sheet: String,
    pub x1: u32,
    pub y1: u32,
    pub x2: u32,
    pub y2: u32,
}

impl Sprite {
    pub fn cut(&self, sheet: &RgbaImage) -> Option<RgbaImage> {
        if self.x2 >= sheet.width() || self.y2 >= sheet.height() || self.x1 > self.x2 || self.y1 > self.y2 {
            return None;
        }
        let (w, h) = (self.x2 - self.x1 + 1, self.y2 - self.y1 + 1);
        Some(imageops::crop_imm(sheet, self.x1, self.y1, w, h).to_image())
    }
}

/// One of the game's lists of pictures, such as `Art/UIImages1.txt`.
pub struct SpriteList(HashMap<String, Sprite>);

impl SpriteList {
    /// Lines of `"name" "sheet" x1 y1 x2 y2`, in UTF-16.
    pub fn parse(utf16: &[u8]) -> SpriteList {
        let units: Vec<u16> = utf16.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
        SpriteList(String::from_utf16_lossy(&units).lines().filter_map(parse_line).collect())
    }

    pub fn find(&self, name: &str) -> Option<&Sprite> {
        self.0.get(name)
    }
}

fn parse_line(line: &str) -> Option<(String, Sprite)> {
    let mut parts = line.split('"');
    let (_, name, _, sheet, numbers) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    let mut n = numbers.split_whitespace().map(|n| n.parse().ok());
    let sprite = Sprite { sheet: sheet.into(), x1: n.next()??, y1: n.next()??, x2: n.next()??, y2: n.next()?? };
    Some((name.into(), sprite))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_sprite_list() {
        let text = "\"Art/2DArt/A B\" \"Art/Textures/1.dds\" 10 20 14 29\r\nbroken line\r\n\"Art/2DArt/C\" \"Art/Textures/2.dds\" 0 0 795 155\r\n";
        let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let list = SpriteList::parse(&utf16);
        let s = list.find("Art/2DArt/A B").unwrap();
        assert_eq!((s.sheet.as_str(), s.x1, s.y1, s.x2, s.y2), ("Art/Textures/1.dds", 10, 20, 14, 29));
        assert_eq!(list.find("Art/2DArt/C").unwrap().x2, 795);
        assert!(list.find("broken").is_none());
    }

    #[test]
    fn the_rectangle_includes_its_last_row_and_column() {
        let sheet = RgbaImage::from_fn(20, 40, |x, y| image::Rgba([x as u8, y as u8, 0, 255]));
        let s = Sprite { sheet: String::new(), x1: 10, y1: 20, x2: 14, y2: 29 };
        let cut = s.cut(&sheet).unwrap();
        assert_eq!(cut.dimensions(), (5, 10));
        assert_eq!(cut.get_pixel(4, 9).0, [14, 29, 0, 255]);
        assert!(Sprite { x2: 20, ..s }.cut(&sheet).is_none(), "past the sheet");
    }
}
