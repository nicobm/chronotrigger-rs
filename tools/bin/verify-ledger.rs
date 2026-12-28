//! Verification ledger generator and validator.
//!
//! Reads the TSV tables under `tools/verify-ledger/` and produces the marker
//! block in `README.md` and `docs/VERIFICATION_LEDGER.md`. Evidence entries of
//! the form `test:<file>::<test_name>` must point at an existing file
//! containing that test function (or a `#[cfg(test)]` module where named);
//! `-` marks an honest uncovered scenario.

use std::fs;
use std::path::Path;
use std::process::ExitCode;

const START: &str = "<!-- VERIFY-LEDGER:START -->";
const END: &str = "<!-- VERIFY-LEDGER:END -->";

#[allow(dead_code)]
#[derive(Clone, Debug)]
struct Row {
    name: String,
    category: String,
    evidence: String,
    notes: String,
}

fn read_tsv(path: &Path, header: &str) -> Result<Vec<Row>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut rows = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if index == 0 {
            if line.trim() != header {
                return Err(format!("{}: bad header", path.display()));
            }
            continue;
        }
        if line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() != 4 {
            return Err(format!(
                "{}:{}: expected 4 fields",
                path.display(),
                index + 1
            ));
        }
        rows.push(Row {
            name: parts[0].trim().to_owned(),
            category: parts[1].trim().to_owned(),
            evidence: parts[2].trim().to_owned(),
            notes: parts[3].trim().to_owned(),
        });
    }
    Ok(rows)
}

fn check_evidence(evidence: &str) -> Result<bool, String> {
    if evidence == "-" {
        return Ok(false);
    }
    let Some(rest) = evidence.strip_prefix("test:") else {
        return Err(format!("unknown evidence kind: {evidence}"));
    };
    let Some((file, test_name)) = rest.split_once("::") else {
        return Err(format!("bad test evidence (need file::test): {evidence}"));
    };
    let text = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    if !text.contains(test_name) {
        return Err(format!("{file}: test {test_name} not found"));
    }
    Ok(true)
}

fn render(formats: &[Row], scenarios: &[Row]) -> Result<String, String> {
    let mut covered_formats = 0usize;
    for row in formats {
        if check_evidence(&row.evidence)? {
            covered_formats += 1;
        }
    }
    let mut covered_scenarios = 0usize;
    let mut headless = 0usize;
    let mut headless_total = 0usize;
    let mut live = 0usize;
    let mut live_total = 0usize;
    for row in scenarios {
        let kind = row.category.as_str();
        if kind == "headless" {
            headless_total += 1;
        } else if kind == "live" {
            live_total += 1;
        }
        if check_evidence(&row.evidence)? {
            covered_scenarios += 1;
            if kind == "headless" {
                headless += 1;
            } else if kind == "live" {
                live += 1;
            }
        }
    }
    let pct = |part: usize, total: usize| -> String {
        if total == 0 {
            String::from("0.00%")
        } else {
            format!("{:.2}%", part as f64 * 100.0 / total as f64)
        }
    };
    let mut text = String::new();
    text.push_str(START);
    text.push_str("\n| Metric | Covered | Required | Coverage |\n");
    text.push_str("| :--- | ---: | ---: | ---: |\n");
    text.push_str(&format!(
        "| Golden format / pipeline checks | {covered_formats} | {} | {} |\n",
        formats.len(),
        pct(covered_formats, formats.len())
    ));
    text.push_str(&format!(
        "| Headless scenarios | {headless} | {headless_total} | {} |\n",
        pct(headless, headless_total)
    ));
    text.push_str(&format!(
        "| Live-asset scenarios | {live} | {live_total} | {} |\n",
        pct(live, live_total)
    ));
    text.push_str(&format!(
        "| All required scenarios | {covered_scenarios} | {} | {} |\n",
        scenarios.len(),
        pct(covered_scenarios, scenarios.len())
    ));
    text.push_str(END);
    Ok(text)
}

fn replace_marker(path: &Path, marker: &str) -> Result<bool, String> {
    let content = if path.is_file() {
        fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?
    } else {
        String::from("# Verification ledger\n\n")
    };
    let Some(start) = content.find(START) else {
        return Err(format!("{}: missing {START}", path.display()));
    };
    let Some(end) = content.find(END) else {
        return Err(format!("{}: missing {END}", path.display()));
    };
    if end < start {
        return Err(format!("{}: markers out of order", path.display()));
    }
    let before = &content[..start];
    let after = content[end + END.len()..].trim_start_matches('\n');
    let new_content = format!("{before}{marker}\n{after}");
    let old_content = fs::read_to_string(path).unwrap_or_default();
    if new_content == old_content {
        return Ok(false);
    }
    fs::write(path, new_content).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(true)
}

fn differs(path: &Path, marker: &str) -> Result<bool, String> {
    let content = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let Some(start) = content.find(START) else {
        return Err(format!("{}: missing {START}", path.display()));
    };
    let Some(end) = content.find(END) else {
        return Err(format!("{}: missing {END}", path.display()));
    };
    if end < start {
        return Err(format!("{}: markers out of order", path.display()));
    }
    Ok(content[start..end + END.len()].trim_end() != marker.trim_end())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mode = args.first().map(String::as_str).unwrap_or("--check");
    let formats = read_tsv(
        Path::new("tools/verify-ledger/formats.tsv"),
        "format\tfamily\tevidence\tnotes",
    )?;
    let scenarios = read_tsv(
        Path::new("tools/verify-ledger/scenarios.tsv"),
        "scenario\tkind\tevidence\tnotes",
    )?;
    let marker = render(&formats, &scenarios)?;
    let doc_path = Path::new("docs/VERIFICATION_LEDGER.md");
    let readme_path = Path::new("README.md");
    match mode {
        "--write" => {
            let doc = replace_marker(doc_path, &marker)?;
            let readme = replace_marker(readme_path, &marker)?;
            println!("verify-ledger: wrote ledger (doc changed: {doc}, readme changed: {readme})");
        }
        "--check" => {
            if differs(doc_path, &marker)? {
                return Err(format!("{} is stale; run verify-ledger --write", doc_path.display()));
            }
            if differs(readme_path, &marker)? {
                return Err(format!("{} is stale; run verify-ledger --write", readme_path.display()));
            }
            println!("verify-ledger: ok");
        }
        other => return Err(format!("unknown argument: {other}")),
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("verify-ledger: {error}");
            ExitCode::FAILURE
        }
    }
}
