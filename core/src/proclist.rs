//! The list of programs, shared by both front-ends: processes folded into applications, the class filter and the sort. No drawing in here.

use std::collections::HashMap;

use crate::classify::{self, Class};
use crate::data::ProcInfo;
use crate::knowledge::Kind;

/// the class chips above the list
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum KindFilter {
    Apps,
    /// the system's own components and the services that run in the background
    System,
    Helpers,
    CommandLine,
    Unknown,
}

impl KindFilter {
    pub fn of(k: Kind) -> KindFilter {
        match k {
            Kind::App => KindFilter::Apps,
            Kind::System | Kind::Background => KindFilter::System,
            Kind::Helper => KindFilter::Helpers,
            Kind::Terminal => KindFilter::CommandLine,
            Kind::Unknown => KindFilter::Unknown,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            KindFilter::Apps => "Apps",
            KindFilter::System => "System & services",
            KindFilter::Helpers => "App helpers",
            KindFilter::CommandLine => "Command line",
            KindFilter::Unknown => "Unknown",
        }
    }
}

/// one application with all of its processes
pub struct Group {
    pub class: Class,
    pub app: String,
    pub count: usize,
    pub cpu: f32,
    pub mem: u64,
    pub read: u64,
    pub write: u64,
    pub pids: Vec<u32>,
    pub lead: ProcInfo,
}

/// Fold processes into applications (by the application name every page shares). `class_of` says what one process is; the class of a group is the class of its
/// own root process, not of whichever helper is biggest.
pub fn group_by_app(procs: &[&ProcInfo], class_of: &dyn Fn(&ProcInfo) -> Class) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let mut idx: HashMap<String, usize> = HashMap::new();
    for p in procs {
        let i = *idx.entry(p.app.clone()).or_insert_with(|| {
            groups.push(Group { class: class_of(p), app: p.app.clone(), count: 0, cpu: 0.0, mem: 0, read: 0, write: 0, pids: vec![], lead: (*p).clone() });
            groups.len() - 1
        });
        let g = &mut groups[i];
        g.count += 1;
        g.cpu += p.cpu;
        g.mem += p.mem;
        g.read += p.read_bps;
        g.write += p.write_bps;
        g.pids.push(p.pid);
        if p.mem > g.lead.mem && !p.exe.is_empty() {
            g.lead = (*p).clone();
        }
    }
    for g in groups.iter_mut() {
        let members: Vec<(&ProcInfo, Class)> = procs.iter().filter(|p| g.pids.contains(&p.pid)).map(|p| (*p, class_of(p))).collect();
        if let Some(cl) = classify::group_class(&members) {
            g.class = cl;
        }
    }
    groups
}

/// how many groups of each class there are
pub fn counts_of_groups(groups: &[Group]) -> HashMap<KindFilter, usize> {
    let mut c: HashMap<KindFilter, usize> = HashMap::new();
    for g in groups {
        *c.entry(KindFilter::of(g.class.kind)).or_default() += 1;
    }
    c
}

/// what the list is sorted by
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SortBy {
    Cpu,
    Memory,
    Name,
}

impl SortBy {
    pub fn next(self) -> SortBy {
        match self {
            SortBy::Cpu => SortBy::Memory,
            SortBy::Memory => SortBy::Name,
            SortBy::Name => SortBy::Cpu,
        }
    }
}

pub fn sort_groups(g: &mut [Group], by: SortBy) {
    match by {
        SortBy::Cpu => g.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.mem.cmp(&a.mem))),
        SortBy::Memory => g.sort_by(|a, b| b.mem.cmp(&a.mem)),
        SortBy::Name => g.sort_by(|a, b| a.app.to_lowercase().cmp(&b.app.to_lowercase())),
    }
}

pub fn sort_procs(p: &mut [&ProcInfo], by: SortBy) {
    match by {
        SortBy::Cpu => p.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.mem.cmp(&a.mem))),
        SortBy::Memory => p.sort_by(|a, b| b.mem.cmp(&a.mem)),
        SortBy::Name => p.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::classify::Confidence;
    use crate::classify::Origin;

    fn p(pid: u32, ppid: Option<u32>, app: &str, cpu: f32, mem: u64) -> ProcInfo {
        ProcInfo { pid, ppid, name: format!("{app}-{pid}"), exe: "/usr/bin/x".into(), app: app.into(), cpu, mem, ..Default::default() }
    }
    fn class(k: Kind) -> Class {
        Class { kind: k, confidence: Confidence::Confirmed, origin: Origin::Package, unit: None, evidence: vec![] }
    }

    #[test]
    fn helpers_fold_into_their_application_and_the_root_decides_the_class() {
        let a = p(1, None, "Browser", 10.0, 100);
        let b = p(2, Some(1), "Browser", 5.0, 900);
        let c = p(3, None, "Clock", 1.0, 10);
        let all = [&a, &b, &c];
        let class_of = |x: &ProcInfo| class(if x.pid == 2 { Kind::Helper } else { Kind::App });
        let mut g = group_by_app(&all, &class_of);
        assert_eq!(g.len(), 2);
        let br = g.iter().find(|g| g.app == "Browser").unwrap();
        assert_eq!((br.count, br.cpu, br.mem), (2, 15.0, 1000));
        assert_eq!(br.class.kind, Kind::App, "a big helper does not turn the application into a helper");
        assert_eq!(br.lead.pid, 2, "the lead is the biggest member");
        sort_groups(&mut g, SortBy::Cpu);
        assert_eq!(g[0].app, "Browser");
        sort_groups(&mut g, SortBy::Name);
        assert_eq!(g[0].app, "Browser");
        sort_groups(&mut g, SortBy::Memory);
        assert_eq!(g[1].app, "Clock");
        assert_eq!(counts_of_groups(&g)[&KindFilter::Apps], 2);
    }

    #[test]
    fn the_sort_cycles_and_orders_single_processes() {
        let (a, b) = (p(1, None, "a", 1.0, 5), p(2, None, "b", 2.0, 1));
        let mut v = vec![&a, &b];
        sort_procs(&mut v, SortBy::Cpu);
        assert_eq!(v[0].pid, 2);
        sort_procs(&mut v, SortBy::Memory);
        assert_eq!(v[0].pid, 1);
        assert_eq!(SortBy::Cpu.next().next().next(), SortBy::Cpu);
    }

    #[test]
    fn kinds_map_to_the_five_chips() {
        assert_eq!(KindFilter::of(Kind::Background), KindFilter::System);
        assert_eq!(KindFilter::of(Kind::Terminal), KindFilter::CommandLine);
    }
}
