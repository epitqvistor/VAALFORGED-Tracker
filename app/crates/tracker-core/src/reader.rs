//! Follows the mod's event files, one per UTC day, while the mod writes them.

use crate::events::{Event, parse_line};
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Where reading goes on: everything before it has been handled.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cursor {
    pub file: String,
    pub offset: u64,
}

pub struct EventReader {
    dir: PathBuf,
    at: Cursor,
}

impl EventReader {
    pub fn new(dir: PathBuf, from: Cursor) -> Self {
        Self { dir, at: from }
    }

    /// The complete lines written since the last call, each with the cursor after it.
    pub fn poll(&mut self) -> io::Result<Vec<(Option<Event>, Cursor)>> {
        // Listed first: once a newer file exists, the mod is done with the older one, so it is read to its end below.
        let files = event_files(&self.dir)?;
        let mut read = Vec::new();
        for file in files {
            if file < self.at.file {
                continue;
            }
            if file > self.at.file {
                self.at = Cursor { file, offset: 0 };
            }
            let bytes = match read_from(&self.dir.join(&self.at.file), self.at.offset) {
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                other => other?,
            };
            for line in bytes.split_inclusive(|&b| b == b'\n').filter(|l| l.ends_with(b"\n")) {
                self.at.offset += line.len() as u64;
                read.push((parse_line(String::from_utf8_lossy(line).trim()), self.at.clone()));
            }
        }
        Ok(read)
    }
}

/// The names of the event files, oldest first.
pub fn event_files(dir: &Path) -> io::Result<Vec<String>> {
    let entries = match fs::read_dir(dir) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        other => other?,
    };
    let mut names = Vec::new();
    for entry in entries {
        if let Ok(name) = entry?.file_name().into_string()
            && is_event_file(&name)
        {
            names.push(name);
        }
    }
    names.sort();
    Ok(names)
}

fn is_event_file(name: &str) -> bool {
    let day = name.strip_prefix("events-").and_then(|n| n.strip_suffix(".jsonl"));
    day.is_some_and(|d| d.len() == 10 && d.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
}

fn read_from(path: &Path, offset: u64) -> io::Result<Vec<u8>> {
    let mut file = File::open(path)?;
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::events::EventKind;
    use std::fs;
    use std::io::Write;

    fn alive(t: i64) -> String {
        format!(r#"{{"v":1,"e":"alive","t":{t},"character":"A","league":"S","area":"X","seed":1}}"#) + "\n"
    }

    fn append(dir: &Path, file: &str, text: &str) {
        let mut f = fs::OpenOptions::new().create(true).append(true).open(dir.join(file)).unwrap();
        f.write_all(text.as_bytes()).unwrap();
    }

    fn times(read: Vec<(Option<Event>, Cursor)>) -> Vec<i64> {
        read.into_iter().filter_map(|(e, _)| e).map(|e| e.t).collect()
    }

    const D1: &str = "events-2026-12-17.jsonl";
    const D2: &str = "events-2026-12-18.jsonl";

    #[test]
    fn unknown_kind_is_skipped_but_advances() {
        let dir = tempfile::tempdir().unwrap();
        let odd = "{\"v\":1,\"e\":\"danced\"}\n";
        append(dir.path(), D1, odd);
        append(dir.path(), D1, &alive(2));
        let read = EventReader::new(dir.path().into(), Cursor::default()).poll().unwrap();
        assert_eq!(read.len(), 2);
        assert!(read[0].0.is_none());
        assert_eq!(read[0].1, Cursor { file: D1.into(), offset: odd.len() as u64 });
        assert!(matches!(read[1].0.as_ref().unwrap().kind, EventKind::Alive));
    }

    #[test]
    fn half_line_waits_for_its_newline() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = EventReader::new(dir.path().into(), Cursor::default());
        let line = alive(5);
        append(dir.path(), D1, &line[..20]);
        assert!(r.poll().unwrap().is_empty());
        append(dir.path(), D1, &line[20..line.len() - 1]);
        assert!(r.poll().unwrap().is_empty());
        append(dir.path(), D1, "\n");
        assert_eq!(times(r.poll().unwrap()), [5]);
        assert!(r.poll().unwrap().is_empty());
    }

    #[test]
    fn goes_on_to_the_next_day_file() {
        let dir = tempfile::tempdir().unwrap();
        let mut r = EventReader::new(dir.path().into(), Cursor::default());
        append(dir.path(), D1, &alive(1));
        assert_eq!(times(r.poll().unwrap()), [1]);
        append(dir.path(), D1, &alive(2));
        append(dir.path(), D2, &alive(3));
        assert_eq!(times(r.poll().unwrap()), [2, 3]);
        append(dir.path(), D2, &alive(4));
        assert_eq!(times(r.poll().unwrap()), [4]);
    }

    #[test]
    fn a_line_cut_off_by_a_crash_does_not_stop_the_next_day() {
        let dir = tempfile::tempdir().unwrap();
        append(dir.path(), D1, &(alive(1) + "{\"v\":1,\"e\":"));
        append(dir.path(), D2, &alive(3));
        let mut r = EventReader::new(dir.path().into(), Cursor::default());
        assert_eq!(times(r.poll().unwrap()), [1, 3]);
    }

    #[test]
    fn resumes_from_a_cursor() {
        let dir = tempfile::tempdir().unwrap();
        append(dir.path(), D1, &(alive(1) + &alive(2)));
        let first = EventReader::new(dir.path().into(), Cursor::default()).poll().unwrap()[0].1.clone();
        assert_eq!(times(EventReader::new(dir.path().into(), first).poll().unwrap()), [2]);
    }

    #[test]
    fn cursor_to_a_deleted_file_goes_to_the_next_newer_one() {
        let dir = tempfile::tempdir().unwrap();
        append(dir.path(), "events-2026-12-10.jsonl", &alive(1));
        append(dir.path(), D2, &alive(3));
        let gone = Cursor { file: D1.into(), offset: 400 };
        assert_eq!(times(EventReader::new(dir.path().into(), gone).poll().unwrap()), [3]);
    }

    #[test]
    fn missing_folder_gives_nothing() {
        let mut r = EventReader::new("Z:/nowhere/at/all".into(), Cursor::default());
        assert!(r.poll().unwrap().is_empty());
    }

    #[test]
    fn other_files_are_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        append(dir.path(), "notes.txt", &alive(1));
        append(dir.path(), "events-copy.jsonl", &alive(1));
        assert!(EventReader::new(dir.path().into(), Cursor::default()).poll().unwrap().is_empty());
    }
}
