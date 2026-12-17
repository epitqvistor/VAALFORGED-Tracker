use crate::ArtError;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Nothing the program reads comes near this: a damaged size field must not ask for all memory.
const MAX_SIZE: usize = 512 << 20;

#[derive(Clone, Copy)]
struct Place {
    bundle: u32,
    offset: u32,
    size: u32,
}

/// The game's `Bundles2` folder, read only. Only the index stays in memory.
pub struct Bundles {
    dir: PathBuf,
    names: Vec<String>,
    files: HashMap<u64, Place>,
}

impl Bundles {
    /// `client_dir` is the folder that holds `Bundles2`.
    pub fn open(client_dir: &Path) -> Result<Bundles, ArtError> {
        let dir = client_dir.join("Bundles2");
        let path = dir.join("_.index.bin");
        let mut file = File::open(&path).map_err(|e| io_error(&path, e))?;
        let size = whole_size(&mut file)?;
        let index = read_slice(&mut file, 0, size)?;
        let mut rest = index.as_slice();

        let mut names = Vec::new();
        for _ in 0..take_u32(&mut rest)? {
            let len = take_u32(&mut rest)? as usize;
            names.push(format!("{}.bundle.bin", String::from_utf8_lossy(take(&mut rest, len)?)));
            take_u32(&mut rest)?; // the bundle's size
        }
        let count = take_u32(&mut rest)? as usize;
        let records = take(&mut rest, count.checked_mul(20).ok_or_else(|| damaged("file count"))?)?;
        let mut files = HashMap::with_capacity(count);
        for r in records.as_chunks::<20>().0 {
            let mut r = r.as_slice();
            let hash = u64::from(take_u32(&mut r)?) | u64::from(take_u32(&mut r)?) << 32;
            let place = Place { bundle: take_u32(&mut r)?, offset: take_u32(&mut r)?, size: take_u32(&mut r)? };
            files.entry(hash).or_insert(place);
        }
        Ok(Bundles { dir, names, files })
    }

    /// A file by its path in the game; `None` when the game has no such file.
    pub fn read(&self, path: &str) -> Result<Option<Vec<u8>>, ArtError> {
        let Some(place) = self.files.get(&path_hash(path)) else {
            return Ok(None);
        };
        let name = self.names.get(place.bundle as usize).ok_or_else(|| damaged("bundle number"))?;
        let bundle = self.dir.join(name);
        let mut file = File::open(&bundle).map_err(|e| io_error(&bundle, e))?;
        read_slice(&mut file, place.offset as usize, place.size as usize).map(Some)
    }
}

/// The index's key of a path: MurmurHash64A of the lower-case path with forward slashes.
pub fn path_hash(path: &str) -> u64 {
    const M: u64 = 0xC6A4_A793_5BD1_E995;
    let bytes = path.replace('\\', "/").to_lowercase().into_bytes();
    let mut h = 0x1337_B33F ^ (bytes.len() as u64).wrapping_mul(M);
    let (words, tail) = bytes.as_chunks::<8>();
    for w in words {
        let k = u64::from_le_bytes(*w).wrapping_mul(M);
        h = (h ^ (k ^ k >> 47).wrapping_mul(M)).wrapping_mul(M);
    }
    if !tail.is_empty() {
        let mut last = [0; 8];
        last[..tail.len()].copy_from_slice(tail);
        h = (h ^ u64::from_le_bytes(last)).wrapping_mul(M);
    }
    h = (h ^ h >> 47).wrapping_mul(M);
    h ^ h >> 47
}

fn whole_size(file: &mut (impl Read + Seek)) -> Result<usize, ArtError> {
    Ok(u32_at(&read_at(file, 0, 4)?, 0)? as usize)
}

/// Part of a bundle's content. Reads and unpacks only the chunks that hold it.
fn read_slice(file: &mut (impl Read + Seek), offset: usize, size: usize) -> Result<Vec<u8>, ArtError> {
    let head = read_at(file, 0, 60)?;
    let (total, chunks, granularity) = (u32_at(&head, 0)? as usize, u32_at(&head, 36)? as usize, u32_at(&head, 40)? as usize);
    let end = offset.checked_add(size).filter(|&e| e <= total).ok_or_else(|| damaged("a file reaches past its bundle"))?;
    if total > MAX_SIZE || granularity == 0 || chunks != total.div_ceil(granularity) {
        return Err(damaged("bundle header"));
    }
    if size == 0 {
        return Ok(Vec::new());
    }
    let sizes = read_at(file, 60, chunks * 4)?;
    let mut packed_at = 60 + chunks * 4;
    let mut out = Vec::with_capacity(size);
    for i in 0..chunks {
        let packed = u32_at(&sizes, i * 4)? as usize;
        let start = i * granularity;
        let real = granularity.min(total - start);
        if start < end && start + real > offset {
            let chunk = read_at(file, packed_at, packed)?;
            let chunk = if packed == real { chunk } else { unpack(&chunk, real)? };
            out.extend_from_slice(&chunk[offset.saturating_sub(start)..real.min(end - start)]);
        }
        packed_at += packed;
    }
    Ok(out)
}

fn unpack(packed: &[u8], size: usize) -> Result<Vec<u8>, ArtError> {
    let mut out = vec![0; size];
    match oozextract::Extractor::new().read_from_slice(packed, &mut out) {
        Ok(n) if n == size => Ok(out),
        Ok(n) => Err(damaged(&format!("a chunk unpacked to {n} of {size} bytes"))),
        Err(e) => Err(damaged(&format!("a chunk does not unpack: {e:?}"))),
    }
}

fn read_at(file: &mut (impl Read + Seek), at: usize, len: usize) -> Result<Vec<u8>, ArtError> {
    if len > MAX_SIZE {
        return Err(damaged("a size is out of range"));
    }
    let mut buf = vec![0; len];
    file.seek(SeekFrom::Start(at as u64)).and_then(|_| file.read_exact(&mut buf)).map_err(|e| damaged(&e.to_string()))?;
    Ok(buf)
}

fn take<'a>(rest: &mut &'a [u8], len: usize) -> Result<&'a [u8], ArtError> {
    let (head, tail) = rest.split_at_checked(len).ok_or_else(|| damaged("the index ends early"))?;
    *rest = tail;
    Ok(head)
}

fn take_u32(rest: &mut &[u8]) -> Result<u32, ArtError> {
    u32_at(take(rest, 4)?, 0)
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, ArtError> {
    b.get(at..at + 4).and_then(|s| s.try_into().ok()).map(u32::from_le_bytes).ok_or_else(|| damaged("ends early"))
}

fn damaged(what: &str) -> ArtError {
    ArtError::Damaged(what.into())
}

fn io_error(path: &Path, source: std::io::Error) -> ArtError {
    ArtError::Io { path: path.display().to_string(), source }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A bundle of chunks stored as they are.
    fn stored_bundle(data: &[u8], granularity: usize) -> Vec<u8> {
        let chunks: Vec<&[u8]> = data.chunks(granularity).collect();
        let mut b = vec![0u8; 60];
        b[0..4].copy_from_slice(&(data.len() as u32).to_le_bytes());
        b[36..40].copy_from_slice(&(chunks.len() as u32).to_le_bytes());
        b[40..44].copy_from_slice(&(granularity as u32).to_le_bytes());
        for c in &chunks {
            b.extend((c.len() as u32).to_le_bytes());
        }
        b.extend(data);
        b
    }

    #[test]
    fn hash_is_case_and_slash_blind() {
        assert_eq!(path_hash("Art\\2DItems\\A.dds"), path_hash("art/2ditems/a.dds"));
        assert_ne!(path_hash("art/2ditems/a.dds"), path_hash("art/2ditems/b.dds"));
    }

    #[test]
    fn reads_across_chunks() {
        let data: Vec<u8> = (0..20).collect();
        let mut file = Cursor::new(stored_bundle(&data, 8));
        assert_eq!(read_slice(&mut file, 5, 12).unwrap(), data[5..17]);
        assert_eq!(read_slice(&mut file, 0, 20).unwrap(), data);
        assert_eq!(read_slice(&mut file, 16, 4).unwrap(), data[16..]);
    }

    #[test]
    fn damaged_bundles_are_errors_not_panics() {
        let whole = stored_bundle(&(0..20).collect::<Vec<u8>>(), 8);
        for cut in [0, 30, 61, 75] {
            assert!(read_slice(&mut Cursor::new(&whole[..cut]), 5, 12).is_err(), "cut at {cut}");
        }
        assert!(read_slice(&mut Cursor::new(&whole), 15, 12).is_err());
        assert!(read_slice(&mut Cursor::new(vec![0xff; 100]), 0, 10).is_err());
    }

    #[test]
    fn missing_client_is_an_error() {
        assert!(Bundles::open(std::path::Path::new("Z:/nowhere")).is_err());
    }
}
