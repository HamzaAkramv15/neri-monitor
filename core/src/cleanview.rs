//! The Cleanup page without a window: what is selected, what a "Move to Trash" will do, doing it, and keeping the scan result in step. Both front-ends call this.
//! Nothing is ever deleted for good: everything goes to the Trash and can be restored from there.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::cleanup::{self, CacheAction, DupGroup, ScanState};

/// what the person agreed to (shown before it is done)
#[derive(Clone, Debug, PartialEq)]
pub struct Pending {
    /// (path, move only the contents)
    pub items: Vec<(PathBuf, bool)>,
    pub bytes: u64,
}

/// what happened
#[derive(Debug, Default, PartialEq)]
pub struct Outcome {
    pub ok: usize,
    pub failed: Vec<String>,
}

/// the files of a duplicate set to select, keeping one: files are sorted oldest first, so "keep the oldest" keeps the first
pub fn extras(g: &DupGroup, keep_oldest: bool) -> Vec<PathBuf> {
    if g.files.is_empty() {
        return vec![];
    }
    let keep = if keep_oldest { 0 } else { g.files.len() - 1 };
    g.files.iter().enumerate().filter(|(i, _)| *i != keep).map(|(_, f)| f.path.clone()).collect()
}

/// the size of a selection (a file listed twice, as a big file and in a duplicate set, counts once)
pub fn selected_bytes(s: &ScanState, sel: &BTreeSet<PathBuf>) -> u64 {
    let mut seen: BTreeSet<&PathBuf> = BTreeSet::new();
    let mut b = 0u64;
    for f in &s.files {
        if sel.contains(&f.path) && seen.insert(&f.path) {
            b += f.size;
        }
    }
    for g in &s.dups {
        for f in &g.files {
            if sel.contains(&f.path) && seen.insert(&f.path) {
                b += f.size;
            }
        }
    }
    for c in &s.caches {
        if sel.contains(&c.path) && seen.insert(&c.path) {
            b += c.size;
        }
    }
    b
}

/// the plan for a selection: a cache folder marked "contents to Trash" keeps the folder itself
pub fn plan(s: &ScanState, sel: &BTreeSet<PathBuf>) -> Pending {
    let items = sel.iter().map(|p| (p.clone(), s.caches.iter().any(|c| &c.path == p && c.action == CacheAction::ContentsToTrash))).collect();
    Pending { items, bytes: selected_bytes(s, sel) }
}

/// take what was moved out of the scan result, so the lists do not show it any more
pub fn prune(s: &mut ScanState, removed: &[PathBuf]) {
    s.files.retain(|f| !removed.iter().any(|r| f.path.starts_with(r)));
    for g in s.dups.iter_mut() {
        g.files.retain(|f| !removed.iter().any(|r| f.path.starts_with(r)));
    }
    s.dups.retain(|g| g.files.len() > 1);
    s.caches.retain(|c| !removed.contains(&c.path));
}

/// move the planned items to the Trash (each one is checked by `cleanup::trash`, which refuses what is not safe) and update the scan result
pub fn apply(s: &mut ScanState, p: &Pending) -> Outcome {
    let mut out = Outcome::default();
    let mut removed: Vec<PathBuf> = vec![];
    for (path, contents) in &p.items {
        if *contents {
            if let Ok(rd) = std::fs::read_dir(path) {
                for e in rd.flatten() {
                    match cleanup::trash(&e.path()) {
                        Ok(_) => out.ok += 1,
                        Err(e) => out.failed.push(e),
                    }
                }
            }
            removed.push(path.clone());
        } else {
            match cleanup::trash(path) {
                Ok(_) => {
                    out.ok += 1;
                    removed.push(path.clone());
                }
                Err(e) => out.failed.push(e),
            }
        }
    }
    prune(s, &removed);
    out
}

/// "2024-05-17" from a unix time
pub fn ymd(epoch: u64) -> String {
    let z = (epoch / 86400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    format!("{:04}-{:02}-{:02}", if m <= 2 { y + 1 } else { y }, m, d)
}

/// how long ago: the English template and the number to put in it
pub fn age(now: u64, epoch: u64) -> (&'static str, String) {
    let d = now.saturating_sub(epoch) / 86400;
    match d {
        0 => ("today", String::new()),
        1 => ("yesterday", String::new()),
        2..=29 => ("{} days ago", d.to_string()),
        30..=364 => ("{} months ago", (d / 30).to_string()),
        _ => ("{} years ago", format!("{:.1}", d as f32 / 365.0)),
    }
}

/// a path with the home folder written as ~
pub fn short_path(p: &str) -> String {
    let h = cleanup::home().to_string_lossy().into_owned();
    match p.strip_prefix(&h) {
        Some(r) => format!("~{r}"),
        None => p.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cleanup::{CacheItem, FileEntry, FileKind};

    fn fe(p: &str, size: u64) -> FileEntry {
        FileEntry { path: PathBuf::from(p), size, modified: 0, kind: FileKind::Other, inode: 0 }
    }

    fn scan() -> ScanState {
        ScanState {
            files: vec![fe("/h/a.bin", 100), fe("/h/b.bin", 50)],
            dups: vec![DupGroup { size: 50, files: vec![fe("/h/b.bin", 50), fe("/h/c.bin", 50), fe("/h/d.bin", 50)], fingerprint: "x".into() }],
            caches: vec![CacheItem { label: "Cache".into(), path: PathBuf::from("/h/.cache/x"), size: 1000, note: String::new(), safe: true, action: CacheAction::ContentsToTrash }],
            ..Default::default()
        }
    }

    #[test]
    fn duplicates_keep_one_and_a_file_counts_once() {
        let s = scan();
        assert_eq!(extras(&s.dups[0], true), vec![PathBuf::from("/h/c.bin"), PathBuf::from("/h/d.bin")], "the oldest is kept");
        assert_eq!(extras(&s.dups[0], false), vec![PathBuf::from("/h/b.bin"), PathBuf::from("/h/c.bin")], "the newest is kept");
        let sel: BTreeSet<PathBuf> = ["/h/b.bin", "/h/a.bin", "/h/.cache/x"].iter().map(PathBuf::from).collect();
        assert_eq!(selected_bytes(&s, &sel), 100 + 50 + 1000, "b.bin is in two lists and is counted once");
    }

    #[test]
    fn the_plan_marks_cache_contents_and_the_prune_forgets_what_moved() {
        let mut s = scan();
        let sel: BTreeSet<PathBuf> = ["/h/c.bin", "/h/.cache/x"].iter().map(PathBuf::from).collect();
        let p = plan(&s, &sel);
        assert_eq!(p.items.len(), 2);
        assert!(p.items.iter().any(|(path, contents)| path == &PathBuf::from("/h/.cache/x") && *contents));
        assert!(p.items.iter().any(|(path, contents)| path == &PathBuf::from("/h/c.bin") && !*contents));
        prune(&mut s, &[PathBuf::from("/h/c.bin"), PathBuf::from("/h/d.bin")]);
        assert!(s.dups.is_empty(), "a set with one file left is not a duplicate any more");
        prune(&mut s, &[PathBuf::from("/h/.cache/x")]);
        assert!(s.caches.is_empty());
        assert_eq!(s.files.len(), 2);
    }

    #[test]
    fn the_systems_own_folders_are_refused_before_anything_is_moved() {
        // only the check is run here, never the move
        assert!(cleanup::safe_to_trash(std::path::Path::new("/")).is_err());
        assert!(cleanup::safe_to_trash(std::path::Path::new("/etc")).is_err());
    }

    #[test]
    fn dates_read_right() {
        assert_eq!(ymd(0), "1970-01-01");
        assert_eq!(ymd(1_700_000_000), "2023-11-14");
        assert_eq!(age(100_000, 100_000).0, "today");
        assert_eq!(age(200_000, 100_000).0, "yesterday");
        assert_eq!(age(86400 * 10, 0), ("{} days ago", "10".into()));
        assert_eq!(age(86400 * 90, 0), ("{} months ago", "3".into()));
    }
}
