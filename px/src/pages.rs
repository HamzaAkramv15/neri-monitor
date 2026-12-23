//! The pages. Each builds a list of cards from the model's data; `kit` draws them. A page that is not drawn here yet says so and opens the classic window on it.

use neri_monitor_core::diagnostics::{score, worst, Sev};
use neri_monitor_core::investigate as inv;
use neri_monitor_core::level;
use neri_monitor_core::metric::{self, State};
use neri_monitor_core::neri::{Problem, St};
use neri_monitor_core::procact::{self as pa, Action};
use neri_px::ui::Tone;

use neri_monitor_core::i18n::{tpat, tr, tr_about, trf};
use neri_monitor_core::classify;
use neri_monitor_core::data::ProcInfo;
use neri_monitor_core::knowledge::Kind;
use neri_monitor_core::proclist::{self, KindFilter, SortBy};
use neri_monitor_core::checkup;
use neri_monitor_core::startctl;
use neri_monitor_core::startview::{self, Chip};
use neri_monitor_core::perfview as perf;
use neri_monitor_core::cleanview;
use neri_monitor_core::ioview;
use neri_monitor_core::histview;
use neri_monitor_core::words;

use crate::kit::*;
use crate::model::{Act, Fx, Ui, M};

fn words_bytes(n: u64) -> String {
    tr_about(&level::bytes_words(n))
}

fn sev_mood(s: Sev) -> Mood {
    match s {
        Sev::Good => Mood::Good,
        Sev::Note => Mood::Info,
        Sev::Warn => Mood::Warn,
        Sev::Bad => Mood::Bad,
    }
}

fn words(frac: f32, lo: &str, mid: &str, hi: &str) -> String {
    (if frac < 0.4 { lo } else if frac < 0.8 { mid } else { hi }).to_string()
}

fn load_mood(v: f32, warn: f32, bad: f32) -> Mood {
    if v >= bad {
        Mood::Bad
    } else if v >= warn {
        Mood::Warn
    } else {
        Mood::Good
    }
}

pub fn page(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    match m.tab {
        0 => overview(ui, m, x, y, w),
        1 => health(ui, m, x, y, w),
        2 => processes(ui, m, x, y, w),
        3 => performance(ui, m, x, y, w),
        4 => details(ui, m, x, y, w),
        5 => timeline(ui, m, x, y, w),
        6 => investigate(ui, m, x, y, w),
        7 => startup(ui, m, x, y, w),
        8 => storage(ui, m, x, y, w),
        9 => network(ui, m, x, y, w),
        10 => hardware(ui, m, x, y, w),
        11 => cleanup(ui, m, x, y, w),
        12 => history(ui, m, x, y, w),
        13 => checkup(ui, m, x, y, w),
        14 => settings(ui, m, x, y, w),
        _ => y,
    }
}

fn title(ui: &mut Ui, x: i32, y: i32, w: i32, text: &str, sub: &str) -> i32 {
    ui.text_in(neri_px::font::px(24), neri_px::gfx::R::new(x, y, w, 30), text, ui.t.text_hi);
    if sub.is_empty() {
        return y + 38;
    }
    let h = ui.wrap(BODY, neri_px::gfx::R::new(x, y + 32, w, 60), sub, ui.t.text_dim, 3);
    y + 36 + h + 6
}

// ---------------------------------------------------------------- overview

fn overview(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let Some(s) = m.snap.clone() else {
        ui.text_in(BODY, neri_px::gfx::R::new(x, y + 40, w, 24), "Reading your computer…", ui.t.text_dim);
        return y + 80;
    };
    let mut y = y;
    // the desktop's own health, in one line, when this is a Neri desktop
    if let Some(f) = &m.health {
        if !matches!(f.health, Err(Problem::NoNemo)) {
            let (sev, line) = health_line(f);
            let b = vec![B::Row(trf("Desktop: {}", &[&line]), if sev != Sev::Good { "open ›".into() } else { String::new() }, Act::Tab(1), false, sev_mood(sev))];
            y += card(ui, x, y, w, &b) + GAP;
        }
    }
    let sev = worst(&m.findings);
    let sc = score(&m.findings);
    let verdict = neri_monitor_core::diagnostics::verdict(&m.findings);
    let (head, sub) = (tr(verdict.head).to_string(), words::verdict_sub(&verdict));
    y += hero(ui, x, y, w, sc, sev_mood(sev), &head, &sub, vec![("Why is it slow?".into(), Act::Ask(0), Tone::Primary, true), ("Open the check-up".into(), Act::Tab(13), Tone::Plain, true)]);
    let mem = if s.mem_total > 0 { s.mem_used as f32 * 100.0 / s.mem_total as f32 } else { 0.0 };
    let disk = s.disks.iter().find(|d| d.mount == "/").or_else(|| s.disks.first());
    let dused = disk.map(|d| 100.0 - d.avail as f32 * 100.0 / d.total.max(1) as f32).unwrap_or(0.0);
    let net = s.net_rx_bps + s.net_tx_bps;
    let cpu = s.cpu_total / 100.0;
    let h_cpu: Vec<f32> = m.hist.cpu.iter().cloned().collect();
    let h_mem: Vec<f32> = m.hist.mem.iter().cloned().collect();
    let memv = words::memory_verdict(&s, &m.hist);
    let mem_mood = sev_mood(memv.sev);
    let rate_bytes = |n: u64| level::rate(n);
    let ts = vec![
        Tile { icon: "bolt", name: tr("Speed").into(), big: format!("{:.0}", s.cpu_total), unit: "%".into(), sub: trf("The processor is {}: it is using {} of its power.", &[tr(words::load_word(s.cpu_total).0), &format!("{:.0}%", s.cpu_total)]), frac: cpu, mood: load_mood(s.cpu_total, 60.0, 85.0), hist: h_cpu, act: Act::Tab(3), why: Some(0) },
        // the colour of the memory tile comes from the shared verdict, never from how full the memory looks
        Tile { icon: "tile", name: tr("Memory").into(), big: format!("{mem:.0}"), unit: "%".into(), sub: trf("{} of {} in use.", &[&metric::bytes(s.mem_used as f64), &metric::bytes(s.mem_total as f64)]), frac: mem / 100.0, mood: mem_mood, hist: h_mem, act: Act::Tab(3), why: Some(3) },
        Tile { icon: "folder", name: tr("Storage").into(), big: format!("{dused:.0}"), unit: tr("% full").into(), sub: trf("{} still free on your drive.", &[&tr_about(&disk.map(|d| level::bytes_words(d.avail)).unwrap_or_default())]), frac: dused / 100.0, mood: load_mood(dused, 82.0, 92.0), hist: vec![], act: Act::Tab(8), why: Some(4) },
        Tile { icon: "send", name: tr("Internet").into(), big: if net > 100_000 { level::rate(net).split(' ').next().unwrap_or("0").to_string() } else { "0".into() }, unit: if net > 100_000 { level::rate(net).split(' ').nth(1).unwrap_or("").to_string() } else { tr("Quiet").into() }, sub: if s.net_rx_bps > 100_000 { trf("Downloading {}.", &[&rate_bytes(s.net_rx_bps)]) } else { tr("Hardly any internet traffic right now.").to_string() }, frac: (net as f32 / 5e6).min(1.0), mood: Mood::Info, hist: vec![], act: Act::Tab(9), why: Some(6) },
    ];
    y += tiles(ui, x, y, w, &ts);
    // what to look at
    let mut todo: Vec<B> = vec![B::Hi("check", "Worth a look".into())];
    let mut any = false;
    for (i, c) in m.findings.iter().filter(|c| c.sev != Sev::Good).take(6).enumerate() {
        any = true;
        todo.push(B::Row(c.title.clone(), String::new(), Act::Pick(i), m.sel == Some(i), sev_mood(c.sev)));
        if m.sel == Some(i) {
            todo.push(B::T(c.short.clone(), Mood::Dim));
            for st in c.steps.iter().take(4) {
                todo.push(B::T(format!("•  {st}"), Mood::Plain));
            }
        }
    }
    if !any {
        todo.push(B::T("Nothing needs doing.".into(), Mood::Good));
    }
    y += card(ui, x, y, w, &todo) + GAP;
    // busiest programs
    let mut by: std::collections::HashMap<String, (f64, u64)> = Default::default();
    for p in &s.procs {
        let e = by.entry(p.app.clone()).or_default();
        e.0 += p.cpu as f64;
        e.1 += p.mem;
    }
    let mut v: Vec<(String, (f64, u64))> = by.into_iter().collect();
    v.sort_by(|a, b| b.1 .0.total_cmp(&a.1 .0));
    let mut c1 = vec![B::Hi("bolt", "Busiest programs".into())];
    for (n, (c, _)) in v.iter().take(5) {
        c1.push(B::Kv(n.clone(), format!("{c:.0} %"), Mood::Plain));
    }
    v.sort_by(|a, b| b.1 .1.cmp(&a.1 .1));
    let mut c2 = vec![B::Hi("tile", "Most memory".into())];
    for (n, (_, mem)) in v.iter().take(5) {
        c2.push(B::Kv(n.clone(), words_bytes(*mem), Mood::Plain));
    }
    columns(ui, x, y, w, &[c1], &[c2])
}

fn health_line(f: &neri_monitor_core::neri::Fetched) -> (Sev, String) {
    match &f.health {
        Err(p) => (Sev::Note, p.say()),
        Ok(h) if h.findings.is_empty() => (Sev::Good, tr("the desktop reports no problems.").into()),
        Ok(h) => {
            let worst = h.findings.iter().map(|x| x.sev).max().map(|s| match s {
                neri_monitor_core::neri::Sev::Error => Sev::Bad,
                neri_monitor_core::neri::Sev::Warning => Sev::Warn,
                _ => Sev::Note,
            });
            (worst.unwrap_or(Sev::Note), trf("{} thing(s) to look at: {}", &[&h.findings.len().to_string(), &h.findings[0].what]))
        }
    }
}

// ---------------------------------------------------------------- health

fn health(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, "Desktop health", "What the Neri desktop says about itself: its checks, the doctor and the restart history.");
    let Some(f) = m.health.clone() else {
        return y + card(ui, x, y, w, &[B::T("Asking the desktop…".into(), Mood::Dim)]);
    };
    let mut cards: Vec<Vec<B>> = vec![];
    match &f.health {
        Err(p) => cards.push(vec![B::H("Health".into()), B::T(p.say(), Mood::Dim)]),
        Ok(h) => {
            let mut c = vec![B::H(trf("Findings ({})", &[&h.findings.len().to_string()]))];
            if h.findings.is_empty() {
                c.push(B::T("The desktop reports no problems.".into(), Mood::Good));
            }
            for (i, fi) in h.findings.iter().enumerate() {
                let mood = match fi.sev {
                    neri_monitor_core::neri::Sev::Error => Mood::Bad,
                    neri_monitor_core::neri::Sev::Warning => Mood::Warn,
                    _ => Mood::Info,
                };
                c.push(B::Row(fi.what.clone(), String::new(), Act::Pick(i), m.sel == Some(i), mood));
                if m.sel == Some(i) {
                    c.push(B::T(fi.why.clone(), Mood::Dim));
                    if !fi.fix.is_empty() {
                        c.push(B::T(trf("Fix: {}", &[&fi.fix]), Mood::Plain));
                    }
                }
            }
            cards.push(c);
        }
    }
    if let Ok(d) = &f.doctor {
        let mut c = vec![B::H(trf("Doctor · {} problem(s)", &[&d.problems.to_string()]))];
        for s in &d.sections {
            let bad = s.rows.iter().filter(|r| r.st != St::Ok).count();
            c.push(B::Kv(s.title.clone(), if bad == 0 { tr("all fine").into() } else { trf("{} to look at", &[&bad.to_string()]) }, if bad == 0 { Mood::Good } else { Mood::Warn }));
        }
        cards.push(c);
    }
    if let Ok(r) = &f.resilience {
        let mut c = vec![B::H("Restarts and crashes".into())];
        c.push(B::Kv("Shell exits".into(), r.exits.len().to_string(), Mood::Plain));
        c.push(B::Kv("Panics".into(), r.panics.len().to_string(), if r.panics.is_empty() { Mood::Good } else { Mood::Warn }));
        cards.push(c);
    }
    stack(ui, x, y, w, &cards)
}

// ---------------------------------------------------------------- processes

/// what the Processes page lists: applications or single processes, after the class chip and the sort
pub struct ProcView {
    /// (shown name, pid of the lead process, processes in it, processor %, memory, class)
    pub rows: Vec<ProcRow>,
    /// how many of each class (before the chip), applications or single processes as the page shows them
    pub counts: std::collections::HashMap<KindFilter, usize>,
}

pub struct ProcRow {
    pub name: String,
    pub pid: u32,
    pub count: usize,
    pub cpu: f32,
    pub mem: u64,
    pub kind: Kind,
}

pub fn proc_view(procs: &[ProcInfo], grouped: bool, kind: Option<KindFilter>, sort: SortBy) -> ProcView {
    let all: Vec<&ProcInfo> = procs.iter().collect();
    let mut counts: std::collections::HashMap<KindFilter, usize> = Default::default();
    let mut rows = vec![];
    if grouped {
        let mut g = proclist::group_by_app(&all, &|p| classify::classify_cached(p));
        counts = proclist::counts_of_groups(&g);
        if let Some(k) = kind {
            g.retain(|x| KindFilter::of(x.class.kind) == k);
        }
        proclist::sort_groups(&mut g, sort);
        for x in g {
            rows.push(ProcRow { name: x.app.clone(), pid: x.lead.pid, count: x.count, cpu: x.cpu, mem: x.mem, kind: x.class.kind });
        }
    } else {
        let mut v: Vec<(&ProcInfo, Kind)> = all.iter().map(|p| (*p, classify::classify_cached(p).kind)).collect();
        for (_, k) in &v {
            *counts.entry(KindFilter::of(*k)).or_default() += 1;
        }
        if let Some(f) = kind {
            v.retain(|(_, k)| KindFilter::of(*k) == f);
        }
        let mut ps: Vec<&ProcInfo> = v.iter().map(|x| x.0).collect();
        proclist::sort_procs(&mut ps, sort);
        for p in ps {
            let k = v.iter().find(|x| x.0.pid == p.pid).map(|x| x.1).unwrap_or(Kind::Unknown);
            rows.push(ProcRow { name: p.name.clone(), pid: p.pid, count: 1, cpu: p.cpu, mem: p.mem, kind: k });
        }
    }
    ProcView { rows, counts }
}

fn processes(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, &tr("Processes"), &tr("The programs running now, busiest first. Pick one to see what it is and what you can do with it."));
    let Some(s) = m.snap.clone() else { return y };
    let view = proc_view(&s.procs, m.p_group, m.p_kind, m.p_sort);
    // the controls: fold into applications, the sort, the class chips
    let total: usize = view.counts.values().sum();
    let chip = |label: String, on: bool, id: &'static str| (label, Act::Btn(id), if on { Tone::Primary } else { Tone::Plain }, true);
    let mut ctl = vec![
        chip(tr(if m.p_group { "Applications" } else { "One by one" }).to_string(), true, "p_group"),
        chip(trf("Sorted by {}", &[tr(match m.p_sort { SortBy::Cpu => "processor", SortBy::Memory => "memory", SortBy::Name => "name" })]), false, "p_sort"),
    ];
    let chips_def: [(Option<KindFilter>, &'static str); 4] = [(None, "p_k_all"), (Some(KindFilter::Apps), "p_k_apps"), (Some(KindFilter::System), "p_k_sys"), (Some(KindFilter::Helpers), "p_k_help")];
    let mut chips_row = vec![];
    for (k, id) in chips_def {
        let n = match k { None => total, Some(k) => view.counts.get(&k).copied().unwrap_or(0) };
        let label = match k { None => tr("All").to_string(), Some(k) => tr(k.label()).to_string() };
        chips_row.push(chip(format!("{label} ({n})"), m.p_kind == k, id));
    }
    let controls = vec![B::Btns(std::mem::take(&mut ctl)), B::Btns(chips_row)];
    let mut list = vec![B::Hi("term", trf("{} {} · bar = share of the processor and of memory", &[&view.rows.len().to_string(), tr(if m.p_group { "applications" } else { "processes" })]))];
    for r in view.rows.iter().take(40) {
        let sel = m.sel == Some(r.pid as usize);
        let name = if r.count > 1 { format!("{} ×{}", r.name, r.count) } else if m.p_group { r.name.clone() } else { format!("{} ({})", r.name, r.pid) };
        list.push(B::Proc(name, r.cpu, metric::bytes(r.mem as f64), (r.mem as f32 / s.mem_total.max(1) as f32 * 8.0).min(1.0), Act::Pick(r.pid as usize), sel));
    }
    let mut cards = vec![controls];
    if let Some(p) = m.sel.and_then(|pid| s.procs.iter().find(|p| p.pid as usize == pid)) {
        let info = neri_monitor_core::knowledge::describe(p);
        let row = view.rows.iter().find(|r| r.pid == p.pid);
        let n = row.map(|r| r.count).unwrap_or(1);
        let class = classify::classify_cached(p);
        let protected = info.safety == neri_monitor_core::knowledge::Safety::Never;
        let mine = pa::my_uid();
        // an action works on ONE process: a whole application is acted on one by one, never by accident
        let single = n <= 1;
        let act = |a: Action, label: &str, id: &'static str| -> (String, Act, Tone, bool) { (tr(label).to_string(), Act::Btn(id), if a == Action::ForceEnd { Tone::Danger } else { Tone::Plain }, single && pa::check(a, p.pid, std::process::id(), pa::owner_of(p.pid), mine, protected).is_ok()) };
        let btns = vec![act(Action::End, "End", "p_end"), act(Action::Pause, "Pause", "p_pause"), act(Action::Resume, "Resume", "p_resume"), act(Action::Nice(10), "Lower priority", "p_nice"), act(Action::ForceEnd, "Force end", "p_kill")];
        let head = if n > 1 { trf("{} · {} processes", &[&row.map(|r| r.name.clone()).unwrap_or_default(), &n.to_string()]) } else { format!("{} · pid {}", p.name, p.pid) };
        let (cpu, mem) = row.map(|r| (r.cpu, r.mem)).unwrap_or((p.cpu, p.mem));
        let mut c = vec![B::H(head), B::T(tr(&info.beginner).to_string(), Mood::Plain), B::Kv(tr("Kind").into(), format!("{} · {}", tr(class.kind.label()), tr(class.confidence.label())), Mood::Plain), B::Kv(tr("Memory").into(), level::bytes_words(mem), Mood::Plain), B::Kv(tr("Processor").into(), format!("{cpu:.0} %"), Mood::Plain), B::Kv(tr("Owner").into(), p.user.clone(), Mood::Plain), B::Kv(tr("Can I close it?").into(), tr(info.safety.label()).to_string(), if protected { Mood::Bad } else { Mood::Plain })];
        if let Some(e) = class.evidence.first() {
            c.push(B::T(tr(e).to_string(), Mood::Dim));
        }
        c.push(B::Gap(4));
        c.push(B::Btns(btns));
        if !single {
            c.push(B::T(tr("This is a whole application. To end part of it, switch to \"One by one\" and pick the process.").to_string(), Mood::Dim));
        } else if protected {
            c.push(B::T(tr(pa::Refusal::Protected.text()).to_string(), Mood::Warn));
        } else if let Err(e) = pa::check(Action::End, p.pid, std::process::id(), pa::owner_of(p.pid), mine, false) {
            c.push(B::T(tr(e.text()).to_string(), Mood::Dim));
        }
        cards.push(c);
    }
    cards.push(list);
    stack(ui, x, y, w, &cards)
}

// ---------------------------------------------------------------- startup

/// the chip in force: the person's choice, else the failed ones when there are any, else the apps
pub fn startup_chip(m: &M) -> Chip {
    m.s_chip.unwrap_or(if !m.slow.failed.is_empty() { Chip::Failed } else { Chip::Apps })
}

fn startup(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, &tr("Startup & Services"), &tr("What starts by itself when you log in. Your own apps and services can be switched off and on here; the computer's own are only explained."));
    if !m.slow.ready {
        return y + card(ui, x, y, w, &[B::T(tr("Reading startup items...").into(), Mood::Dim)]);
    }
    let (apps, services, system) = startview::counts(&m.slow.startup);
    let chip = startup_chip(m);
    let mut defs: Vec<(Chip, String, &'static str)> = vec![];
    if !m.slow.failed.is_empty() {
        defs.push((Chip::Failed, format!("{} ({})", tr("Failed"), m.slow.failed.len()), "s_k_failed"));
    }
    defs.push((Chip::Apps, format!("{} ({})", tr("Apps"), apps), "s_k_apps"));
    defs.push((Chip::Services, format!("{} ({})", tr("Services you added"), services), "s_k_services"));
    defs.push((Chip::System, format!("{} ({})", tr("System"), system), "s_k_system"));
    defs.push((Chip::All, format!("{} ({})", tr("All"), apps + services + system), "s_k_all"));
    let chips: Vec<(String, Act, Tone, bool)> = defs.into_iter().map(|(c, l, id)| (l, Act::Btn(id), if c == chip { Tone::Primary } else { Tone::Plain }, true)).collect();
    let mut cards = vec![vec![B::Btns(chips)]];
    let mut list = vec![B::Hi("power", tr("What starts with your login").into())];
    if chip == Chip::Failed {
        let failed = startview::failed_sorted(&m.slow.failed);
        for (i, f) in failed.iter().enumerate().take(40) {
            list.push(B::Row(f.title.clone(), tr(&startview::reason_short(f)).to_string(), Act::Pick(i), m.sel == Some(i), Mood::Warn));
        }
        if let Some(f) = m.sel.and_then(|i| failed.get(i)) {
            let cmd = format!("journalctl {}-u {} -n 50", if f.user { "--user " } else { "" }, f.unit);
            cards.push(vec![
                B::H(f.title.clone()),
                B::Kv(tr("Whose").into(), tr(if f.user { "Yours" } else { "The computer's" }).into(), Mood::Plain),
                B::T(neri_monitor_core::linux::explain_failure(f), Mood::Plain),
                B::T(trf("To read what it said, run: {}", &[&cmd]), Mood::Dim),
                B::T(tr("This page only explains a failed service. Nothing is restarted from here.").into(), Mood::Dim),
            ]);
        }
    } else {
        let items = startview::list(&m.slow.startup, chip, "");
        if items.is_empty() {
            list.push(B::T(tr(match chip { Chip::Apps => "No apps are set to start with your login. Nothing to turn off here.", Chip::Services => "You have not added any background services of your own.", _ => "Nothing matches." }).into(), Mood::Dim));
        }
        for (i, it) in items.iter().enumerate().take(40) {
            let right = if it.disabled { tr("Off").to_string() } else if it.running_pid.is_some() { tr("Running now").to_string() } else { String::new() };
            list.push(B::Row(it.label.clone(), right, Act::Pick(i), m.sel == Some(i), if it.disabled { Mood::Dim } else { Mood::Plain }));
        }
        if let Some(it) = m.sel.and_then(|i| items.get(i)) {
            let plan = startctl::plan(it);
            let off = !it.disabled;
            let mut c = vec![B::H(it.label.clone()), B::Kv(tr("Kind").into(), tr(startview::owner(it)).into(), Mood::Plain), B::Kv(tr("Starts").into(), tr(startview::when(it)).into(), Mood::Plain), B::Kv(tr("Running now").into(), tr(if it.running_pid.is_some() { "Yes" } else { "No" }).into(), Mood::Plain)];
            if !it.program.is_empty() {
                c.push(B::Kv(tr("Program").into(), it.program.clone(), Mood::Dim));
            }
            c.push(B::Gap(4));
            match (&plan, m.s_confirm) {
                (startctl::Plan::No(why), _) => c.push(B::T(tr(why).into(), Mood::Dim)),
                (_, false) => c.push(B::Btns(vec![(tr(if off { "Turn off at login…" } else { "Turn on at login…" }).into(), Act::Btn("s_toggle"), Tone::Plain, true)])),
                (_, true) => {
                    c.push(B::T(tr(&startctl::describe(&plan, off)).into(), Mood::Warn));
                    c.push(B::Btns(vec![(tr(if off { "Turn off" } else { "Turn on" }).into(), Act::Btn("s_yes"), Tone::Danger, true), (tr("Cancel").into(), Act::Btn("s_no"), Tone::Plain, true)]));
                }
            }
            c.push(B::T(tr("Nothing is switched off or restarted without your yes.").into(), Mood::Dim));
            cards.push(c);
        }
    }
    cards.push(list);
    stack(ui, x, y, w, &cards)
}

/// act on the selected startup item (after the person's yes)
fn startup_apply(m: &mut M) {
    let chip = startup_chip(m);
    let Some(i) = m.sel else { return };
    let items = startview::list(&m.slow.startup, chip, "");
    let Some(it) = items.get(i) else { return };
    let plan = startctl::plan(it);
    let turn_off = !it.disabled;
    let msg = match startctl::apply(&plan, turn_off) {
        Ok(t) => t,
        Err(e) => e,
    };
    m.toast(msg);
}

// ---------------------------------------------------------------- check-up

fn checkup(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, &tr("Check-up"), &tr("The computer's checks, worst first. Pick one for what was measured and what to do."));
    let v = neri_monitor_core::diagnostics::verdict(&m.findings);
    let (att, good) = checkup::split(&m.findings);
    let (tpl, n) = checkup::summary(checkup::todo_count(&m.findings));
    let line = match n { Some(n) => trf(tpl, &[&n.to_string()]), None => tr(tpl).to_string() };
    let head = vec![B::Hi("check", format!("{} · {}/100", tr(v.head), v.score)), B::T(line, sev_mood(v.sev)), B::Btns(vec![(tr("Why is my computer slow?").into(), Act::Ask(0), Tone::Primary, true)])];
    let mut list = vec![B::H(trf("{} to look at", &[&att.len().to_string()]))];
    let mut detail: Option<Vec<B>> = None;
    for (i, c) in att.iter().enumerate() {
        list.push(B::Row(c.title.clone(), tr(checkup::sev_word(c.sev)).to_string(), Act::Pick(i), m.sel == Some(i), sev_mood(c.sev)));
        if m.sel == Some(i) {
            detail = Some(check_detail(c));
        }
    }
    if att.is_empty() {
        list.push(B::T(tr("Nothing needs doing.").into(), Mood::Good));
    }
    let mut ok = vec![B::H(trf("{} checks are fine", &[&good.len().to_string()]))];
    for (j, c) in good.iter().enumerate() {
        let k = 1000 + j;
        ok.push(B::Row(c.title.clone(), tr("All good").to_string(), Act::Pick(k), m.sel == Some(k), Mood::Good));
        if m.sel == Some(k) {
            detail = Some(check_detail(c));
        }
    }
    let mut cards = vec![head];
    if let Some(d) = detail {
        cards.push(d);
    }
    cards.push(list);
    cards.push(ok);
    stack(ui, x, y, w, &cards)
}

fn check_detail(c: &neri_monitor_core::diagnostics::Check) -> Vec<B> {
    let mut d = vec![B::H(c.title.clone()), B::T(c.short.clone(), Mood::Plain)];
    if !c.b.is_empty() {
        d.push(B::T(c.b.clone(), Mood::Dim));
    }
    if !c.measured.is_empty() {
        d.push(B::Kv(tr("Measured").into(), c.measured.clone(), Mood::Plain));
        d.push(B::Kv(tr("Normal").into(), c.normal.clone(), Mood::Dim));
    }
    for (name, val) in c.offenders.iter().take(4) {
        d.push(B::Kv(name.clone(), val.clone(), Mood::Plain));
    }
    if !c.steps.is_empty() {
        d.push(B::H(tr("What to do").into()));
        for st in c.steps.iter().take(5) {
            d.push(B::T(format!("•  {st}"), Mood::Plain));
        }
    }
    for l in checkup::evidence_lines(c).into_iter().take(4) {
        d.push(B::T(l, Mood::Dim));
    }
    d
}

// ---------------------------------------------------------------- storage, network

fn storage(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, &tr("Storage"), &tr("Your drives, how full they are and who is writing to them."));
    let Some(s) = m.snap.clone() else { return y };
    let mut vols = vec![B::Hi("folder", tr("Volumes").into())];
    for d in neri_monitor_core::volumes::visible(&s.disks, true, false) {
        let u = perf::disk_used_pct(d);
        vols.push(B::Bar(tr(&neri_monitor_core::volumes::friendly_name(d)).to_string(), u / 100.0, trf("{} free of {}", &[&metric::bytes(d.avail as f64), &metric::bytes(d.total as f64)]), load_mood(u, 82.0, 92.0)));
    }
    let mut drives = vec![B::Hi("check", tr("Drive health").into())];
    for d in &m.slow.drives {
        let kind = match d.solid_state { Some(true) => "SSD", Some(false) => "HDD", None => "" };
        let name = if d.media_name.is_empty() { d.device.clone() } else { d.media_name.clone() };
        drives.push(B::Kv(format!("{name} {kind}").trim().to_string(), if d.smart.is_empty() { tr("Drive health is not reported").to_string() } else { d.smart.clone() }, Mood::Plain));
        drives.push(B::Kv(tr("Size").into(), level::bytes_words(d.size), Mood::Dim));
    }
    if m.slow.drives.is_empty() {
        drives.push(B::T(tr("Drive health is not reported").into(), Mood::Dim));
    }
    let mut io = vec![B::Hi("bolt", tr("Busiest right now").into())];
    for p in ioview::busiest_io(&s.procs, 8) {
        io.push(B::Kv(p.name.clone(), format!("{} ↓  {} ↑", level::rate(p.read_bps), level::rate(p.write_bps)), Mood::Plain));
    }
    if io.len() == 1 {
        io.push(B::T(tr("Nothing is moving data at the moment.").into(), Mood::Dim));
    }
    let mut life = vec![B::Hi("tile", tr("Lifetime writers (SSD wear insight)").into())];
    for p in ioview::lifetime_writers(&s.procs, 8) {
        life.push(B::Kv(p.name.clone(), metric::bytes(p.total_written as f64), Mood::Plain));
    }
    life.push(B::T(tr("Bytes since each process started. Long-lived heavy writers matter most for SSD endurance.").into(), Mood::Dim));
    let go = vec![B::Btns(vec![(tr("Find files to clean up").into(), Act::Tab(11), Tone::Primary, true)])];
    stack(ui, x, y, w, &[vols, drives, io, life, go])
}

fn network(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, &tr("Network"), &tr("How much data comes in and goes out, and which programs use the internet."));
    let Some(s) = m.snap.clone() else { return y };
    let mx = |q: &std::collections::VecDeque<f32>| q.iter().cloned().fold(50_000.0, f32::max) * 1.15;
    let rx: u64 = s.nets.iter().filter(|n| !n.name.starts_with("lo")).map(|n| n.rx_total).sum();
    let tx: u64 = s.nets.iter().filter(|n| !n.name.starts_with("lo")).map(|n| n.tx_total).sum();
    let c1 = vec![
        B::Hi("send", tr("Your connection").into()),
        B::Kv(tr("Download").into(), level::rate(s.net_rx_bps), Mood::Plain),
        chart_of(&m.hist.net_rx, mx(&m.hist.net_rx), "B/s", Mood::Good),
        B::Kv(tr("Upload").into(), level::rate(s.net_tx_bps), Mood::Plain),
        chart_of(&m.hist.net_tx, mx(&m.hist.net_tx), "B/s", Mood::Info),
        B::Kv(tr("Since the computer started").into(), format!("{} / {}", level::bytes(rx), level::bytes(tx)), Mood::Dim),
    ];
    let mut apps = vec![B::Hi("term", tr("Using the internet now").into())];
    for a in ioview::busiest_net(&m.slow.net_apps, 8) {
        apps.push(B::Kv(a.name.clone(), format!("{} ↓  {} ↑", level::rate(a.rx_bps), level::rate(a.tx_bps)), Mood::Plain));
    }
    if apps.len() == 1 {
        apps.push(B::T(tr("Hardly any internet traffic right now.").into(), Mood::Dim));
    }
    let mut conns = vec![B::Hi("float", tr("Open connections").into())];
    for (prog, remote, service) in ioview::outgoing(&m.slow.conns, 10) {
        conns.push(B::Kv(prog, if service.is_empty() { remote } else { format!("{remote} · {service}") }, Mood::Plain));
    }
    if conns.len() == 1 {
        conns.push(B::T(tr("Nothing matches.").into(), Mood::Dim));
    }
    stack(ui, x, y, w, &[c1, apps, conns])
}

// ---------------------------------------------------------------- cleanup

/// the Cleanup rows are numbered: caches from 0, big files from 100, duplicate sets from 200
pub fn clean_select(m: &mut M, i: usize) {
    let Ok(s) = m.clean.lock() else { return };
    let paths: Vec<std::path::PathBuf> = if i >= 200 {
        s.dups.get(i - 200).map(|g| cleanview::extras(g, true)).unwrap_or_default()
    } else if i >= 100 {
        s.files.get(i - 100).map(|f| vec![f.path.clone()]).unwrap_or_default()
    } else {
        s.caches.get(i).filter(|c| c.action != neri_monitor_core::cleanup::CacheAction::InfoOnly).map(|c| vec![c.path.clone()]).unwrap_or_default()
    };
    drop(s);
    let all_in = !paths.is_empty() && paths.iter().all(|p| m.c_sel.contains(p));
    for p in paths {
        if all_in {
            m.c_sel.remove(&p);
        } else {
            m.c_sel.insert(p);
        }
    }
    m.c_confirm = false;
}

fn cleanup(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, &tr("Cleanup"), &tr("Finds big files, copies of the same file and caches in your home folder. Nothing is deleted: what you pick goes to the Trash."));
    let s = m.clean.lock().unwrap();
    let mut head = vec![B::Hi("trash", tr("Scan").into())];
    if s.running {
        head.push(B::T(trf("{}: {} files, {} so far", &[&tr(&s.stage), &s.files_seen.to_string(), &metric::bytes(s.bytes_seen as f64)]), Mood::Plain));
        head.push(B::Btns(vec![(tr("Stop").into(), Act::Btn("c_stop"), Tone::Plain, true)]));
    } else if s.done {
        let caches: u64 = s.caches.iter().filter(|c| c.safe).map(|c| c.size).sum();
        let dups: u64 = s.dups.iter().map(|g| g.wasted()).sum();
        head.push(B::T(trf("Scanned {} files ({}). About {} can be freed safely.", &[&s.files_seen.to_string(), &metric::bytes(s.bytes_seen as f64), &metric::bytes((caches + dups) as f64)]), Mood::Good));
        head.push(B::Btns(vec![(tr("Scan again").into(), Act::Btn("c_scan"), Tone::Plain, true)]));
    } else {
        head.push(B::T(tr("Nothing has been scanned yet. The scan only reads; it changes nothing.").into(), Mood::Dim));
        head.push(B::Btns(vec![(tr("Scan my home folder").into(), Act::Btn("c_scan"), Tone::Primary, true)]));
    }
    let mut cards = vec![head];
    if !m.c_sel.is_empty() {
        let pl = cleanview::plan(&s, &m.c_sel);
        let mut sel = vec![B::Hi("check", trf("{} selected · {}", &[&pl.items.len().to_string(), &metric::bytes(pl.bytes as f64)]))];
        if m.c_confirm {
            for (p, contents) in pl.items.iter().take(5) {
                sel.push(B::T(format!("{}{}", cleanview::short_path(&p.to_string_lossy()), if *contents { tr("  (contents)") } else { "".into() }), Mood::Dim));
            }
            if pl.items.len() > 5 {
                sel.push(B::T(trf("... and {} more", &[&(pl.items.len() - 5).to_string()]), Mood::Dim));
            }
            sel.push(B::T(tr("Nothing is deleted permanently. You can restore these items from the Trash until you empty it.").into(), Mood::Good));
            sel.push(B::Btns(vec![(tr("Move to Trash").into(), Act::Btn("c_yes"), Tone::Danger, true), (tr("Cancel").into(), Act::Btn("c_no"), Tone::Plain, true)]));
        } else {
            sel.push(B::Btns(vec![(tr("Move to Trash…").into(), Act::Btn("c_trash"), Tone::Danger, true), (tr("Clear selection").into(), Act::Btn("c_clear"), Tone::Plain, true)]));
        }
        cards.push(sel);
    }
    let now = metric::now_ms() / 1000;
    let mark = |on: bool| if on { "[x] " } else { "[ ] " };
    if !s.caches.is_empty() {
        let mut c = vec![B::Hi("folder", tr("Caches and leftovers").into())];
        for (i, k) in s.caches.iter().enumerate().take(12) {
            let on = m.c_sel.contains(&k.path);
            let right = if k.action == neri_monitor_core::cleanup::CacheAction::InfoOnly { format!("{} · {}", metric::bytes(k.size as f64), tr("information only")) } else { metric::bytes(k.size as f64) };
            c.push(B::Row(format!("{}{}", mark(on), tr(&k.label)), right, Act::Sel(i), false, if k.safe { Mood::Plain } else { Mood::Warn }));
        }
        cards.push(c);
    }
    if !s.files.is_empty() {
        let mut c = vec![B::Hi("tile", tr("Biggest files").into())];
        for (i, f) in s.files.iter().enumerate().take(12) {
            let on = m.c_sel.contains(&f.path);
            let (tpl, n) = cleanview::age(now, f.modified);
            let when = if n.is_empty() { tr(tpl).to_string() } else { trf(tpl, &[&n]) };
            c.push(B::Row(format!("{}{}", mark(on), f.name()), format!("{} · {}", metric::bytes(f.size as f64), when), Act::Sel(100 + i), false, Mood::Plain));
        }
        cards.push(c);
    }
    if !s.dups.is_empty() {
        let mut c = vec![B::Hi("keys", tr("Copies of the same file").into()), B::T(tr("Picking a set selects all copies but the oldest.").into(), Mood::Dim)];
        for (i, g) in s.dups.iter().enumerate().take(8) {
            let on = cleanview::extras(g, true).iter().all(|p| m.c_sel.contains(p));
            c.push(B::Row(format!("{}{} ×{}", mark(on), g.files[0].name(), g.files.len()), trf("{} wasted", &[&metric::bytes(g.wasted() as f64)]), Act::Sel(200 + i), false, Mood::Plain));
        }
        cards.push(c);
    }
    drop(s);
    stack(ui, x, y, w, &cards)
}

// ---------------------------------------------------------------- history

fn history(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, &tr("History"), &tr("What happened while you were away: slow moments with their cause, the busiest programs, crashes and restarts."));
    let rec = m.prefs.record;
    let ranges: Vec<(String, Act, Tone, bool)> = ["Last hour", "Last 24 hours", "Last 7 days"].iter().enumerate().map(|(i, n)| (tr(n).to_string(), Act::Btn(["h_r0", "h_r1", "h_r2"][i]), if m.h_range == i { Tone::Primary } else { Tone::Plain }, true)).collect();
    let ctl = vec![
        B::Hi("leaf", tr(if rec { "Recording" } else { "Not recording" }).into()),
        B::T(tr(if rec { "A sample of the load is written down once a minute, on this computer only." } else { "Nothing is written down until you start recording. The charts show only samples that exist already." }).into(), Mood::Dim),
        B::Btns(vec![(tr(if rec { "Stop recording" } else { "Start recording" }).into(), Act::Btn("rec"), Tone::Plain, true)]),
        B::Gap(4),
        B::Btns(ranges),
    ];
    let now = neri_monitor_core::history::epoch_now();
    let v = histview::in_range(&m.samples, now, m.h_range);
    let mut cards = vec![ctl];
    if v.len() < 3 {
        cards.push(vec![B::Hi("pin", tr("Not enough history yet").into()), B::T(tr("Neri Monitor records one sample per minute while it is open (or all the time if background recording is on). Come back in a few minutes.").into(), Mood::Dim)]);
    } else {
        let cpu: Vec<f32> = histview::downsample(&v.iter().map(|s| s.cpu).collect::<Vec<_>>(), 240);
        let mem: Vec<f32> = histview::downsample(&v.iter().map(|s| s.mem).collect::<Vec<_>>(), 240);
        let stat = |d: &[f32]| trf("lowest {} · average {} · highest {}", &[&format!("{:.0} %", d.iter().cloned().fold(f32::MAX, f32::min)), &format!("{:.0} %", d.iter().sum::<f32>() / d.len().max(1) as f32), &format!("{:.0} %", d.iter().cloned().fold(0.0, f32::max))]);
        cards.push(vec![B::Hi("bolt", tr("Processor").into()), B::Chart(cpu.clone(), 100.0, stat(&cpu), Mood::Info), B::Hi("tile", tr("Memory").into()), B::Chart(mem.clone(), 100.0, stat(&mem), Mood::Good)]);
        let eps = histview::episodes(&v);
        let mut slow = vec![B::Hi("clock", tr("Slow moments").into())];
        if eps.is_empty() {
            slow.push(B::T(tr("No slow moments in this period.").into(), Mood::Good));
        }
        for e in eps.iter().take(8) {
            let mins = ((e.end - e.start) / 60).max(1);
            slow.push(B::Kv(neri_monitor_core::history::stamp(e.start), trf("for about {} min", &[&mins.to_string()]), Mood::Warn));
            slow.push(B::T(trf("Your computer was slow because {}.", &[&trf(e.cause_tpl, &[&e.culprit])]), Mood::Dim));
        }
        cards.push(slow);
        let (bc, bm) = histview::busiest(&v);
        let mut top = vec![B::Hi("term", tr("Busiest programs in this period").into())];
        for (n, mins, avg) in bc.iter().take(5) {
            top.push(B::Kv(n.clone(), trf("{} min · avg {}", &[&mins.to_string(), &format!("{avg:.0}%")]), Mood::Plain));
        }
        top.push(B::Gap(4));
        top.push(B::T(tr("Held the most memory").into(), Mood::Dim));
        for (n, mins, avg) in bm.iter().take(5) {
            top.push(B::Kv(n.clone(), trf("{} min · avg {}", &[&mins.to_string(), &level::bytes((*avg * 1_048_576.0) as u64)]), Mood::Plain));
        }
        cards.push(top);
    }
    // crashes and restarts
    let mut cr = vec![B::Hi("bellx", tr("Crashes and restarts").into())];
    let sd = &m.slow.shutdown;
    if sd.checked {
        cr.push(B::Kv(tr("Last restart").into(), String::new(), Mood::Dim));
        cr.push(B::T(sd.plain.clone(), Mood::Plain));
    }
    let list: Vec<&neri_monitor_core::data::CrashReport> = m.slow.crashes.iter().filter(|r| histview::crash_matches(r.kind, m.h_filter)).collect();
    if m.slow.crashes.is_empty() {
        cr.push(B::T(tr("No crash or panic reports in the last 30 days.").into(), Mood::Good));
    } else {
        let chips: Vec<(String, Act, Tone, bool)> = histview::CRASH_FILTERS.iter().enumerate().map(|(i, n)| (tr(n).to_string(), Act::Btn(["h_f0", "h_f1", "h_f2", "h_f3", "h_f4"][i]), if m.h_filter == i { Tone::Primary } else { Tone::Plain }, true)).collect();
        cr.push(B::Btns(chips));
        cr.push(B::T(trf("{} reports in the last 30 days", &[&list.len().to_string()]), Mood::Dim));
        for (i, r) in list.iter().enumerate().take(15) {
            cr.push(B::Row(format!("{} · {}", tr(r.kind.label()), r.headline), r.when.clone(), Act::Pick(i), m.sel == Some(i), Mood::Warn));
            if m.sel == Some(i) {
                cr.push(B::T(r.plain.clone(), Mood::Plain));
                for (k, val) in r.details.iter().take(6) {
                    cr.push(B::Kv(k.clone(), val.clone(), Mood::Dim));
                }
            }
        }
    }
    cards.push(cr);
    stack(ui, x, y, w, &cards)
}

// ---------------------------------------------------------------- performance, details, timeline

pub const PERF_TABS: &[&str] = &["Processor", "Memory", "Graphics", "Storage", "Network", "Power & heat"];

fn gpu_devices(m: &mut M) -> Vec<neri_monitor_core::collect::gpu::Info> {
    if let Some((t, v)) = &m.gpus {
        if t.elapsed() < std::time::Duration::from_secs(10) {
            return v.clone();
        }
    }
    let fs = metric::Fs::real();
    let ids = fs.read("usr/share/hwdata/pci.ids").or_else(|_| fs.read("usr/share/misc/pci.ids")).unwrap_or_default();
    let v = neri_monitor_core::collect::gpu::describe(&fs, &ids);
    m.gpus = Some((std::time::Instant::now(), v.clone()));
    v
}

fn chart_of(q: &std::collections::VecDeque<f32>, max: f32, unit: &str, mood: Mood) -> B {
    let v: Vec<f32> = q.iter().cloned().collect();
    B::Chart(v.clone(), max, format!("{} {:.0} {unit}", tr("now"), v.last().copied().unwrap_or(0.0)), mood)
}

fn performance(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, &tr("Performance"), &tr("Live charts of the last few minutes."));
    let tabs: Vec<(String, Act, Tone, bool)> = PERF_TABS.iter().enumerate().map(|(i, n)| (tr(n).to_string(), Act::Btn(["perf0", "perf1", "perf2", "perf3", "perf4", "perf5"][i]), if m.perf_tab == i { Tone::Primary } else { Tone::Plain }, true)).collect();
    let mut y = y + card(ui, x, y, w, &[B::Btns(tabs)]) + GAP;
    let Some(s) = m.snap.clone() else { return y };
    let cards: Vec<Vec<B>> = match m.perf_tab {
        0 => {
            let mut c = vec![B::Hi("bolt", tr("Processor").into()), chart_of(&m.hist.cpu, 100.0, "%", Mood::Info)];
            if !s.cpu_brand.is_empty() {
                c.push(B::Kv(tr("Model").into(), s.cpu_brand.clone(), Mood::Plain));
            }
            c.push(B::Kv(tr("Load").into(), tr(words::load_word(s.cpu_total).0).to_string(), sev_mood(words::load_word(s.cpu_total).1)));
            c.push(B::Kv(tr("Clock").into(), format!("{} MHz", s.cpu_freq_mhz), Mood::Plain));
            if let Some(l) = m.slow.speed_limit {
                c.push(B::Kv(tr("Speed limit").into(), format!("{l} %"), if l < 100 { Mood::Warn } else { Mood::Plain }));
            }
            let mut cores = vec![B::Hi("gauge", trf("Per-core load - {} logical cores", &[&s.cores.len().to_string()]))];
            for (i, v) in s.cores.iter().enumerate() {
                cores.push(B::Bar(format!("{} {i}", tr("core")), v / 100.0, format!("{v:.0} %"), load_mood(*v, 60.0, 85.0)));
            }
            vec![c, cores]
        }
        1 => {
            let mv = words::memory_verdict(&s, &m.hist);
            let mut c = vec![B::Hi("tile", tr("Memory").into()), chart_of(&m.hist.mem, 100.0, "%", sev_mood(mv.sev))];
            c.push(B::Kv(tr("In use").into(), metric::bytes(s.mem_used as f64), Mood::Plain));
            c.push(B::Kv(tr("Available").into(), metric::bytes(s.mem_avail as f64), Mood::Plain));
            c.push(B::Kv(tr("Total").into(), metric::bytes(s.mem_total as f64), Mood::Dim));
            if s.swap_total > 0 {
                c.push(B::Kv(tr("Swap").into(), format!("{} / {}", metric::bytes(s.swap_used as f64), metric::bytes(s.swap_total as f64)), Mood::Plain));
            }
            if let Some((some, full)) = s.psi_mem {
                c.push(B::Kv(tr("Programs waiting for memory").into(), format!("{some:.1} % / {full:.1} %"), if some > 10.0 { Mood::Warn } else { Mood::Plain }));
            }
            c.push(B::T(tr(mv.reason).into(), sev_mood(mv.sev)));
            c.push(B::T(tr("Memory the system keeps to work faster does not count as used.").into(), Mood::Dim));
            vec![c]
        }
        2 => {
            let devs = gpu_devices(m);
            let all = m.hub.lock().map(|h| h.latest.clone()).unwrap_or_default();
            let off = perf::firmware_off(&all);
            let mut cs = vec![];
            if devs.is_empty() {
                cs.push(vec![B::Hi("tile", tr("Graphics").into()), B::T(tr("No graphics device was found on the PCI bus. This computer may use a framebuffer or a virtual display.").into(), Mood::Dim)]);
            }
            if off && !devs.iter().any(|d| d.kind == neri_monitor_core::collect::gpu::Kind::Dedicated) {
                cs.push(vec![B::Hi("tile", tr("Dedicated graphics card").into()), B::T(tr("Switched off by the laptop's firmware (an Eco or power-saving graphics mode). That is normal: it saves battery, and it is not a fault. Programs use the graphics built into the processor.").into(), Mood::Dim)]);
            }
            for d in &devs {
                let r = perf::gpu_readings(&all, &d.id);
                let (words_, ok) = perf::gpu_state_words(d, off);
                let kind = tr(if d.kind == neri_monitor_core::collect::gpu::Kind::Integrated { "built into the processor" } else { "separate card" });
                let mut c = vec![B::Hi("tile", d.name.clone()), B::Kv(tr("Kind").into(), kind.into(), Mood::Plain), B::T(tr(words_).into(), if ok { Mood::Dim } else { Mood::Warn })];
                if let Some(b) = r.busy_pct {
                    c.push(B::Bar(tr(if r.busy_estimated { "Load (estimated from idle time)" } else { "Load" }).into(), b / 100.0, format!("{b:.0} %"), load_mood(b, 60.0, 85.0)));
                }
                if let (Some(u), Some(t)) = (r.vram_used, r.vram_total) {
                    c.push(B::Bar(tr("Video memory").into(), (u / t.max(1.0)) as f32, format!("{} / {}", metric::bytes(u), metric::bytes(t)), Mood::Plain));
                }
                for (label, v) in [("Temperature", &r.temp), ("Clock", &r.clock), ("Power", &r.power)] {
                    if let Some(v) = v {
                        c.push(B::Kv(tr(label).into(), v.clone(), Mood::Plain));
                    }
                }
                if !r.any() {
                    c.push(B::T(tr(perf::gpu_no_readings(d.awake, d.vendor)).into(), Mood::Dim));
                }
                cs.push(c);
            }
            cs
        }
        3 => {
            let mut c = vec![B::Hi("folder", tr("Storage").into())];
            for d in perf::real_disks(&s) {
                let u = perf::disk_used_pct(d);
                c.push(B::Bar(format!("{} {}", d.mount, d.name), u / 100.0, trf("{} free of {}", &[&metric::bytes(d.avail as f64), &metric::bytes(d.total as f64)]), load_mood(u, 82.0, 92.0)));
            }
            let mut io = vec![B::Hi("bolt", tr("Reading and writing").into()), chart_of(&m.hist.disk_r, (m.hist.disk_r.iter().cloned().fold(1.0, f32::max)) * 1.3, "B/s", Mood::Info)];
            io.push(B::Kv(tr("Read").into(), level::rate(s.disk_read_bps), Mood::Plain));
            io.push(B::Kv(tr("Write").into(), level::rate(s.disk_write_bps), Mood::Plain));
            let mut dr = vec![B::Hi("check", tr("Drive health").into())];
            for d in &m.slow.drives {
                dr.push(B::Kv(if d.media_name.is_empty() { d.device.clone() } else { d.media_name.clone() }, if d.smart.is_empty() { tr("Drive health is not reported").to_string() } else { d.smart.clone() }, Mood::Plain));
            }
            if m.slow.drives.is_empty() {
                dr.push(B::T(tr("Drive health is not reported").into(), Mood::Dim));
            }
            vec![c, io, dr]
        }
        4 => {
            let mx = |q: &std::collections::VecDeque<f32>| q.iter().cloned().fold(1.0, f32::max) * 1.3;
            let mut c = vec![B::Hi("send", tr("Network").into()), chart_of(&m.hist.net_rx, mx(&m.hist.net_rx), "B/s", Mood::Good)];
            c.push(B::Kv(tr("Down").into(), level::rate(s.net_rx_bps), Mood::Plain));
            c.push(B::Kv(tr("Up").into(), level::rate(s.net_tx_bps), Mood::Plain));
            let mut ifs = vec![B::Hi("float", tr("Connections").into())];
            for n in s.nets.iter().filter(|n| n.name != "lo") {
                ifs.push(B::Kv(n.name.clone(), trf("{} down, {} up.", &[&level::rate(n.rx_bps), &level::rate(n.tx_bps)]), Mood::Plain));
            }
            vec![c, ifs]
        }
        _ => {
            let h = m.hub.lock().map(|h| h.latest.clone()).unwrap_or_default();
            let mut c = vec![B::Hi("sun", tr("Power & heat").into())];
            for id in ["bat.power_w", "bat.percent", "cpu.power.pkg_w"] {
                if let Some(r) = h.iter().find(|r| r.id == id) {
                    c.push(B::Kv(tr(&r.label).into(), r.shown(), if r.is_ok() { Mood::Plain } else { Mood::Dim }));
                }
            }
            if let Some(r) = neri_monitor_core::collect::sensors::cpu_package(&h) {
                c.push(B::Kv(tr("Processor temperature").into(), r.shown(), Mood::Plain));
            }
            if let Some(b) = &m.slow.battery {
                if let Some(p) = b.percent {
                    c.push(B::Kv(tr("Battery").into(), format!("{p} % · {}", b.state), Mood::Plain));
                }
            }
            c.push(B::T(tr("Linux does not report battery use per program, so none is shown and none is guessed.").into(), Mood::Dim));
            vec![c]
        }
    };
    y += stack(ui, x, y, w, &cards);
    y
}

fn details(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, "Details", "Every reading of the machine, with where it comes from. A reading that is missing shows why, never a zero.");
    let h = m.hub.lock().map(|h| h.latest.clone()).unwrap_or_default();
    if h.is_empty() {
        return y + card(ui, x, y, w, &[B::T("Reading the machine…".into(), Mood::Dim)]);
    }
    let groups: &[(&str, &[&str])] = &[("Processor", &["cpu."]), ("Memory", &["mem.", "swap.", "zram.", "vm."]), ("Disks", &["disk."]), ("Power and battery", &["bat", "ac.", "platform."]), ("Graphics", &["gpu."]), ("Network", &["net."]), ("Temperatures", &["temp.", "thermal."]), ("Fans and power sensors", &["fan.", "power."])];
    let mut cards = vec![];
    for (name, pre) in groups {
        let rows: Vec<&metric::Metric> = h.iter().filter(|r| pre.iter().any(|p| r.id.starts_with(p))).collect();
        if rows.is_empty() {
            continue;
        }
        let mut c = vec![B::H(trf("{} · {} readings", &[tr(name), &rows.len().to_string()]))];
        for r in rows {
            let mood = match &r.state {
                State::Ok => Mood::Plain,
                State::Stale => Mood::Warn,
                _ => Mood::Dim,
            };
            c.push(B::Kv(r.label.clone(), r.shown(), mood));
        }
        cards.push(c);
    }
    stack(ui, x, y, w, &cards)
}

fn timeline(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, "Timeline", "A reading over time, and what happened during it. Turn recording on in Settings to keep a history between sessions.");
    let store = m.hub.lock().ok().and_then(|h| h.store.clone());
    let Some(st) = store else { return y };
    let now = metric::now_ms() as i64;
    let (pts, ev) = st.lock().map(|g| (g.series("cpu.load1", now - 3_600_000, now, 200).unwrap_or_default(), g.events(now - 86_400_000, now).unwrap_or_default())).unwrap_or_default();
    let data: Vec<f32> = pts.iter().map(|p| p.avg as f32).collect();
    let max = data.iter().cloned().fold(1.0, f32::max) * 1.1;
    let mut cards = vec![vec![B::H("Load, last hour".into()), B::Chart(data, max, trf("{} readings", &[&pts.len().to_string()]), Mood::Info)]];
    let mut e = vec![B::H("Events, last 24 hours".into())];
    if ev.is_empty() {
        e.push(B::T("None recorded.".into(), Mood::Dim));
    }
    for x in ev.iter().rev().take(30) {
        e.push(B::Row(x.title.clone(), x.kind.clone(), Act::Block, false, if x.severity == "error" { Mood::Bad } else if x.severity == "warning" { Mood::Warn } else { Mood::Plain }));
    }
    cards.push(e);
    stack(ui, x, y, w, &cards)
}

// ---------------------------------------------------------------- investigate

fn investigate(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, &tr("Investigate"), &tr("Ask a question. The answer shows what was measured, what was ruled out, how sure it is and what it cannot see."));
    let qs: Vec<(String, Act, Tone, bool)> = inv::QUESTIONS.iter().enumerate().map(|(i, (_, q))| (tr(q).to_string(), Act::Ask(i), Tone::Plain, true)).collect();
    // the buttons wrap onto rows of two so the long questions fit
    let mut cards = vec![];
    for pair in qs.chunks(2) {
        cards.push(pair.to_vec());
    }
    let mut c0 = vec![B::H(tr("What do you want to know?").into())];
    for pair in cards {
        c0.push(B::Btns(pair));
    }
    let mut all = vec![c0];
    if let Some(a) = &m.answer {
        let (word, mood) = match a.verdict {
            inv::Verdict::Found => ("Found", Mood::Warn),
            inv::Verdict::NothingFound => ("Nothing found", Mood::Good),
            inv::Verdict::CannotTell => ("Cannot tell", Mood::Info),
        };
        let sure = match a.confidence {
            inv::Confidence::High => "sure",
            inv::Confidence::Medium => "fairly sure",
            inv::Confidence::Low => "not sure",
        };
        let mut c = vec![B::H(tr(a.question).to_string()), B::Kv(tr(word).into(), tr(sure).into(), mood), B::T(tpat(&a.summary), Mood::Plain)];
        let list = |head: &str, items: &[String], c: &mut Vec<B>| {
            if !items.is_empty() {
                c.push(B::Gap(4));
                c.push(B::T(tr(head).into(), Mood::Dim));
                for i in items {
                    c.push(B::T(format!("•  {}", tpat(i)), Mood::Plain));
                }
            }
        };
        if !a.evidence.is_empty() {
            c.push(B::Gap(4));
            c.push(B::T(tr("What was measured").into(), Mood::Dim));
            for (k, v) in &a.evidence {
                c.push(B::Kv(tpat(k), tpat(v), Mood::Plain));
            }
        }
        list("Likely causes", &a.causes, &mut c);
        list("Ruled out", &a.ruled_out, &mut c);
        list("What to do", &a.actions, &mut c);
        list("What this cannot see", &a.limits, &mut c);
        all.push(c);
    }
    stack(ui, x, y, w, &all)
}

pub fn ask(m: &mut M, i: usize) {
    let Some((id, _)) = inv::QUESTIONS.get(i) else { return };
    if m.tab != 6 && *id != "slow" {
        m.goto(6);
    } else if m.tab != 6 {
        m.goto(6);
    }
    let boot = if *id == "boot" {
        if m.boot_text.is_none() {
            let run = |a: &[&str]| std::process::Command::new("systemd-analyze").args(a).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
            let mut t = run(&[]);
            t.push('\n');
            t.push_str(&run(&["blame"]).lines().take(15).collect::<Vec<_>>().join("\n"));
            m.boot_text = Some(t);
        }
        m.boot_text.clone()
    } else {
        None
    };
    let (cur, store, top_cpu, top_mem) = match m.hub.lock() {
        Ok(h) => (h.latest.clone(), h.store.clone(), h.top_cpu.clone(), h.top_mem.clone()),
        Err(_) => return,
    };
    let Some(store) = store else { return };
    let Ok(g) = store.lock() else { return };
    let input = inv::Input { now_ms: metric::now_ms() as i64, store: &g, cur: &cur, threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1), top_cpu, top_mem, analyze: boot.as_deref() };
    m.answer = Some(inv::run(id, &input));
}

// ---------------------------------------------------------------- hardware, settings, the rest

fn hardware(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, "Hardware", "What this computer is made of. Serial numbers are never read.");
    let facts = m.hub.lock().map(|h| h.facts.clone()).unwrap_or_default();
    if facts.is_empty() {
        return y + card(ui, x, y, w, &[B::T("Reading the hardware…".into(), Mood::Dim)]);
    }
    let mut secs: Vec<&str> = vec![];
    for f in &facts {
        if !secs.contains(&f.section) {
            secs.push(f.section);
        }
    }
    let mut cards = vec![];
    for s in secs {
        let mut c = vec![B::H(s.to_string())];
        for f in facts.iter().filter(|f| f.section == s) {
            let v = match (&f.value, &f.state) {
                (Some(v), _) => v.clone(),
                (None, State::Denied { why, .. }) => format!("needs permission: {why}"),
                (None, State::Unavailable(why)) => format!("— ({why})"),
                _ => "—".into(),
            };
            c.push(B::Kv(f.key.clone(), v, Mood::Plain));
        }
        cards.push(c);
    }
    stack(ui, x, y, w, &cards)
}

fn settings(ui: &mut Ui, m: &mut M, x: i32, y: i32, w: i32) -> i32 {
    let y = title(ui, x, y, w, "Settings", "The monitor's own history. Recording is off until you turn it on; it stays on this computer.");
    let (readings, events) = m.hub.lock().ok().and_then(|h| h.store.clone()).and_then(|s| s.lock().ok().map(|g| g.count())).unwrap_or((0, 0));
    let rec = m.prefs.record;
    let mut c1 = vec![B::Hi("leaf", "History".into()), B::T("It holds numbers (load, memory, temperatures, battery, disk), the names of the busiest programs and events such as crashes. Nothing is sent anywhere.".into(), Mood::Dim), B::Kv("Recording".into(), if rec { "on".into() } else { "off".into() }, if rec { Mood::Good } else { Mood::Dim }), B::Btns(vec![(if rec { "Turn recording off".into() } else { "Turn recording on".into() }, Act::Btn("rec"), Tone::Primary, true)])];
    c1.push(B::Gap(6));
    c1.push(B::Kv("Keep for".into(), trf("{} days", &[&m.prefs.keep_days.to_string()]), Mood::Plain));
    c1.push(B::Btns([7i64, 30, 90, 365].iter().map(|d| (trf("{} days", &[&d.to_string()]), Act::Btn(match d { 7 => "keep7", 30 => "keep30", 90 => "keep90", _ => "keep365" }), if m.prefs.keep_days == *d { Tone::Primary } else { Tone::Plain }, true)).collect()));
    let mut c2 = vec![B::Hi("folder", "The history file".into()), B::Kv("Readings kept".into(), readings.to_string(), Mood::Plain), B::Kv("Events kept".into(), events.to_string(), Mood::Plain)];
    c2.push(B::Btns(vec![("Export as CSV".into(), Act::Btn("export"), Tone::Plain, true), ("Forget everything".into(), Act::Btn("forget"), Tone::Danger, true)]));
    if m.confirm {
        c2.push(B::T("Erase every reading, event and finding? This cannot be undone.".into(), Mood::Warn));
        c2.push(B::Btns(vec![("Erase".into(), Act::Btn("forget_yes"), Tone::Danger, true), ("Cancel".into(), Act::Btn("forget_no"), Tone::Plain, true)]));
    }
    stack(ui, x, y, w, &[c1, c2])
}

pub fn button(m: &mut M, id: &'static str) {
    let pid = m.sel.map(|p| p as u32);
    let run = |m: &mut M, a: Action, label: &str| {
        let Some(pid) = pid else { return };
        match pa::check(a, pid, std::process::id(), pa::owner_of(pid), pa::my_uid(), false) {
            Err(e) => m.toast(e.text()),
            Ok(()) => match pa::run(a, pid) {
                Ok(()) => m.toast(format!("{label}: done (pid {pid}).")),
                Err(e) => m.toast(format!("{label} failed: {e}")),
            },
        }
    };
    match id {
        "s_k_failed" | "s_k_apps" | "s_k_services" | "s_k_system" | "s_k_all" => {
            m.s_chip = Some(match id { "s_k_failed" => Chip::Failed, "s_k_services" => Chip::Services, "s_k_system" => Chip::System, "s_k_all" => Chip::All, _ => Chip::Apps });
            m.sel = None;
            m.s_confirm = false;
        }
        "s_toggle" => m.s_confirm = true,
        "s_no" => m.s_confirm = false,
        "s_yes" => {
            m.s_confirm = false;
            startup_apply(m);
        }
        "perf0" | "perf1" | "perf2" | "perf3" | "perf4" | "perf5" => m.perf_tab = id[4..].parse().unwrap_or(0),
        "c_scan" => {
            m.clean_started = true;
            m.c_sel.clear();
            m.c_confirm = false;
            neri_monitor_core::cleanup::start(&m.clean, neri_monitor_core::cleanup::ScanOptions { min_size: 50 << 20, dup_min: 5 << 20, include_hidden: false }, m.clean_cancel.clone());
        }
        "c_stop" => m.clean_cancel.store(true, std::sync::atomic::Ordering::Relaxed),
        "c_clear" => m.c_sel.clear(),
        "c_trash" => m.c_confirm = true,
        "c_no" => m.c_confirm = false,
        "c_yes" => {
            m.c_confirm = false;
            let msg = {
                let mut s = m.clean.lock().unwrap();
                let p = cleanview::plan(&s, &m.c_sel);
                let o = cleanview::apply(&mut s, &p);
                if o.failed.is_empty() { trf("Moved {} item(s) to the Trash ({}). Restore them from the Trash if needed.", &[&o.ok.to_string(), &metric::bytes(p.bytes as f64)]) } else { trf("Moved {}; {} could not be moved: {}", &[&o.ok.to_string(), &o.failed.len().to_string(), &o.failed[0]]) }
            };
            m.c_sel.clear();
            m.toast(msg);
        }
        "h_r0" | "h_r1" | "h_r2" => m.h_range = id[3..].parse().unwrap_or(1),
        "h_f0" | "h_f1" | "h_f2" | "h_f3" | "h_f4" => {
            m.h_filter = id[3..].parse().unwrap_or(0);
            m.sel = None;
        }
        "p_group" => {
            m.p_group = !m.p_group;
            m.sel = None;
        }
        "p_sort" => m.p_sort = m.p_sort.next(),
        "p_k_all" | "p_k_apps" | "p_k_sys" | "p_k_help" => {
            m.p_kind = match id { "p_k_apps" => Some(KindFilter::Apps), "p_k_sys" => Some(KindFilter::System), "p_k_help" => Some(KindFilter::Helpers), _ => None };
            m.sel = None;
        }
        "p_end" => run(m, Action::End, "End"),
        "p_pause" => run(m, Action::Pause, "Pause"),
        "p_resume" => run(m, Action::Resume, "Resume"),
        "p_nice" => run(m, Action::Nice(10), "Lower priority"),
        "p_kill" => run(m, Action::ForceEnd, "Force end"),
        "rec" => {
            m.prefs.record = !m.prefs.record;
            m.record_flag.store(m.prefs.record, std::sync::atomic::Ordering::Relaxed);
            let _ = neri_monitor_core::prefs::save(&m.prefs);
        }
        "keep7" | "keep30" | "keep90" | "keep365" => {
            m.prefs.keep_days = id.trim_start_matches("keep").parse().unwrap_or(90);
            let _ = neri_monitor_core::prefs::save(&m.prefs);
        }
        "export" => {
            let now = metric::now_ms() as i64;
            let out = neri_px::paths::home().join(format!("neri-monitor-{}.csv", now / 1000));
            let csv = m.hub.lock().ok().and_then(|h| h.store.clone()).and_then(|s| s.lock().ok().and_then(|g| g.export_csv("", 0, now).ok()));
            match csv.map(|c| std::fs::write(&out, c)) {
                Some(Ok(())) => m.toast(format!("Written to {}", out.display())),
                _ => m.toast("Could not write the file."),
            }
        }
        "forget" => m.confirm = true,
        "forget_no" => m.confirm = false,
        "forget_yes" => {
            m.confirm = false;
            let ok = m.hub.lock().ok().and_then(|h| h.store.clone()).and_then(|s| s.lock().ok().map(|mut g| g.forget().is_ok())).unwrap_or(false);
            m.toast(if ok { "The history is empty." } else { "Could not erase the history." });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, app: &str, cpu: f32, mem: u64) -> ProcInfo {
        ProcInfo { pid, name: format!("{app}{pid}"), exe: "/usr/bin/x".into(), app: app.into(), cpu, mem, ..Default::default() }
    }

    #[test]
    fn the_processes_page_folds_sorts_and_counts() {
        let procs = vec![p(1, "Web", 1.0, 10), p(2, "Web", 2.0, 500), p(3, "Clock", 9.0, 5)];
        let g = proc_view(&procs, true, None, SortBy::Cpu);
        assert_eq!(g.rows.len(), 2, "two applications");
        assert_eq!(g.rows[0].name, "Clock", "busiest first");
        assert_eq!(g.rows[1].count, 2);
        assert_eq!(g.rows[1].mem, 510);
        assert_eq!(g.counts.values().sum::<usize>(), 2);
        let one = proc_view(&procs, false, None, SortBy::Memory);
        assert_eq!(one.rows.len(), 3);
        assert_eq!(one.rows[0].pid, 2);
        // a class chip that nothing matches leaves an empty list but keeps the counts to choose from
        let none = proc_view(&procs, true, Some(KindFilter::CommandLine), SortBy::Cpu);
        assert!(none.rows.is_empty() || none.rows.iter().all(|r| KindFilter::of(r.kind) == KindFilter::CommandLine));
        assert_eq!(none.counts.values().sum::<usize>(), 2);
    }

    #[test]
    fn the_why_buttons_on_the_tiles_open_the_matching_investigations() {
        let id = |i: usize| inv::QUESTIONS[i].0;
        assert_eq!((id(0), id(3), id(4), id(6)), ("slow", "memory", "disk", "network"));
        // each of them runs and answers, with nothing measured it says it cannot tell or found nothing
        let store = neri_monitor_core::store::Store::open(&std::env::temp_dir().join(format!("neri-px-why-{}.db", std::process::id())), 0).0;
        let input = inv::Input { now_ms: 1_000_000, store: &store, cur: &[], threads: 4, top_cpu: vec![], top_mem: vec![], analyze: None };
        for q in [0, 3, 4, 6] {
            let a = inv::run(inv::QUESTIONS[q].0, &input);
            assert!(!a.summary.is_empty());
        }
    }

    /// every fixed sentence an investigation can say with nothing measured has a Russian and a Portuguese text
    #[test]
    fn the_investigation_answers_are_translated() {
        let _g = crate::model::LANG_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let store = neri_monitor_core::store::Store::open(&std::env::temp_dir().join(format!("neri-px-tr-{}.db", std::process::id())), 0).0;
        let input = inv::Input { now_ms: 1_000_000, store: &store, cur: &[], threads: 4, top_cpu: vec![], top_mem: vec![], analyze: None };
        let mut missing = vec![];
        for lang in ["ru", "pt-BR"] {
            neri_monitor_core::i18n::set(lang);
            for (id, _) in inv::QUESTIONS {
                let a = inv::run(id, &input);
                for t in std::iter::once(&a.summary).chain(a.causes.iter()).chain(a.ruled_out.iter()).chain(a.actions.iter()).chain(a.limits.iter()) {
                    if tpat(t) == *t {
                        missing.push(format!("{lang}/{id}: {t}"));
                    }
                }
            }
        }
        neri_monitor_core::i18n::set("");
        assert!(missing.is_empty(), "no translation: {missing:#?}");
    }
}
