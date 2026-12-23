//! The window's state and its drawing. Every number comes from the core (the hub's readings, the classic snapshot, the desktop's own health); this file only
//! decides where things go. Pages are in `pages.rs`.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use neri_monitor_core::data::{self, SharedRef, Slow, Snapshot};
use neri_monitor_core::diagnostics::{self, Check, Thresholds};
use neri_monitor_core::hub::{self, HubRef};
use neri_monitor_core::investigate::Answer;
use neri_monitor_core::neri::Fetched;
use neri_monitor_core::state::History;
use neri_px::gfx::R;
use neri_px::ui::Cur;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Block,
    Bg,
    Tab(usize),
    Btn(&'static str),
    /// a row of the list on the page (an index)
    Pick(usize),
    Ask(usize),
    /// toggle an item of the Cleanup page in the selection (an index; see `pages::clean_select`)
    Sel(usize),
}

impl neri_px::ui::Action for Act {
    fn block() -> Self {
        Act::Block
    }
}
pub type Ui<'a, 'b> = neri_px::ui::Ui<'a, 'b, Act>;

pub enum Fx {
    Close,
    /// start another program (the classic window for a page that is not drawn here yet)
    Spawn(String, Vec<(String, String)>),
    Copy(String),
}

pub const TABS: &[(&str, &str)] = &[
    ("Overview", "gauge"),
    ("Health", "check"),
    ("Processes", "term"),
    ("Performance", "bolt"),
    ("Details", "keys"),
    ("Timeline", "pin"),
    ("Investigate", "search"),
    ("Startup", "power"),
    ("Storage", "folder"),
    ("Network", "float"),
    ("Hardware", "gear"),
    ("Cleanup", "trash"),
    ("History", "leaf"),
    ("Diagnostics", "calc"),
    ("Settings", "gear"),
];
pub const SIDEBAR: i32 = 212;

pub struct M {
    pub look: neri_px::look::Look,
    pub w: i32,
    pub h: i32,
    pub tab: usize,
    pub scroll: Vec<i32>,
    pub content_h: i32,
    pub ptr: Option<(f64, f64)>,
    pub shared: SharedRef,
    pub hub: HubRef,
    pub snap: Option<Snapshot>,
    pub slow: Slow,
    pub hist: History,
    pub findings: Vec<Check>,
    pub health: Option<Fetched>,
    pub health_rx: Option<std::sync::mpsc::Receiver<Fetched>>,
    pub health_at: Option<Instant>,
    pub seen_seq: u64,
    pub prefs: neri_monitor_core::prefs::Prefs,
    pub record_flag: Arc<std::sync::atomic::AtomicBool>,
    pub sel: Option<usize>,
    pub confirm: bool,
    pub answer: Option<Answer>,
    pub boot_text: Option<String>,
    pub fx: Vec<Fx>,
    pub toast: Option<(String, Instant)>,
    pub full: bool,
    pub active_at: Instant,
    /// the Processes page: folded into applications, the class chip, the sort
    pub p_group: bool,
    pub p_kind: Option<neri_monitor_core::proclist::KindFilter>,
    pub p_sort: neri_monitor_core::proclist::SortBy,
    /// the Startup page: the chip, and a switch waiting for the person's yes
    pub s_chip: Option<neri_monitor_core::startview::Chip>,
    pub s_confirm: bool,
    /// the Performance page: the tab, and the graphics devices (looked up every ten seconds, the name file is large)
    pub perf_tab: usize,
    /// the History page: the minute-by-minute samples, the per-app totals, the range chip, the crash filter
    pub samples: Vec<neri_monitor_core::history::Sample>,
    pub usage: neri_monitor_core::history::UsageStore,
    pub h_range: usize,
    pub h_filter: usize,
    /// the Cleanup page: the scan (a thread fills it), the way to stop it, what is selected, and the Trash question waiting for a yes
    pub clean: neri_monitor_core::cleanup::ScanRef,
    pub clean_cancel: Arc<std::sync::atomic::AtomicBool>,
    pub clean_started: bool,
    pub c_sel: std::collections::BTreeSet<std::path::PathBuf>,
    pub c_confirm: bool,
    pub gpus: Option<(Instant, Vec<neri_monitor_core::collect::gpu::Info>)>,
}

impl M {
    pub fn new(look: neri_px::look::Look, repaint: Option<Arc<dyn Fn() + Send + Sync>>) -> M {
        let shared: SharedRef = Arc::new(Mutex::new(data::Shared::default()));
        data::spawn(shared.clone(), repaint.clone());
        let prefs = neri_monitor_core::prefs::load();
        let flag = Arc::new(std::sync::atomic::AtomicBool::new(prefs.record));
        let hub: HubRef = Default::default();
        hub::spawn(hub.clone(), hub::Options { fs: neri_monitor_core::metric::Fs::real(), path: neri_monitor_core::store::default_path(), record: flag.clone(), every_ms: 5000, keep_days: prefs.keep_days }, repaint);
        M {
            look,
            w: 1100,
            h: 720,
            tab: 0,
            scroll: vec![0; TABS.len()],
            content_h: 0,
            ptr: None,
            shared,
            hub,
            snap: None,
            slow: Slow::default(),
            hist: History::default(),
            findings: vec![],
            health: None,
            health_rx: None,
            health_at: None,
            seen_seq: 0,
            prefs,
            record_flag: flag,
            sel: None,
            confirm: false,
            answer: None,
            boot_text: None,
            fx: vec![],
            toast: None,
            full: false,
            active_at: Instant::now(),
            p_group: true,
            p_kind: None,
            p_sort: neri_monitor_core::proclist::SortBy::Cpu,
            s_chip: None,
            s_confirm: false,
            perf_tab: 0,
            samples: neri_monitor_core::history::load_samples(14),
            usage: neri_monitor_core::history::UsageStore::load(),
            h_range: 1,
            h_filter: 0,
            clean: Default::default(),
            clean_cancel: Default::default(),
            clean_started: false,
            c_sel: Default::default(),
            c_confirm: false,
            gpus: None,
        }
    }

    /// a model for the offscreen pictures: no threads, a readings fixture is put in by the caller
    pub fn bare(look: neri_px::look::Look) -> M {
        let mut m = M::new(look, None);
        m.prefs.record = false;
        m
    }

    pub fn title(&self) -> String {
        format!("Neri Monitor · {}", TABS[self.tab].0)
    }

    pub fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }

    /// pull what the collector threads produced; true when something changed (a new frame is needed)
    pub fn tick(&mut self) -> bool {
        let mut changed = false;
        let (snap, slow) = {
            let g = self.shared.lock().unwrap();
            let snap = if g.seq != self.seen_seq { g.snap.clone().map(|s| (s, g.seq)) } else { None };
            (snap, g.slow.clone())
        };
        self.slow = slow;
        if let Some((s, sq)) = snap {
            self.hist.push(&s);
            self.seen_seq = sq;
            if sq % 5 == 0 {
                let mut cpu: std::collections::HashMap<&str, f32> = Default::default();
                let mut mem: std::collections::HashMap<&str, u64> = Default::default();
                for p in &s.procs {
                    *cpu.entry(p.name.as_str()).or_default() += p.cpu;
                    *mem.entry(p.name.as_str()).or_default() += p.mem;
                }
                let mut c: Vec<(String, f32)> = cpu.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
                c.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                c.truncate(10);
                let mut m: Vec<(String, u64)> = mem.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
                m.sort_by(|a, b| b.1.cmp(&a.1));
                m.truncate(10);
                if let Ok(mut h) = self.hub.lock() {
                    h.feed_procs(c, m);
                }
            }
            // one sample a minute is written down (when the person asked for a history), unless the background program already does it
            if sq % 60 == 0 && !neri_monitor_core::history::collector_running() && self.prefs.record {
                let smp = neri_monitor_core::history::Sample::from_now(&s, &self.slow);
                neri_monitor_core::history::append_sample(&smp);
                self.samples.push(smp);
            }
            if sq % 30 == 0 {
                if let Ok(g) = self.shared.lock() {
                    self.usage = g.usage.clone();
                }
                if neri_monitor_core::history::collector_running() {
                    self.samples = neri_monitor_core::history::load_samples(14);
                }
            }
            self.findings = diagnostics::run(&s, &self.slow, &self.hist, &Thresholds::default());
            self.snap = Some(s);
            changed = true;
        }
        // the desktop's own health: asked in a thread, once a minute, and once when the page opens
        if let Some(rx) = &self.health_rx {
            if let Ok(f) = rx.try_recv() {
                if let Ok(mut h) = self.hub.lock() {
                    h.feed_slow(Some(f.clone()), None);
                }
                self.health = Some(f);
                self.health_rx = None;
                changed = true;
            }
        }
        if self.health_rx.is_none() && self.health_at.map(|t| t.elapsed().as_secs() >= 60).unwrap_or(true) {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(neri_monitor_core::neri::fetch());
            });
            self.health_rx = Some(rx);
            self.health_at = Some(Instant::now());
        }
        if self.toast.as_ref().map(|t| t.1.elapsed().as_secs() >= 4).unwrap_or(false) {
            self.toast = None;
            changed = true;
        }
        // the scan fills its lists in a thread: keep drawing while it runs
        let scanning = self.tab == 11 && self.clean.lock().map(|s| s.running).unwrap_or(false);
        changed || scanning || self.tab == 0 || self.tab == 3 || self.tab == 4
    }

    pub fn goto(&mut self, tab: usize) {
        self.tab = tab.min(TABS.len() - 1);
        self.sel = None;
        self.s_confirm = false;
        self.c_confirm = false;
        self.answer = None;
    }

    pub fn wheel(&mut self, d: f32) {
        let max = (self.content_h - self.h + 24).max(0);
        let s = &mut self.scroll[self.tab];
        *s = (*s + (d * 56.0) as i32).clamp(0, max);
    }

    pub fn btn(&mut self, id: &'static str) {
        crate::pages::button(self, id);
    }

    pub fn click(&mut self, a: Act) {
        match a {
            Act::Tab(i) => self.goto(i),
            Act::Btn(b) => self.btn(b),
            Act::Pick(i) => self.sel = if self.sel == Some(i) { None } else { Some(i) },
            Act::Ask(i) => crate::pages::ask(self, i),
            Act::Sel(i) => crate::pages::clean_select(self, i),
            Act::Block | Act::Bg => {}
        }
    }
}

pub fn draw(ui: &mut Ui, m: &mut M) {
    let t = ui.t;
    let (w, h) = (m.w, m.h);
    ui.cv.clear(t.bg.alpha(t.glass.max(0.92)));
    ui.zone(R::new(0, 0, w, h), Act::Bg, Cur::Default);
    // the sidebar
    let side = R::new(0, 0, SIDEBAR, h);
    ui.cv.fill(side, t.panel.alpha(0.96));
    ui.cv.fill(R::new(SIDEBAR - 1, 0, 1, h), t.border);
    ui.text_in(neri_px::font::px(24), R::new(14, 10, SIDEBAR - 20, 30), neri_monitor_core::i18n::tr("Monitor"), t.text_hi);
    let row_h = ((h - 150) / TABS.len() as i32).clamp(22, 30);
    for (i, (name, icon)) in TABS.iter().enumerate() {
        let r = R::new(0, 48 + i as i32 * row_h, SIDEBAR - 1, row_h);
        let on = i == m.tab;
        let hov = ui.hover(r);
        if on {
            ui.cv.fill(r, t.selection);
            ui.cv.fill(R::new(0, r.y, 3, r.h), t.red);
        } else if hov {
            ui.cv.fill(r, t.surface_hi.alpha(0.5));
        }
        ui.cv.icon(icon, 14, r.y + (r.h - 14) / 2, 2, if on { t.red } else { t.text_dim });
        ui.text_in(crate::kit::BODY, R::new(40, r.y, SIDEBAR - 48, r.h), &neri_monitor_core::i18n::tr(name).to_lowercase(), if on { t.text_hi } else { t.text });
        ui.zone(r, Act::Tab(i), Cur::Pointer);
    }
    // live: the two numbers people look at most, always visible
    if let Some(s) = &m.snap {
        let by = h - 92;
        ui.cv.fill(R::new(10, by - 8, SIDEBAR - 21, 1), t.border);
        let mem = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
        for (k, (label, v)) in [("cpu", s.cpu_total / 100.0), ("memory", mem)].into_iter().enumerate() {
            let y0 = by + k as i32 * 40;
            ui.text_in(crate::kit::BODY, R::new(14, y0, 90, 18), label, t.text_dim);
            ui.text_right(crate::kit::BODY, R::new(SIDEBAR - 80, y0, 64, 18), &format!("{:.0} %", v * 100.0), t.text);
            let c = if v > 0.85 { t.err } else if v > 0.6 { t.warn } else { t.red };
            ui.cv.gauge(R::new(14, y0 + 20, SIDEBAR - 36, 8), 14, v, c, t.surface_hi, 2);
        }
    }
    // the page
    let area = R::new(SIDEBAR, 0, w - SIDEBAR, h);
    ui.cv.push_clip(area);
    let x = SIDEBAR + 16;
    let cw = (w - SIDEBAR - 32 - 6).max(200);
    let top = 14 - m.scroll[m.tab];
    let bottom = crate::pages::page(ui, m, x, top, cw);
    ui.cv.pop_clip();
    m.content_h = bottom - top + 14;
    // a thin scroll bar when the page is longer than the window
    if m.content_h > h {
        let frac = h as f32 / m.content_h as f32;
        let bh = ((h as f32) * frac).max(24.0) as i32;
        let by = ((m.scroll[m.tab] as f32 / (m.content_h - h).max(1) as f32) * (h - bh) as f32) as i32;
        ui.cv.fill(R::new(w - 5, by, 3, bh), t.border.lerp(t.red, 0.5));
    }
    if let Some((s, _)) = &m.toast {
        let tw = ui.w(crate::kit::BODY, s) + 28;
        let r = R::new(SIDEBAR + (w - SIDEBAR - tw) / 2, h - 48, tw, 30);
        ui.cv.pxbox(r, &neri_px::gfx::BoxStyle::new(t.surface_hi, t.red).shadow(3));
        ui.text_center(crate::kit::BODY, r, s, t.text_hi);
    }
}

/// how many tabs the Performance page has (the pictures draw each)
pub fn pages_perf_tabs() -> usize {
    crate::pages::PERF_TABS.len()
}

/// the language is one setting for the whole process: tests that change it take this lock first
#[cfg(test)]
pub static LANG_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
