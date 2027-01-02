//! `pack.py`: the sections of `game.dat` and the CTDATA file layout.

use std::collections::HashSet;
use std::path::Path;

use crate::convert::bytes::{pack_u16s, pack_u32s, pack_s16s, push_number};
use crate::convert::CResult;

pub const NAME_BYTES: usize = 40;
pub const ALIGNMENT: usize = 16;
pub const FORMAT: u32 = 2;
pub const BOTH: u32 = 0;
pub const ENGLISH: u32 = 1;
pub const JAPANESE: u32 = 2;
pub const RESTORED: u32 = 3;
const NO_LETTER: u8 = 0xFF;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub element: usize,
    pub count: usize,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, Default)]
pub struct Pack {
    pub sections: Vec<Section>,
    names: HashSet<String>,
    pub shared: HashSet<String>,
    pub shared_japanese: HashSet<String>,
}

impl Pack {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn share(&mut self, names: &[&str]) {
        for name in names {
            self.shared.insert((*name).to_owned());
        }
    }

    pub fn share_japanese(&mut self, names: &[&str]) {
        for name in names {
            self.shared_japanese.insert((*name).to_owned());
        }
    }

    pub fn raw(&mut self, name: &str, data: &[u8], element: usize) -> CResult<()> {
        if name.len() >= NAME_BYTES {
            return Err(format!("section name too long: {name}"));
        }
        if element == 0 || !data.len().is_multiple_of(element) {
            return Err(format!(
                "{name}: {} bytes are not whole elements of {element}",
                data.len()
            ));
        }
        if !self.names.insert(name.to_owned()) {
            return Err(format!("section name used twice: {name}"));
        }
        self.sections.push(Section {
            name: name.to_owned(),
            element,
            count: data.len() / element,
            data: data.to_vec(),
        });
        Ok(())
    }

    pub fn raw_vec(&mut self, name: &str, data: Vec<u8>, element: usize) -> CResult<()> {
        self.raw(name, &data, element)
    }

    pub fn numbers(&mut self, name: &str, kind: &str, values: &[i64]) -> CResult<()> {
        let mut out = Vec::new();
        for value in values {
            push_number(&mut out, kind, *value)?;
        }
        let element = match kind {
            "u8" | "s8" => 1,
            "u16" | "s16" => 2,
            "u32" | "s32" => 4,
            other => return Err(format!("unknown number kind: {other}")),
        };
        self.raw(name, &out, element)
    }

    pub fn numbers_u8(&mut self, name: &str, values: &[u8]) -> CResult<()> {
        self.raw(name, values, 1)
    }

    pub fn numbers_i8(&mut self, name: &str, values: &[i8]) -> CResult<()> {
        let data: Vec<u8> = values.iter().map(|value| *value as u8).collect();
        self.raw(name, &data, 1)
    }

    pub fn numbers_u16(&mut self, name: &str, values: &[u16]) -> CResult<()> {
        self.raw(name, &pack_u16s(values), 2)
    }

    pub fn numbers_i16(&mut self, name: &str, values: &[i16]) -> CResult<()> {
        self.raw(name, &pack_s16s(values), 2)
    }

    pub fn numbers_u32(&mut self, name: &str, values: &[u32]) -> CResult<()> {
        self.raw(name, &pack_u32s(values), 4)
    }

    pub fn records<const N: usize>(
        &mut self,
        name: &str,
        form: &str,
        rows: &[[i64; N]],
    ) -> CResult<()> {
        let fields = parse_form(form)?;
        let size = fields.iter().map(|field| field.width() * field.count).sum::<usize>();
        let mut out = Vec::with_capacity(size * rows.len());
        for row in rows {
            let mut at = 0usize;
            for field in &fields {
                if field.code == 'x' {
                    out.resize(out.len() + field.count, 0);
                    continue;
                }
                for _ in 0..field.count {
                    let value = *row
                        .get(at)
                        .ok_or_else(|| format!("{name}: row has too few fields for {form}"))?;
                    at += 1;
                    push_struct_field(&mut out, field.code, value)?;
                }
            }
            if at != N {
                return Err(format!(
                    "{name}: row has {N} fields, format {form} wants {at}"
                ));
            }
        }
        self.raw(name, &out, size)
    }

    pub fn records_vec(&mut self, name: &str, form: &str, rows: &[Vec<i64>]) -> CResult<()> {
        let fields = parse_form(form)?;
        let expected: usize = fields
            .iter()
            .filter(|field| field.code != 'x')
            .map(|field| field.count)
            .sum();
        let size = fields.iter().map(|field| field.width() * field.count).sum::<usize>();
        let mut out = Vec::with_capacity(size * rows.len());
        for row in rows {
            if row.len() != expected {
                return Err(format!(
                    "{name}: row has {} fields, format {form} wants {expected}",
                    row.len()
                ));
            }
            let mut at = 0usize;
            for field in &fields {
                if field.code == 'x' {
                    out.resize(out.len() + field.count, 0);
                    continue;
                }
                for _ in 0..field.count {
                    let value = *row
                        .get(at)
                        .ok_or_else(|| format!("{name}: row is short for {form}"))?;
                    at += 1;
                    push_struct_field(&mut out, field.code, value)?;
                }
            }
        }
        self.raw(name, &out, size)
    }

    pub fn blocks(&mut self, name: &str, blocks: &[Vec<u8>]) -> CResult<()> {
        let mut starts = Vec::with_capacity(blocks.len() + 1);
        let mut total = 0u32;
        starts.push(0u32);
        let mut body = Vec::new();
        for block in blocks {
            total = total
                .checked_add(u32::try_from(block.len()).map_err(|_| "block too large")?)
                .ok_or_else(|| "blocks too large".to_owned())?;
            starts.push(total);
            body.extend_from_slice(block);
        }
        let starts_name = format!("{name}.starts");
        self.numbers_u32(&starts_name, &starts)?;
        self.raw(name, &body, 1)
    }

    pub fn data(&self, name: &str) -> CResult<&[u8]> {
        self.sections
            .iter()
            .find(|section| section.name == name)
            .map(|section| section.data.as_slice())
            .ok_or_else(|| format!("no section of the name {name}"))
    }

    pub fn data_mut(&mut self, name: &str) -> CResult<&mut Vec<u8>> {
        self.sections
            .iter_mut()
            .find(|section| section.name == name)
            .map(|section| &mut section.data)
            .ok_or_else(|| format!("no section of the name {name}"))
    }

    pub fn shape(&self, name: &str) -> CResult<(usize, usize)> {
        self.sections
            .iter()
            .find(|section| section.name == name)
            .map(|section| (section.element, section.count))
            .ok_or_else(|| format!("no section of the name {name}"))
    }

    pub fn change(&mut self, name: &str, data: &[u8]) -> CResult<()> {
        for section in &mut self.sections {
            if section.name == name {
                if section.element == 0 || !data.len().is_multiple_of(section.element) {
                    return Err(format!(
                        "{name}: {} bytes are not whole elements of {}",
                        data.len(),
                        section.element
                    ));
                }
                section.count = data.len() / section.element;
                section.data = data.to_vec();
                return Ok(());
            }
        }
        Err(format!("no section of the name {name}"))
    }

    pub fn add(&mut self, name: &str, extra: &[u8]) -> CResult<()> {
        let mut data = self.data(name)?.to_vec();
        data.extend_from_slice(extra);
        self.change(name, &data)
    }

    pub fn put(&mut self, name: &str, number: usize, data: &[u8]) -> CResult<()> {
        let element = self.shape(name)?.0;
        let mut all = self.data(name)?.to_vec();
        let at = number
            .checked_mul(element)
            .ok_or_else(|| format!("{name}: element overflow"))?;
        let end = at
            .checked_add(data.len())
            .ok_or_else(|| format!("{name}: element overflow"))?;
        if end > all.len() || at > all.len() || end < at {
            return Err(format!("{name} has no element {number}"));
        }
        all[at..end].copy_from_slice(data);
        self.change(name, &all)
    }

    pub fn widen(&mut self, name: &str, element: usize, data: &[u8]) -> CResult<()> {
        self.names.remove(name);
        self.sections.retain(|section| section.name != name);
        self.raw(name, data, element)
    }

    pub fn blocks_of(&self, name: &str) -> CResult<Vec<Vec<u8>>> {
        let starts_data = self.data(&format!("{name}.starts"))?;
        let starts = crate::convert::bytes::read_u32s(starts_data)?;
        let data = self.data(name)?;
        let mut out = Vec::new();
        for pair in starts.windows(2) {
            let start = usize::try_from(pair[0]).map_err(|_| "bad block start")?;
            let end = usize::try_from(pair[1]).map_err(|_| "bad block start")?;
            let slice = data
                .get(start..end)
                .ok_or_else(|| format!("{name}: block start out of bounds"))?;
            out.push(slice.to_vec());
        }
        Ok(out)
    }

    pub fn change_blocks(&mut self, name: &str, blocks: &[Vec<u8>]) -> CResult<()> {
        let mut starts = Vec::with_capacity(blocks.len() + 1);
        let mut total = 0u32;
        starts.push(0);
        let mut body = Vec::new();
        for block in blocks {
            total = total
                .checked_add(u32::try_from(block.len()).map_err(|_| "block too large")?)
                .ok_or_else(|| "blocks too large".to_owned())?;
            starts.push(total);
            body.extend_from_slice(block);
        }
        self.change(&format!("{name}.starts"), &pack_u32s(&starts))?;
        self.change(name, &body)
    }
}

#[derive(Clone, Copy, Debug)]
struct Field {
    code: char,
    count: usize,
}

impl Field {
    fn width(self) -> usize {
        match self.code {
            'B' | 'b' | 'x' | '?' => 1,
            'H' | 'h' => 2,
            'I' | 'i' => 4,
            _ => 0,
        }
    }
}

fn parse_form(form: &str) -> CResult<Vec<Field>> {
    let mut fields = Vec::new();
    let chars: Vec<char> = form.chars().collect();
    let mut index = 0usize;
    while index < chars.len() {
        let mut count = 0usize;
        let mut saw_digit = false;
        while index < chars.len() && chars[index].is_ascii_digit() {
            saw_digit = true;
            count = count
                .checked_mul(10)
                .and_then(|value| value.checked_add(chars[index].to_digit(10)? as usize))
                .ok_or_else(|| format!("bad struct format: {form}"))?;
            index += 1;
        }
        if index >= chars.len() {
            return Err(format!("bad struct format: {form}"));
        }
        let code = chars[index];
        index += 1;
        if !matches!(code, 'B' | 'b' | 'H' | 'h' | 'I' | 'i' | 'x' | '?') {
            return Err(format!("unsupported struct code {code:?} in {form}"));
        }
        fields.push(Field {
            code,
            count: if saw_digit { count } else { 1 },
        });
    }
    Ok(fields)
}

fn push_struct_field(out: &mut Vec<u8>, code: char, value: i64) -> CResult<()> {
    match code {
        'B' => push_number(out, "u8", value),
        'b' => push_number(out, "s8", value),
        'H' => push_number(out, "u16", value),
        'h' => push_number(out, "s16", value),
        'I' => push_number(out, "u32", value),
        'i' => push_number(out, "s32", value),
        '?' => {
            out.push(u8::from(value != 0));
            Ok(())
        }
        'x' => {
            out.push(0);
            Ok(())
        }
        other => Err(format!("unsupported struct code {other:?}")),
    }
}

pub(crate) fn widened(section: &Section, element: usize) -> CResult<Section> {
    if section.element == element {
        return Ok(section.clone());
    }
    if section.element > element || !section.name.ends_with("_names") {
        return Err(format!(
            "{}: {} and {} bytes for each",
            section.name, section.element, element
        ));
    }
    let pad = element - section.element;
    let mut data = Vec::with_capacity(section.count * element);
    for chunk in section.data.chunks_exact(section.element) {
        data.extend_from_slice(chunk);
        data.extend(std::iter::repeat_n(NO_LETTER, pad));
    }
    Ok(Section {
        name: section.name.clone(),
        element,
        count: section.count,
        data,
    })
}

/// The restored script's sections, each of the form of the English one it stands for.
pub fn restored_beside(
    sections: &[(u32, Section)],
    restored: &Pack,
) -> CResult<Vec<(u32, Section)>> {
    let forms: std::collections::HashMap<&str, usize> = sections
        .iter()
        .filter(|(language, _)| *language == BOTH || *language == ENGLISH)
        .map(|(_, section)| (section.name.as_str(), section.element))
        .collect();
    let mut out = Vec::new();
    for section in &restored.sections {
        let element = *forms
            .get(section.name.as_str())
            .ok_or_else(|| format!("nothing in English is called {}", section.name))?;
        out.push((RESTORED, widened(section, element)?));
    }
    Ok(out)
}

/// Merges the English and Japanese packs into the ordered CTDATA sections.
pub fn merged(english: &Pack, japanese: &Pack) -> CResult<Vec<(u32, Section)>> {
    let mut others = std::collections::HashMap::new();
    for section in &japanese.sections {
        others.insert(section.name.clone(), section);
    }
    let mut sections = Vec::new();
    for section in &english.sections {
        let name = &section.name;
        let other = others.get(name).copied().unwrap_or(section);
        if japanese.shared_japanese.contains(name) || english.shared_japanese.contains(name) {
            sections.push((BOTH, other.clone()));
        } else if english.shared.contains(name) || section == other {
            sections.push((BOTH, section.clone()));
        } else {
            let element = section.element.max(other.element);
            sections.push((ENGLISH, widened(section, element)?));
            sections.push((JAPANESE, widened(other, element)?));
        }
    }
    let english_names: HashSet<&String> = english.sections.iter().map(|section| &section.name).collect();
    for section in &japanese.sections {
        if !english_names.contains(&section.name) {
            sections.push((BOTH, section.clone()));
        }
    }
    Ok(sections)
}

pub fn write_sections(
    path: &Path,
    sections: &[(u32, Section)],
    restored: Option<&[(u32, Section)]>,
) -> CResult<usize> {
    let mut all: Vec<(u32, Section)> = sections.to_vec();
    if let Some(restored) = restored {
        let forms: std::collections::HashMap<String, usize> = sections
            .iter()
            .filter(|(language, _)| *language == BOTH || *language == ENGLISH)
            .map(|(_, section)| (section.name.clone(), section.element))
            .collect();
        for (_, section) in restored {
            let element = *forms
                .get(&section.name)
                .ok_or_else(|| format!("nothing in English is called {}", section.name))?;
            all.push((RESTORED, widened(section, element)?));
        }
    }
    let head = 24 + (NAME_BYTES + 20) * all.len();
    let first = head.div_ceil(ALIGNMENT) * ALIGNMENT;
    let mut table = Vec::new();
    let mut body = Vec::new();
    let mut at = first;
    for (language, section) in &all {
        let mut name_bytes = [0u8; NAME_BYTES];
        let n = section.name.len().min(NAME_BYTES - 1);
        name_bytes[..n].copy_from_slice(&section.name.as_bytes()[..n]);
        table.extend_from_slice(&name_bytes);
        table.extend_from_slice(&language.to_le_bytes());
        table.extend_from_slice(&(section.element as u32).to_le_bytes());
        table.extend_from_slice(&(section.count as u32).to_le_bytes());
        table.extend_from_slice(&(at as u32).to_le_bytes());
        table.extend_from_slice(&(section.data.len() as u32).to_le_bytes());
        body.extend_from_slice(&section.data);
        let pad = (ALIGNMENT - section.data.len() % ALIGNMENT) % ALIGNMENT;
        body.extend(std::iter::repeat_n(0u8, pad));
        at += section.data.len() + pad;
    }
    let mut file = Vec::with_capacity(at);
    file.extend_from_slice(b"CTDATA");
    file.extend_from_slice(&[0, 0]);
    file.extend_from_slice(&FORMAT.to_le_bytes());
    file.extend_from_slice(&0u32.to_le_bytes());
    file.extend_from_slice(&(all.len() as u32).to_le_bytes());
    file.extend_from_slice(&(at as u32).to_le_bytes());
    file.extend_from_slice(&table);
    file.resize(first, 0);
    file.extend_from_slice(&body);
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|error| format!("{}: {error}", parent.display()))?;
    }
    std::fs::write(path, &file).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(all.len())
}

/// Reads a CTDATA container back into language-labelled sections (`pack.read`).
pub fn read(path: &Path) -> CResult<Vec<(u32, Section)>> {
    let file = std::fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    let magic = file.get(..8).ok_or_else(|| "short CTDATA header".to_owned())?;
    if magic != b"CTDATA\0\0" {
        return Err(format!("{}: not of this form", path.display()));
    }
    let form = crate::convert::bytes::read_u32(&file, 8)?;
    let count = crate::convert::bytes::read_u32(&file, 16)?;
    let size = crate::convert::bytes::read_u32(&file, 20)?;
    if form != FORMAT || usize::try_from(size).ok() != Some(file.len()) {
        return Err(format!("{}: not of this form", path.display()));
    }
    let mut sections = Vec::new();
    for number in 0..usize::try_from(count).map_err(|_| "too many sections")? {
        let at = 24usize
            .checked_add(
                number
                    .checked_mul(NAME_BYTES + 20)
                    .ok_or_else(|| "section table overflow".to_owned())?,
            )
            .ok_or_else(|| "section table overflow".to_owned())?;
        let header = file
            .get(at..at + NAME_BYTES + 20)
            .ok_or_else(|| "short section table".to_owned())?;
        let name_end = header
            .get(..NAME_BYTES)
            .and_then(|name| name.iter().position(|byte| *byte == 0))
            .unwrap_or(NAME_BYTES);
        let name = std::str::from_utf8(
            header
                .get(..name_end)
                .ok_or_else(|| "short section name".to_owned())?,
        )
        .map_err(|_| "section name is not ASCII".to_owned())?
        .to_owned();
        let language = crate::convert::bytes::read_u32(header, NAME_BYTES)?;
        let element = usize::try_from(crate::convert::bytes::read_u32(
            header,
            NAME_BYTES + 4,
        )?)
        .map_err(|_| "bad section element")?;
        let elements = usize::try_from(crate::convert::bytes::read_u32(
            header,
            NAME_BYTES + 8,
        )?)
        .map_err(|_| "bad section count")?;
        let body_at = usize::try_from(crate::convert::bytes::read_u32(
            header,
            NAME_BYTES + 12,
        )?)
        .map_err(|_| "bad section offset")?;
        let body_size = usize::try_from(crate::convert::bytes::read_u32(
            header,
            NAME_BYTES + 16,
        )?)
        .map_err(|_| "bad section size")?;
        let data = file
            .get(body_at..body_at.saturating_add(body_size))
            .ok_or_else(|| format!("{name}: section outside the file"))?
            .to_vec();
        sections.push((
            language,
            Section {
                name,
                element,
                count: elements,
                data,
            },
        ));
    }
    Ok(sections)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_records_and_merges_sections() {
        let mut pack = Pack::new();
        pack.records("rows", "BBH2x", &[[1, 2, 0x1234], [3, 4, 0x5678]])
            .expect("records");
        assert_eq!(pack.data("rows").expect("data").len(), 12);
        let mut jp = pack.clone();
        jp.change("rows", &[9; 12]).expect("change");
        let merged = merged(&pack, &jp).expect("merged");
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].0, ENGLISH);
        assert_eq!(merged[1].0, JAPANESE);
    }

    #[test]
    fn blocks_round_trip_and_widened_names() {
        let mut pack = Pack::new();
        pack.blocks("messages", &[vec![1, 2], vec![3, 4, 5]])
            .expect("blocks");
        let blocks = pack.blocks_of("messages").expect("blocks_of");
        assert_eq!(blocks, vec![vec![1, 2], vec![3, 4, 5]]);
        pack.raw("thing_names", &[1, 2, 3, 4], 2).expect("names");
        let names = pack
            .sections
            .iter()
            .find(|section| section.name == "thing_names")
            .expect("names section");
        let wide = widened(names, 3).expect("widen");
        assert_eq!(wide.data, vec![1, 2, 0xFF, 3, 4, 0xFF]);
    }

    #[test]
    fn written_file_parses_with_the_game_data_reader() {
        let mut pack = Pack::new();
        pack.numbers_u16("values", &[0x1234, 0x5678])
            .expect("values");
        pack.blocks("messages", &[vec![1, 2], vec![3, 4, 5]])
            .expect("blocks");
        let sections = merged(&pack, &pack).expect("merged");
        assert_eq!(sections.len(), 3);
        let dir = std::env::temp_dir().join(format!(
            "chronotrigger-rs-pack-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("game.dat");
        let count = write_sections(&path, &sections, None).expect("write");
        assert_eq!(count, 3);
        let bytes = std::fs::read(&path).expect("read");
        let data = crate::data::Data::from_bytes(bytes).expect("game data reader");
        assert_eq!(data.header().sections, 3);
        let values = data
            .records::<u16>("values", 2)
            .expect("values section");
        assert_eq!(values, vec![0x1234, 0x5678]);
        let blocks = data.blocks("messages", 2).expect("messages");
        assert_eq!(blocks.get(0), Some(&[1u8, 2][..]));
        assert_eq!(blocks.get(1), Some(&[3u8, 4, 5][..]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
