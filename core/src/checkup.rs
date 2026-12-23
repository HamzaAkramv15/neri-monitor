//! The Check-up page without a window: the checks in the order a person should read them, and the sentence above them.

use crate::diagnostics::{Check, Sev};

/// the word for a severity in a beginner's vocabulary (English; the front-end translates)
pub fn sev_word(s: Sev) -> &'static str {
    match s {
        Sev::Good => "All good",
        Sev::Note => "Worth knowing",
        Sev::Warn => "Needs a look",
        Sev::Bad => "Needs action",
    }
}

/// (the checks that need attention, worst first and in the engine's order among equals; the checks that are fine)
pub fn split(f: &[Check]) -> (Vec<&Check>, Vec<&Check>) {
    let mut attention: Vec<&Check> = f.iter().filter(|c| c.sev != Sev::Good).collect();
    attention.sort_by(|a, b| b.sev.cmp(&a.sev));
    let good = f.iter().filter(|c| c.sev == Sev::Good).collect();
    (attention, good)
}

/// how many things are worth doing (warnings and worse)
pub fn todo_count(f: &[Check]) -> usize {
    f.iter().filter(|c| c.sev >= Sev::Warn).count()
}

/// the sentence under the verdict: (English template, the number to put in it, if any)
pub fn summary(todo: usize) -> (&'static str, Option<usize>) {
    match todo {
        0 => ("We checked your speed, memory, storage, battery, internet and more. Nothing needs your attention.", None),
        1 => ("We checked everything. There is 1 thing worth doing - it is listed below.", None),
        n => ("We checked everything. There are {} things worth doing - they are listed below, most important first.", Some(n)),
    }
}

/// the evidence of a check as plain lines: "label: value (limit) - where it was read"
pub fn evidence_lines(c: &Check) -> Vec<String> {
    c.evidence
        .iter()
        .map(|e| {
            let mut s = format!("{}: {}", e.label, e.value);
            if !e.limit.is_empty() {
                s.push_str(&format!(" ({})", e.limit));
            }
            if !e.source.is_empty() {
                s.push_str(&format!(" - {}", e.source));
            }
            s
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::diagnostics::Ev;

    fn chk(id: &'static str, sev: Sev) -> Check {
        let mut c = crate::diagnostics::run(&Default::default(), &Default::default(), &Default::default(), &Default::default()).into_iter().next().unwrap_or_else(|| panic!("the engine returns checks"));
        c.id = id;
        c.sev = sev;
        c
    }

    #[test]
    fn worst_first_and_the_fine_ones_apart() {
        let f = vec![chk("a", Sev::Good), chk("b", Sev::Note), chk("c", Sev::Bad), chk("d", Sev::Warn)];
        let (att, good) = split(&f);
        assert_eq!(att.iter().map(|c| c.id).collect::<Vec<_>>(), ["c", "d", "b"]);
        assert_eq!(good.len(), 1);
        assert_eq!(todo_count(&f), 2, "a note is worth knowing, not worth doing");
    }

    #[test]
    fn the_summary_counts() {
        assert_eq!(summary(0).1, None);
        assert!(summary(1).0.contains("1 thing"));
        assert_eq!(summary(4), ("We checked everything. There are {} things worth doing - they are listed below, most important first.", Some(4)));
    }

    #[test]
    fn evidence_names_the_source() {
        let mut c = chk("x", Sev::Warn);
        c.evidence = vec![Ev { label: "Memory".into(), value: "90 %".into(), limit: "warn at 80 %".into(), source: "/proc/meminfo" }, Ev { label: "Swap".into(), value: "0".into(), limit: String::new(), source: "" }];
        let l = evidence_lines(&c);
        assert_eq!(l[0], "Memory: 90 % (warn at 80 %) - /proc/meminfo");
        assert_eq!(l[1], "Swap: 0");
    }
}
