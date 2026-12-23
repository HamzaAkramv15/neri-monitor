//! The History page without a window: slow moments found in the minute-by-minute samples, the programs that were busiest in a period, and the ranges the page offers.
//! Both front-ends call this.

use std::collections::HashMap;

use crate::history::{self, Sample};

/// the ranges the page offers, in seconds: an hour, a day, a week
pub fn range_secs(r: usize) -> u64 {
    [3600, 86_400, 7 * 86_400][r.min(2)]
}

/// the samples inside a range, ending now
pub fn in_range(all: &[Sample], now: u64, range: usize) -> Vec<&Sample> {
    let cutoff = now.saturating_sub(range_secs(range));
    all.iter().filter(|s| s.ts >= cutoff).collect()
}

/// at most `n` points of a series (the average of each stretch), for a chart
pub fn downsample(values: &[f32], n: usize) -> Vec<f32> {
    if n == 0 || values.len() <= n {
        return values.to_vec();
    }
    (0..n)
        .map(|i| {
            let (a, b) = (i * values.len() / n, ((i + 1) * values.len() / n).max(i * values.len() / n + 1));
            values[a..b].iter().sum::<f32>() / (b - a) as f32
        })
        .collect()
}

/// (program, minutes it was first, its average share) for the processor and for memory (megabytes), most minutes first
pub fn busiest(v: &[&Sample]) -> (Vec<(String, u32, f32)>, Vec<(String, u32, f32)>) {
    let mut cpu: HashMap<&str, (u32, f32)> = HashMap::new();
    let mut mem: HashMap<&str, (u32, f32)> = HashMap::new();
    for s in v {
        if !s.top_cpu.is_empty() {
            let e = cpu.entry(s.top_cpu.as_str()).or_default();
            e.0 += 1;
            e.1 += s.top_cpu_pct;
        }
        if !s.top_mem.is_empty() {
            let e = mem.entry(s.top_mem.as_str()).or_default();
            e.0 += 1;
            e.1 += s.top_mem_mb;
        }
    }
    let fin = |m: HashMap<&str, (u32, f32)>| {
        let mut v: Vec<(String, u32, f32)> = m.into_iter().map(|(k, (n, sum))| (k.to_string(), n, sum / n as f32)).collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v
    };
    (fin(cpu), fin(mem))
}

pub struct Episode {
    pub start: u64,
    pub end: u64,
    pub peak_cpu: f32,
    pub peak_mem: f32,
    pub cause: String,
    /// the English template of the cause (`{}` is the program), so a front-end can translate it
    pub cause_tpl: &'static str,
    pub culprit: String,
    pub start_str: String,
}


pub fn episodes(v: &[&Sample]) -> Vec<Episode> {
    let mut out: Vec<Episode> = Vec::new();
    let mut cur: Option<(u64, u64, f32, f32, HashMap<String, u32>, HashMap<String, u32>, bool, bool)> = None;
    let flush = |cur: &mut Option<(u64, u64, f32, f32, HashMap<String, u32>, HashMap<String, u32>, bool, bool)>, out: &mut Vec<Episode>| {
        if let Some((start, end, pc, pm, cpu_apps, mem_apps, hot, memslow)) = cur.take() {
            let top_of = |m: &HashMap<String, u32>| m.iter().max_by_key(|(_, c)| **c).map(|(k, _)| k.clone()).unwrap_or_default();
            let (tpl, culprit) = if hot {
                ("the computer was overheating and slowed itself down", top_of(&cpu_apps))
            } else if memslow {
                ("memory was nearly full ({} held the most)", top_of(&mem_apps))
            } else {
                ("{} used most of the processor", top_of(&cpu_apps))
            };
            let cause = tpl.replacen("{}", &culprit, 1);
            out.push(Episode { start, end, peak_cpu: pc, peak_mem: pm, cause, cause_tpl: tpl, culprit, start_str: String::new() });
        }
    };
    for s in v {
        let slow = s.cpu >= 85.0 || s.short_of_memory() || s.limit < 100;
        if !slow {
            if let Some(c) = &cur {
                if s.ts.saturating_sub(c.1) > 180 {
                    flush(&mut cur, &mut out);
                }
            }
            continue;
        }
        match cur.as_mut() {
            Some(c) if s.ts.saturating_sub(c.1) <= 180 => {
                c.1 = s.ts;
                c.2 = c.2.max(s.cpu);
                c.3 = c.3.max(s.mem);
                *c.4.entry(s.top_cpu.clone()).or_default() += 1;
                *c.5.entry(s.top_mem.clone()).or_default() += 1;
                c.6 |= s.limit < 100;
                c.7 |= s.short_of_memory();
            }
            _ => {
                flush(&mut cur, &mut out);
                let mut ca = HashMap::new();
                let mut ma = HashMap::new();
                *ca.entry(s.top_cpu.clone()).or_default() += 1;
                *ma.entry(s.top_mem.clone()).or_default() += 1;
                cur = Some((s.ts, s.ts, s.cpu, s.mem, ca, ma, s.limit < 100, s.short_of_memory()));
            }
        }
    }
    flush(&mut cur, &mut out);
    out.reverse();
    out.truncate(12);
    for e in out.iter_mut() {
        e.start_str = history::stamp(e.start);
    }
    out
}


/// the chips above the crash list
pub const CRASH_FILTERS: [&str; 5] = ["All", "App crashes", "Memory kills", "System crashes", "Other"];

/// does a report belong under a chip (0 is "All")
pub fn crash_matches(kind: crate::data::CrashKind, filter: usize) -> bool {
    use crate::data::CrashKind as K;
    match filter {
        1 => matches!(kind, K::AppCrash | K::UserFault),
        2 => kind == K::Jetsam,
        3 => kind == K::KernelPanic,
        4 => matches!(kind, K::CpuResource | K::DiskWrites | K::Hang | K::Other),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn smp(ts: u64, cpu: f32, app: &str) -> Sample {
        Sample { ts, cpu, mem: 40.0, swap_mb: 0.0, disk_w: 0.0, disk_r: 0.0, net_rx: 0.0, net_tx: 0.0, load1: 0.0, battery: -1, limit: 100, top_cpu: app.into(), top_cpu_pct: cpu, top_mem: "x".into(), top_mem_mb: 100.0, psi: -1.0, swap_out: -1.0 }
    }

    #[test]
    fn a_busy_stretch_becomes_one_episode_with_its_cause() {
        let v: Vec<Sample> = vec![smp(0, 10.0, "a"), smp(60, 95.0, "builder"), smp(120, 99.0, "builder"), smp(180, 20.0, "a"), smp(1000, 10.0, "a")];
        let r: Vec<&Sample> = v.iter().collect();
        let e = episodes(&r);
        assert_eq!(e.len(), 1);
        assert_eq!((e[0].start, e[0].end), (60, 120));
        assert_eq!(e[0].peak_cpu, 99.0);
        assert_eq!(e[0].culprit, "builder");
        assert!(e[0].cause.contains("builder"));
    }

    #[test]
    fn every_crash_lands_under_all_and_under_one_other_chip() {
        use crate::data::CrashKind as K;
        for k in [K::AppCrash, K::Jetsam, K::KernelPanic, K::CpuResource, K::DiskWrites, K::Hang, K::UserFault, K::Other] {
            assert!(crash_matches(k, 0));
            assert_eq!((1..5).filter(|f| crash_matches(k, *f)).count(), 1, "{k:?}");
        }
    }

    #[test]
    fn ranges_downsampling_and_the_busiest_list() {
        let v: Vec<Sample> = (0..10).map(|i| smp(i * 60, 5.0, if i < 7 { "a" } else { "b" })).collect();
        assert_eq!(in_range(&v, 600, 0).len(), 10);
        assert_eq!(in_range(&v, 10_000_000, 0).len(), 0);
        let r: Vec<&Sample> = v.iter().collect();
        let (cpu, _) = busiest(&r);
        assert_eq!((cpu[0].0.as_str(), cpu[0].1), ("a", 7));
        assert_eq!(downsample(&[1.0, 3.0, 5.0, 7.0], 2), vec![2.0, 6.0]);
        assert_eq!(downsample(&[1.0, 2.0], 5), vec![1.0, 2.0]);
        assert_eq!(range_secs(9), 7 * 86_400);
    }
}
