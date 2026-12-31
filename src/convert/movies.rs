//! `movies.py`: the movies of the PlayStation version, from the player's own disc.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::convert::bytes::read_u32;
use crate::convert::cartridge::sha1_hex;
use crate::convert::CResult;

const SECTOR: u64 = 2352;
const HEAD: usize = 24;
const DATA: usize = 2048;
const FIRST_DESCRIPTOR: u64 = 16;

pub const FILES: [(&str, &str, &str); 12] = [
    ("opening.str", "OP.STR", "c05a477989a6e395ea58cac77a40939a2d02371f"),
    ("robo.str", "M1.STR", "3fe4b07ad32e1cd8fdfccead43896a68223bf5fe"),
    ("reptites.str", "M2.STR", "5a670ecf9bd3088a8c1785981e1b819805a6b696"),
    ("masamune.str", "M3.STR", "2d4716d36fe1ce42b72a1855112e897b6a5d9a64"),
    ("magus.str", "M4.STR", "d4bf5ba54601fdab325cfed1ee3e52854a6f388f"),
    ("dactyls.str", "M5.STR", "ee69639d61bcdd002de471b24148ffd6b1b11bac"),
    ("epoch.str", "M6.STR", "dec21f1cb470098abd511aa63988835f97793ad4"),
    ("ocean_palace.str", "M7.STR", "caec07fccd27a2da57e2da5bbf53d40785e3d264"),
    ("ending.str", "ENOSP1.STR", "861bf079fb7d0ef1bf4893d39ae53b756379d56d"),
    ("ending_last.str", "ENOSP2.STR", "1417347043a5a52ea286f2637488be4252b3eb6b"),
    ("ending_written.str", "ESP1.STR", "6cc9054d3aea55394eaf9d4354dae49c301d17bf"),
    ("ending_last_written.str", "ESP2.STR", "8c208ff5d79f57d4d212a1ec1bc4254037abffd5"),
];

struct Disc {
    file: File,
}

impl Disc {
    fn open(path: &Path) -> CResult<Self> {
        let file = File::open(path)
            .map_err(|error| format!("could not read disc image {}: {error}", path.display()))?;
        Ok(Self { file })
    }

    fn sectors(&mut self, first: u32, count: usize) -> CResult<Vec<u8>> {
        let at = u64::from(first) * SECTOR;
        self.file
            .seek(SeekFrom::Start(at))
            .map_err(|error| format!("disc seek: {error}"))?;
        let mut raw = vec![0u8; count * SECTOR as usize];
        let mut read = 0usize;
        while read < raw.len() {
            let got = self
                .file
                .read(&mut raw[read..])
                .map_err(|error| format!("disc read: {error}"))?;
            if got == 0 {
                break;
            }
            read += got;
        }
        raw.truncate(read);
        Ok(raw)
    }

    fn data(&mut self, first: u32, size: usize) -> CResult<Vec<u8>> {
        let count = size.div_ceil(DATA);
        let raw = self.sectors(first, count)?;
        let mut out = Vec::with_capacity(size);
        let mut at = 0usize;
        while at + HEAD < raw.len() && out.len() < size {
            let end = (at + HEAD + DATA).min(raw.len());
            out.extend_from_slice(&raw[at + HEAD..end]);
            at += SECTOR as usize;
        }
        out.truncate(size);
        Ok(out)
    }

    fn folder(&mut self, first: u32, size: usize) -> CResult<BTreeMap<String, (u32, usize)>> {
        let data = self.data(first, size)?;
        let mut found = BTreeMap::new();
        let mut start = 0usize;
        while start < data.len() {
            let mut at = start;
            let limit = start + DATA;
            while at < limit && at < data.len() && data[at] != 0 {
                let length = usize::from(data[at]);
                if length == 0 || at + 33 > data.len() {
                    break;
                }
                let name_len = usize::from(data[at + 32]);
                let raw_name = data
                    .get(at + 33..at + 33 + name_len)
                    .ok_or_else(|| String::from("disc folder name out of bounds"))?;
                let name = String::from_utf8_lossy(raw_name)
                    .split(';')
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                let first_sector = read_u32(&data, at + 2)?;
                let bytes = read_u32(&data, at + 10)?;
                found.insert(name, (first_sector, bytes as usize));
                at += length;
            }
            start += DATA;
        }
        Ok(found)
    }

    fn movies(&mut self) -> CResult<BTreeMap<String, (u32, usize)>> {
        let descriptor = self.data(FIRST_DESCRIPTOR as u32, DATA)?;
        if descriptor.get(1..6) != Some(b"CD001") {
            return Ok(BTreeMap::new());
        }
        let root_first = read_u32(&descriptor, 156 + 2)?;
        let root_size = read_u32(&descriptor, 156 + 10)?;
        let root = self.folder(root_first, root_size as usize)?;
        let Some(&(first, size)) = root.get("MOVIE") else {
            return Ok(BTreeMap::new());
        };
        self.folder(first, size)
    }
}

fn is_there(path: &Path, sha1: &str) -> bool {
    std::fs::read(path).is_ok_and(|data| sha1_hex(&data) == sha1)
}

fn disc_images(references: &Path) -> Vec<PathBuf> {
    let mut images = Vec::new();
    if let Ok(entries) = std::fs::read_dir(references) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() && path.extension().is_some_and(|ext| ext == "bin") {
                images.push(path);
            } else if path.is_dir()
                && let Ok(inner) = std::fs::read_dir(&path)
            {
                for sub in inner.flatten() {
                    let sub_path = sub.path();
                    if sub_path.is_file()
                        && sub_path.extension().is_some_and(|ext| ext == "bin")
                    {
                        images.push(sub_path);
                    }
                }
            }
        }
    }
    images.sort();
    images
}

/// Copies the movie `.str` files beside `assets` (`game.dat`'s directory) from
/// any PlayStation disc image under `references`, when they are not there
/// already. Returns true when all twelve movies are present.
pub fn take(assets: &Path, references: &Path) -> CResult<bool> {
    let mut missing: BTreeMap<&str, (&str, &str)> = BTreeMap::new();
    for &(name, file, sha1) in &FILES {
        if !is_there(&assets.join(name), sha1) {
            missing.insert(name, (file, sha1));
        }
    }
    for path in disc_images(references) {
        if missing.is_empty() {
            break;
        }
        let mut disc = Disc::open(&path)?;
        let on_disc = match disc.movies() {
            Ok(found) => found,
            Err(_) => continue,
        };
        let all_here = missing
            .values()
            .all(|(file, _)| on_disc.contains_key(*file));
        if !all_here {
            continue;
        }
        let names: Vec<&str> = missing.keys().copied().collect();
        for name in names {
            let (file, sha1) = missing[name];
            let Some(&(first, size)) = on_disc.get(file) else {
                continue;
            };
            let data = disc.sectors(first, size / DATA)?;
            if sha1_hex(&data) != sha1 {
                return Err(format!("another {file} than the one expected: {}", path.display()));
            }
            std::fs::write(assets.join(name), &data)
                .map_err(|error| format!("{}: {error}", assets.join(name).display()))?;
            missing.remove(name);
        }
    }
    Ok(missing.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movie_table_has_all_twelve_entries() {
        assert_eq!(FILES.len(), 12);
        assert_eq!(FILES[0].0, "opening.str");
        assert_eq!(FILES[11].0, "ending_last_written.str");
    }

    #[test]
    fn missing_references_leave_all_movies_missing() {
        let dir = std::env::temp_dir().join(format!(
            "chronotrigger-rs-movies-test-{}",
            std::process::id()
        ));
        let assets = dir.join("assets");
        let references = dir.join("references");
        std::fs::create_dir_all(&assets).expect("assets dir");
        std::fs::create_dir_all(&references).expect("references dir");
        assert!(!take(&assets, &references).expect("take"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
