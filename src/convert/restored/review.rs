//! `convert/restored/review.py`: the three scripts side by side as files to
//! read, never committed.

use std::collections::HashMap;
use std::path::Path;

use crate::convert::restored::sources::Scripts;
use crate::convert::restored::terms;
use crate::convert::CResult;

pub fn write(scripts: &Scripts, folder: &Path) -> CResult<()> {
    std::fs::create_dir_all(folder)
        .map_err(|error| format!("{}: {error}", folder.display()))?;
    let names = terms::table(&scripts.american, &scripts.ds)?;
    let pattern = terms::pattern_of(&names);
    for (number, texts) in scripts.dialogue.iter().enumerate() {
        let mut seen: HashMap<(String, String, String), usize> = HashMap::new();
        let mut out = String::new();
        for (n, one) in texts.iter().enumerate() {
            let mut mark = if one.places.is_empty() {
                String::from(" never shown")
            } else {
                String::new()
            };
            if let Some((first, last)) = one.choice {
                mark.push_str(&format!(" choice lines {first}-{last}"));
            }
            let three = (
                one.japanese.clone(),
                one.american.clone(),
                one.ds.clone(),
            );
            if let Some(&earlier) = seen.get(&three) {
                out.push_str(&format!("@{n}{mark} the same as {earlier}\n"));
                continue;
            }
            seen.insert(three, n);
            let japanese = one.japanese.replace('\u{3000}', " ");
            let ds = terms::established(&one.ds, &one.american, &names, &pattern);
            out.push_str(&format!(
                "@{n}{mark}\nJ {japanese}\nU {}\nD {ds}\n",
                one.american
            ));
        }
        let path = folder.join(format!("{number:02}.txt"));
        std::fs::write(&path, out).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(())
}
