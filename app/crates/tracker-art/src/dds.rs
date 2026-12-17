use crate::ArtError;
use image::RgbaImage;

/// The largest picture in a DDS file.
pub fn decode_dds(bytes: &[u8]) -> Result<RgbaImage, ArtError> {
    let dds = image_dds::ddsfile::Dds::read(bytes).map_err(|e| ArtError::Damaged(e.to_string()))?;
    image_dds::image_from_dds(&dds, 0).map_err(|e| ArtError::Damaged(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn garbage_is_an_error() {
        assert!(decode_dds(b"").is_err());
        assert!(decode_dds(b"DDS not really").is_err());
    }
}
