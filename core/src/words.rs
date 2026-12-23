//! The words both front-ends use for the same facts: how loaded something is, the sentence under the verdict, the memory verdict, the first sentence of an explanation.
//! No colours here: a word comes with a severity and each front-end paints it.

use crate::data::Snapshot;
use crate::diagnostics::{MemPressure, Sev, Verdict};
use crate::i18n::{tr, trf};
use crate::memstate::{self, MemInput, MemVerdict};
use crate::state::History;

/// ONE vocabulary for how much of the computer something uses, everywhere (Overview, Processes, Performance): resting, light, moderate, heavy.
/// `pct` is the share of the whole computer's processing power, 0 to 100.
pub fn load_word(pct: f32) -> (&'static str, Sev) {
    if pct < 3.0 {
        ("resting", Sev::Good)
    } else if pct < 20.0 {
        ("light", Sev::Good)
    } else if pct < 50.0 {
        ("moderate", Sev::Warn)
    } else {
        ("heavy", Sev::Bad)
    }
}

/// the same four words, capitalised, for a tile's headline
pub fn load_word_cap(pct: f32) -> &'static str {
    match load_word(pct).0 {
        "resting" => "Resting",
        "light" => "Light",
        "moderate" => "Moderate",
        _ => "Heavy",
    }
}

/// the sentence under the verdict, in the current language: what is the matter (the findings that cause it) or that nothing needs doing
pub fn verdict_sub(v: &Verdict) -> String {
    match v.sev {
        Sev::Good if v.notes == 0 => tr("Everything we looked at is in a normal range.").to_string(),
        Sev::Good | Sev::Note => trf("{} small thing(s) are worth knowing about. Nothing needs doing.", &[&v.notes.to_string()]),
        _ => {
            let why: Vec<String> = v.reasons.iter().map(|r| tr(&r.1).to_lowercase()).collect();
            trf("Because: {}.", &[&why.join("; ")])
        }
    }
}

/// the shared memory verdict for the live numbers: what every page shows about "is memory a problem" comes from here
pub fn memory_verdict(s: &Snapshot, hist: &History) -> MemVerdict {
    memstate::assess(&MemInput {
        total: s.mem_total,
        available: s.mem_avail,
        swap_total: s.swap_total,
        swap_used: s.swap_used,
        pressure: MemPressure { swap_out_bps: s.swap_out_bps.map(|_| History::avg(&hist.swap_out, 30)), psi_some: s.psi_mem.map(|p| p.0), psi_full: s.psi_mem.map(|p| p.1) },
    })
}

/// the first sentence of an explanation: a beginner needs what is the matter, not the command that fixes it
pub fn first_sentence(s: &str) -> String {
    let t = s.trim();
    let mut end = t.len();
    for (i, _) in t.match_indices(|c| c == '.' || c == '!' || c == '?') {
        let rest = &t[i + 1..];
        if rest.is_empty() || rest.starts_with(' ') {
            end = i + 1;
            break;
        }
    }
    t[..end].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_load_words_have_their_edges() {
        assert_eq!(load_word(0.0).0, "resting");
        assert_eq!(load_word(2.9).0, "resting");
        assert_eq!(load_word(3.0).0, "light");
        assert_eq!(load_word(19.9).0, "light");
        assert_eq!(load_word(20.0), ("moderate", Sev::Warn));
        assert_eq!(load_word(50.0), ("heavy", Sev::Bad));
        assert_eq!(load_word_cap(75.0), "Heavy");
        assert_eq!(load_word_cap(1.0), "Resting");
    }

    #[test]
    fn the_first_sentence_stops_at_a_full_stop_followed_by_a_space() {
        assert_eq!(first_sentence("Disk is full. Run df -h."), "Disk is full.");
        assert_eq!(first_sentence("  Version 1.2 is old! Update.  "), "Version 1.2 is old!");
        assert_eq!(first_sentence("no stop"), "no stop");
        assert_eq!(first_sentence("ends here."), "ends here.");
        assert_eq!(first_sentence(""), "");
    }

    #[test]
    fn a_good_verdict_with_no_notes_says_so() {
        let v = Verdict { sev: Sev::Good, score: 100, word: "Good", head: "", sub: String::new(), reasons: vec![], notes: 0 };
        // the language is a process-wide setting other tests change, so compare with the same lookup
        assert_eq!(verdict_sub(&v), tr("Everything we looked at is in a normal range."));
    }
}
