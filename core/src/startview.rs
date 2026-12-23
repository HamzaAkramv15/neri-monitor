//! The Startup & Services page without a window: which items each chip lists, the words for when and whose, and the one-line reason a service failed.
//! Both front-ends call this, so "what starts by itself" reads the same in each.

use crate::data::StartupItem;
use crate::linux::{start_kind, FailedUnit, StartKind};

/// the chips above the list
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Chip {
    Apps,
    Services,
    System,
    All,
    Failed,
}

/// whose an item is, in words (English label; the front-end translates it)
pub fn owner(it: &StartupItem) -> &'static str {
    match start_kind(it) {
        StartKind::App => "An app of yours",
        StartKind::Service => "A service you added",
        StartKind::System => "The system",
    }
}

/// when the system starts it
pub fn when(it: &StartupItem) -> &'static str {
    match (it.keep_alive, it.run_at_load) {
        (true, _) => "Restarted if it stops",
        (false, true) => "Starts automatically",
        _ => "Only when needed",
    }
}

pub fn counts(items: &[StartupItem]) -> (usize, usize, usize) {
    let c = |k: StartKind| items.iter().filter(|i| start_kind(i) == k).count();
    (c(StartKind::App), c(StartKind::Service), c(StartKind::System))
}

/// the items a chip lists, matching the search text, by name
pub fn list<'a>(items: &'a [StartupItem], chip: Chip, query: &str) -> Vec<&'a StartupItem> {
    let q = query.to_lowercase();
    let mut v: Vec<&StartupItem> = items
        .iter()
        .filter(|i| match chip {
            Chip::Apps => start_kind(i) == StartKind::App,
            Chip::Services => start_kind(i) == StartKind::Service,
            Chip::System => start_kind(i) == StartKind::System,
            Chip::All => true,
            Chip::Failed => false,
        })
        .filter(|i| q.is_empty() || i.label.to_lowercase().contains(&q) || i.program.to_lowercase().contains(&q))
        .collect();
    v.sort_by(|a, b| a.label.to_lowercase().cmp(&b.label.to_lowercase()));
    v
}

/// the failed services: the person's own first, then by name
pub fn failed_sorted(list: &[FailedUnit]) -> Vec<&FailedUnit> {
    let mut v: Vec<&FailedUnit> = list.iter().collect();
    v.sort_by(|a, b| b.user.cmp(&a.user).then(a.title.to_lowercase().cmp(&b.title.to_lowercase())));
    v
}

/// why systemd says it failed, in a few words (English; translated when shown)
pub fn reason_short(u: &FailedUnit) -> String {
    match u.result.as_str() {
        "exit-code" => match u.exit_status {
            Some(c) => format!("Stopped with an error (code {c})"),
            None => "Stopped with an error".into(),
        },
        "signal" | "core-dump" => "Crashed".into(),
        "timeout" => "Timed out".into(),
        "start-limit-hit" => "Failed too often".into(),
        "" => "Failed".into(),
        o => format!("Failed ({o})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn it(scope: &str, label: &str, user: bool) -> StartupItem {
        StartupItem { label: label.into(), program: format!("/usr/bin/{label}"), scope: scope.into(), user_added: user, ..Default::default() }
    }

    fn sample() -> Vec<StartupItem> {
        vec![
            it("Your login (autostart entry)", "Syncthing", true),
            it("Your login (user service)", "tool.service", true),
            it("Computer start (system service)", "auditd.service", false),
            it("Every user login (autostart entry)", "AT-SPI", false),
        ]
    }

    #[test]
    fn the_chips_split_apps_services_and_the_systems_own() {
        let s = sample();
        assert_eq!(counts(&s), (1, 1, 2));
        assert_eq!(list(&s, Chip::Apps, "")[0].label, "Syncthing");
        assert_eq!(list(&s, Chip::Services, "").len(), 1);
        assert_eq!(list(&s, Chip::System, "").len(), 2);
        assert_eq!(list(&s, Chip::All, "").len(), 4);
        assert_eq!(list(&s, Chip::All, "")[0].label, "AT-SPI", "sorted by name, ignoring case");
        assert_eq!(list(&s, Chip::All, "SYNC").len(), 1, "the search ignores case");
        assert!(list(&s, Chip::Failed, "").is_empty());
        assert_eq!(owner(&s[0]), "An app of yours");
        assert_eq!(owner(&s[3]), "The system");
    }

    #[test]
    fn when_and_reason_are_plain() {
        let mut a = it("x", "a", true);
        assert_eq!(when(&a), "Only when needed");
        a.run_at_load = true;
        assert_eq!(when(&a), "Starts automatically");
        a.keep_alive = true;
        assert_eq!(when(&a), "Restarted if it stops");
        let mut f = FailedUnit { unit: "x.service".into(), title: "X".into(), description: String::new(), user: true, result: "exit-code".into(), exit_status: Some(3), since: String::new() };
        assert_eq!(reason_short(&f), "Stopped with an error (code 3)");
        f.result = "core-dump".into();
        assert_eq!(reason_short(&f), "Crashed");
        f.result = "weird".into();
        assert_eq!(reason_short(&f), "Failed (weird)");
    }

    #[test]
    fn the_failed_list_puts_the_persons_own_first() {
        let mk = |t: &str, user: bool| FailedUnit { unit: format!("{t}.service"), title: t.into(), description: String::new(), user, result: String::new(), exit_status: None, since: String::new() };
        let l = vec![mk("b", false), mk("a", false), mk("z", true)];
        let s = failed_sorted(&l);
        assert_eq!(s.iter().map(|f| f.title.as_str()).collect::<Vec<_>>(), ["z", "a", "b"]);
    }
}
