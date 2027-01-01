//! Translation ledger generator and validator.
//!
//! The reference snapshot (`tools/port-ledger/reference.csv`) covers every C
//! translation unit under `native/ct/src` of the pinned upstream repository.
//! `ledger.tsv` maps those files to Rust targets and conservative statuses.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const START: &str = "<!-- PORT-LEDGER:START -->";
const END: &str = "<!-- PORT-LEDGER:END -->";

#[derive(Clone, Debug)]
struct RefFile {
    module: String,
    bytes: u64,
    lines: u64,
}

#[derive(Clone, Debug)]
struct LedgerRow {
    module: String,
    targets: Vec<String>,
    status: String,
    notes: String,
}

fn collect_c_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_c_files(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("c") {
            out.push(path);
        }
    }
    Ok(())
}

fn scan_reference(reference: &Path) -> Result<Vec<RefFile>, String> {
    let src = reference.join("src");
    let root = if src.is_dir() { src } else { reference.to_path_buf() };
    let mut files = Vec::new();
    collect_c_files(&root, &mut files)?;
    files.sort();
    let mut out = Vec::new();
    for file in files {
        let rel = file
            .strip_prefix(&root)
            .map_err(|e| format!("{}: {e}", file.display()))?;
        let module = format!("native/ct/src/{}", rel.to_string_lossy().replace('\\', "/"));
        let bytes = fs::metadata(&file)
            .map_err(|e| format!("{}: {e}", file.display()))?
            .len();
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let lines = text.lines().count() as u64;
        out.push(RefFile {
            module,
            bytes,
            lines,
        });
    }
    if out.is_empty() {
        return Err(format!("no C files under {}", root.display()));
    }
    Ok(out)
}

fn write_reference_csv(path: &Path, files: &[RefFile]) -> Result<(), String> {
    let mut text = String::from("module,bytes,lines\n");
    for file in files {
        writeln!(text, "{},{},{}", file.module, file.bytes, file.lines)
            .map_err(|e| e.to_string())?;
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_reference_csv(path: &Path) -> Result<Vec<RefFile>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if index == 0 {
            if line.trim() != "module,bytes,lines" {
                return Err(format!("{}: bad header", path.display()));
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        let mut parts = line.split(',');
        let module = parts.next().ok_or_else(|| format!("line {index}: missing module"))?;
        let bytes = parts
            .next()
            .ok_or_else(|| format!("line {index}: missing bytes"))?
            .parse::<u64>()
            .map_err(|e| format!("line {index}: {e}"))?;
        let lines = parts
            .next()
            .ok_or_else(|| format!("line {index}: missing lines"))?
            .parse::<u64>()
            .map_err(|e| format!("line {index}: {e}"))?;
        rows.push(RefFile {
            module: module.to_owned(),
            bytes,
            lines,
        });
    }
    Ok(rows)
}

fn read_ledger(path: &Path) -> Result<Vec<LedgerRow>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if index == 0 {
            if line.trim() != "module\trust_targets\tstatus\tnotes" {
                return Err(format!("{}: bad header", path.display()));
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() != 4 {
            return Err(format!("{}:{}: expected 4 tab-separated fields", path.display(), index + 1));
        }
        let targets = if parts[1] == "-" {
            Vec::new()
        } else {
            parts[1]
                .split(';')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        };
        rows.push(LedgerRow {
            module: parts[0].trim().to_owned(),
            targets,
            status: parts[2].trim().to_owned(),
            notes: parts[3].trim().to_owned(),
        });
    }
    Ok(rows)
}

fn target_has_test(path: &str) -> Result<bool, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Ok(text.contains("#[test]") || text.contains("#[cfg(test)]"))
}

#[derive(Default)]
struct Totals {
    total_bytes: u64,
    total_lines: u64,
    excluded_bytes: u64,
    excluded_lines: u64,
    enhanced_bytes: u64,
    enhanced_lines: u64,
    core_bytes: u64,
    core_lines: u64,
    present_bytes: u64,
    verified_bytes: u64,
    verified_lines: u64,
    warnings: Vec<String>,
}

fn validate(reference: &[RefFile], ledger: &[LedgerRow]) -> Result<Totals, String> {
    let ref_map: BTreeMap<&str, &RefFile> =
        reference.iter().map(|file| (file.module.as_str(), file)).collect();
    let mut seen = HashSet::new();
    let mut totals = Totals::default();
    for row in ledger {
        let Some(file) = ref_map.get(row.module.as_str()) else {
            return Err(format!("ledger module not in reference: {}", row.module));
        };
        if !seen.insert(row.module.as_str()) {
            return Err(format!("ledger module listed twice: {}", row.module));
        }
        match row.status.as_str() {
            "verified" | "ported" | "partial" => {
                if row.targets.is_empty() {
                    return Err(format!("{}: {} needs Rust target(s)", row.module, row.status));
                }
                let mut any_test = false;
                for target in &row.targets {
                    if !Path::new(target).is_file() {
                        return Err(format!("{}: target missing: {target}", row.module));
                    }
                    if row.status == "verified" && target_has_test(target)? {
                        any_test = true;
                    }
                }
                if row.status == "verified" && !any_test {
                    return Err(format!(
                        "{}: verified requires a mapped target with #[test] or #[cfg(test)]",
                        row.module
                    ));
                }
                if row.status == "partial" && row.notes.is_empty() {
                    totals.warnings.push(format!("{}: partial without notes", row.module));
                }
                totals.present_bytes += file.bytes;
                if row.status == "verified" {
                    totals.verified_bytes += file.bytes;
                    totals.verified_lines += file.lines;
                }
            }
            "excluded" => {
                if !row.targets.is_empty() {
                    return Err(format!("{}: excluded must use - as target", row.module));
                }
                if row.notes.is_empty() {
                    return Err(format!("{}: excluded needs a reason in notes", row.module));
                }
                totals.excluded_bytes += file.bytes;
                totals.excluded_lines += file.lines;
            }
            "enhanced" => {
                if row.targets.is_empty() {
                    return Err(format!("{}: enhanced needs Rust target(s)", row.module));
                }
                for target in &row.targets {
                    if !Path::new(target).is_file() {
                        return Err(format!("{}: target missing: {target}", row.module));
                    }
                }
                if row.notes.is_empty() {
                    return Err(format!("{}: enhanced needs a scope note", row.module));
                }
                totals.enhanced_bytes += file.bytes;
                totals.enhanced_lines += file.lines;
            }
            other => return Err(format!("{}: unknown status {other}", row.module)),
        }
    }
    for file in reference {
        totals.total_bytes += file.bytes;
        totals.total_lines += file.lines;
    }
    totals.core_bytes = totals.total_bytes - totals.excluded_bytes - totals.enhanced_bytes;
    totals.core_lines = totals.total_lines - totals.excluded_lines - totals.enhanced_lines;
    Ok(totals)
}

fn percent(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        part as f64 * 100.0 / total as f64
    }
}

fn render_marker(reference: &[RefFile], ledger: &[LedgerRow]) -> Result<String, String> {
    let totals = validate(reference, ledger)?;
    let total_bytes = totals.total_bytes;
    let total_lines = totals.total_lines;
    let mut mapped_lines = 0u64;
    let verified_lines = totals.verified_lines;
    let ref_map: BTreeMap<&str, &RefFile> =
        reference.iter().map(|file| (file.module.as_str(), file)).collect();
    let mut by_area: BTreeMap<String, (u64, u64, u64, u64)> = BTreeMap::new();
    for row in ledger {
        if let Some(file) = ref_map.get(row.module.as_str()) {
            let area = row
                .module
                .strip_prefix("native/ct/src/")
                .and_then(|rest| rest.split('/').next())
                .unwrap_or("other")
                .to_owned();
            let entry = by_area.entry(area).or_insert((0, 0, 0, 0));
            entry.0 += file.bytes;
            match row.status.as_str() {
                "verified" | "ported" | "partial" => {
                    mapped_lines += file.lines;
                    if row.status == "verified" {
                        entry.1 += file.bytes;
                    }
                }
                "enhanced" => entry.2 += file.bytes,
                "excluded" => entry.3 += file.bytes,
                _ => {}
            }
        }
    }
    let mut text = String::new();
    writeln!(text, "{START}").map_err(|e| e.to_string())?;
    writeln!(text, "| Measure | Reference C bytes | Reference C lines | Coverage |").map_err(|e| e.to_string())?;
    writeln!(text, "| :--- | ---: | ---: | ---: |").map_err(|e| e.to_string())?;
    writeln!(
        text,
        "| Reference runtime C files (`native/ct/src/**/*.c`) | {total_bytes} | {total_lines} | 100.00% |"
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        text,
        "| Rust implementation present (SNES core, verified + ported + partial) | {} / {} | {mapped_lines} / {} | {:.2}% |",
        totals.present_bytes,
        totals.core_bytes,
        totals.core_lines,
        percent(totals.present_bytes, totals.core_bytes)
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        text,
        "| SNES-original core: Rust verified by tests | {} / {} | {verified_lines} / {} | {:.2}% |",
        totals.verified_bytes,
        totals.core_bytes,
        totals.core_lines,
        percent(totals.verified_bytes, totals.core_bytes)
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        text,
        "| Enhanced native extras (kept separate, not part of the SNES target) | {} / {total_bytes} | {} / {total_lines} | {:.2}% |",
        totals.enhanced_bytes,
        totals.enhanced_lines,
        percent(totals.enhanced_bytes, total_bytes)
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        text,
        "| Excluded phone/tablet touch modules (not ported) | {} / {total_bytes} | {} / {total_lines} | {:.2}% |",
        totals.excluded_bytes,
        totals.excluded_lines,
        percent(totals.excluded_bytes, total_bytes)
    )
    .map_err(|e| e.to_string())?;
    writeln!(
        text,
        "\n> Scope: the SNES-original target is the certified SNES behaviour record; it is {:.2}% translated and verified ({} / {} bytes). The {} bytes of enhanced native extras (wide view scenery, pause/quick-save, PlayStation movies and movie enhancement, keyboard typing, native language switch, touch layout metadata) are kept as separate optional modules and are not part of the SNES target. {} bytes of phone/tablet touch overlay modules are not ported. The raw reference total is {total_bytes} bytes. The ledger measures translated reference source, not runtime/playability parity.",
        percent(totals.verified_bytes, totals.core_bytes),
        totals.verified_bytes,
        totals.core_bytes,
        totals.enhanced_bytes,
        totals.excluded_bytes
    )
    .map_err(|e| e.to_string())?;
    if !by_area.is_empty() {
        writeln!(text).map_err(|e| e.to_string())?;
        writeln!(text, "| Area | Reference bytes | SNES core verified | Enhanced extras | Excluded touch |").map_err(|e| e.to_string())?;
        writeln!(text, "| :--- | ---: | ---: | ---: | ---: |").map_err(|e| e.to_string())?;
        for (area, (bytes, verified, enhanced, excluded)) in by_area {
            writeln!(text, "| {area} | {bytes} | {verified} | {enhanced} | {excluded} |").map_err(|e| e.to_string())?;
        }
    }
    for warning in &totals.warnings {
        writeln!(text, "\n> Warning: {warning}").map_err(|e| e.to_string())?;
    }
    writeln!(text, "{END}").map_err(|e| e.to_string())?;
    Ok(text)
}

fn replace_marker(path: &Path, marker: &str, create_header: bool) -> Result<bool, String> {
    let content = if path.is_file() {
        Some(fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?)
    } else if create_header {
        Some(String::new())
    } else {
        return Err(format!("{}: missing file", path.display()));
    };
    let content = content.unwrap_or_default();
    let start = content.find(START);
    let end = content.find(END);
    let (before, after) = match (start, end) {
        (Some(start), Some(end)) if end >= start => {
            let after_start = end + END.len();
            (&content[..start], &content[after_start..])
        }
        (None, None) if create_header => {
            let mut header = String::from("# Translation ledger\n\n");
            header.push_str("This ledger measures the translated C source of the pinned upstream\n");
            header.push_str("`native/ct` game against the Rust port. Percentages are computed by\n");
            header.push_str("`cargo run --release --bin port-ledger` from the reference snapshot and\n");
            header.push_str("`tools/port-ledger/ledger.tsv`.\n\n");
            header.push_str(START);
            header.push('\n');
            header.push_str(END);
            header.push('\n');
            fs::write(path, header).map_err(|e| format!("{}: {e}", path.display()))?;
            return replace_marker(path, marker, false);
        }
        _ => {
            return Err(format!(
                "{}: marker block missing or incomplete ({START} / {END})",
                path.display()
            ));
        }
    };
    let trimmed_after = after.strip_prefix('\n').unwrap_or(after);
    let new_content = format!("{before}{marker}{trimmed_after}");
    if new_content == content && path.is_file() {
        return Ok(false);
    }
    fs::write(path, new_content).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(true)
}

fn differs(path: &Path, marker: &str) -> Result<bool, String> {
    let content = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let start = content
        .find(START)
        .ok_or_else(|| format!("{}: missing {START}", path.display()))?;
    let end = content
        .find(END)
        .ok_or_else(|| format!("{}: missing {END}", path.display()))?;
    if end < start {
        return Err(format!("{}: markers out of order", path.display()));
    }
    let current = &content[start..end + END.len()];
    Ok(current.trim_end() != marker.trim_end())
}

fn run() -> Result<(), String> {
    let root = Path::new(".");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut mode = String::new();
    let mut reference_dir: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--write" => mode = String::from("write"),
            "--check" => mode = String::from("check"),
            "--snapshot-reference" => {
                let dir = args
                    .get(index + 1)
                    .ok_or_else(|| String::from("--snapshot-reference needs a path"))?;
                reference_dir = Some(PathBuf::from(dir));
                index += 1;
            }
            "--reference" => {
                let dir = args
                    .get(index + 1)
                    .ok_or_else(|| String::from("--reference needs a path"))?;
                reference_dir = Some(PathBuf::from(dir));
                index += 1;
                if mode.is_empty() {
                    mode = String::from("reference");
                }
            }
            other => return Err(format!("unknown argument: {other}")),
        }
        index += 1;
    }
    let csv_path = root.join("tools/port-ledger/reference.csv");
    let ledger_path = root.join("tools/port-ledger/ledger.tsv");
    let doc_path = root.join("docs/TRANSLATION_LEDGER.md");
    let readme_path = root.join("README.md");

    if let Some(dir) = reference_dir.as_ref() {
        let scanned = scan_reference(dir)?;
        if mode == "reference" {
            let existing = read_reference_csv(&csv_path)?;
            if existing.len() != scanned.len()
                || existing.iter().zip(&scanned).any(|(a, b)| {
                    a.module != b.module || a.bytes != b.bytes || a.lines != b.lines
                })
            {
                return Err(format!(
                    "reference snapshot differs from {} (re-run --snapshot-reference)",
                    dir.display()
                ));
            }
            println!("port-ledger: reference snapshot matches {} files", scanned.len());
            return Ok(());
        }
        write_reference_csv(&csv_path, &scanned)?;
        println!("port-ledger: wrote {} reference rows", scanned.len());
        return Ok(());
    }

    let reference = read_reference_csv(&csv_path)?;
    let ledger = read_ledger(&ledger_path)?;
    let marker = render_marker(&reference, &ledger)?;
    match mode.as_str() {
        "write" => {
            let changed_doc = replace_marker(&doc_path, &marker, true)?;
            let changed_readme = replace_marker(&readme_path, &marker, false)?;
            println!(
                "port-ledger: wrote ledger (doc changed: {changed_doc}, readme changed: {changed_readme})"
            );
        }
        _ => {
            let totals = validate(&reference, &ledger)?;
            if differs(&doc_path, &marker)? {
                return Err(format!("{} is stale; run port-ledger --write", doc_path.display()));
            }
            if differs(&readme_path, &marker)? {
                return Err(format!("{} is stale; run port-ledger --write", readme_path.display()));
            }
            println!(
                "port-ledger: SNES core {} / {} bytes verified ({:.2}%); enhanced extras {} bytes ({:.2}%); excluded touch {} bytes ({:.2}%); raw reference total {} bytes",
                totals.verified_bytes,
                totals.core_bytes,
                percent(totals.verified_bytes, totals.core_bytes),
                totals.enhanced_bytes,
                percent(totals.enhanced_bytes, totals.total_bytes),
                totals.excluded_bytes,
                percent(totals.excluded_bytes, totals.total_bytes),
                totals.total_bytes
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("port-ledger: {error}");
            ExitCode::FAILURE
        }
    }
}
