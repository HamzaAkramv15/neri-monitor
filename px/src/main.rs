// neri-monitor-px — the monitor in the pixel look of the Neri desktop.
//
//   neri-monitor-px                      the window
//   neri-monitor-px shot [-o DIR]        pictures of every page without Wayland (a fixed set of readings)

mod app;
mod kit;
mod model;
mod pages;

pub use neri_px::{font, gfx, icons};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--collect") {
        collect_forever();
    }
    if args.first().map(|s| s.as_str()) == Some("shot") {
        std::process::exit(shot(&args[1..]));
    }
    let look = neri_px::look::Look::load("view");
    neri_monitor_core::i18n::set(&std::env::var("NERI_MONITOR_LANG").unwrap_or_else(|_| look.lang.clone()));
    app::run(look);
}

/// every page into a PNG: real collectors for a second, then drawn once each, offscreen
fn shot(args: &[String]) -> i32 {
    let mut out = std::path::PathBuf::from("shots");
    let mut only: Vec<String> = vec![];
    let mut light: Option<bool> = None;
    let mut lang: Option<String> = None;
    let mut audit = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" => out = it.next().map(std::path::PathBuf::from).unwrap_or(out),
            "--theme" => light = it.next().map(|m| m == "light"),
            "--lang" => lang = it.next().cloned(),
            "--audit" => audit = true,
            other => only.push(other.to_lowercase()),
        }
    }
    let mut look = neri_px::look::Look::load_mode("view", light);
    neri_monitor_core::i18n::set(lang.as_deref().unwrap_or(&look.lang));
    neri_monitor_core::i18n::audit(audit);
    look.animations = false;
    let _ = std::fs::create_dir_all(&out);
    let mut m = model::M::bare(look.clone());
    // let the collectors take a few readings
    for _ in 0..40 {
        std::thread::sleep(std::time::Duration::from_millis(250));
        m.tick();
        if m.snap.is_some() && m.health.is_some() && m.hub.lock().map(|h| h.ticks >= 2).unwrap_or(false) {
            break;
        }
    }
    std::thread::sleep(std::time::Duration::from_millis(600));
    m.tick();
    let mut fonts = font::Fonts::with(look.font("view"));
    let mut ic = icons::Icons::new("");
    m.w = 1100;
    m.h = 760;
    for (i, (name, _)) in model::TABS.iter().enumerate() {
        let slug = name.to_lowercase();
        if !only.is_empty() && !only.contains(&slug) {
            continue;
        }
        m.goto(i);
        for variant in 0..(if slug == "performance" { model::pages_perf_tabs() } else { 1 }) {
        m.perf_tab = variant;
        if slug == "investigate" {
            pages::ask(&mut m, 0);
        }
        if slug == "history" {
            // made-up samples: a picture should not show what ran on this machine
            let now = neri_monitor_core::history::epoch_now();
            m.samples = (0..300u64).map(|i| {
                let busy = (120..140).contains(&i);
                neri_monitor_core::history::Sample { ts: now - (300 - i) * 60, cpu: if busy { 93.0 } else { 12.0 + (i % 17) as f32 }, mem: 40.0 + (i / 10) as f32 * 0.3, swap_mb: 0.0, disk_w: 0.0, disk_r: 0.0, net_rx: 0.0, net_tx: 0.0, load1: 1.0, battery: -1, limit: 100, top_cpu: if busy { "video-encoder".into() } else { "browser".into() }, top_cpu_pct: 30.0, top_mem: "browser".into(), top_mem_mb: 900.0, psi: -1.0, swap_out: -1.0 }
            }).collect();
        }
        if slug == "cleanup" {
            m.clean = std::sync::Arc::new(std::sync::Mutex::new(demo_scan()));
            m.c_sel.insert(std::path::PathBuf::from("/home/demo/Videos/holiday.mkv"));
            m.c_confirm = std::env::var("NERI_SHOT_CONFIRM").is_ok();
        }
        if slug == "processes" {
            m.sel = m.snap.as_ref().and_then(|s| s.procs.iter().find(|p| p.pid as u32 == std::process::id()).map(|p| p.pid as usize));
        }
        let (w, h) = (m.w, m.h);
        // a page taller than the window is drawn on a tall canvas, so the whole page can be looked at
        let mut buf = vec![0u32; (w * h) as usize];
        let mut tall = h;
        for pass in 0..2 {
            if pass == 1 {
                tall = (m.content_h + 8).max(h);
                buf = vec![0u32; (w * tall) as usize];
                m.h = tall;
            }
            let mut ui = model::Ui { cv: gfx::Canvas::new(&mut buf, w, if pass == 0 { h } else { tall }), f: &mut fonts, ic: &mut ic, t: look.theme, zones: vec![], ptr: None, down: false, anim: false, blink: true, tr: neri_monitor_core::i18n::tr };
            model::draw(&mut ui, &mut m);
        }
        m.h = h;
        let mut rgba = Vec::with_capacity(buf.len() * 4);
        for p in &buf {
            rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]);
        }
        let path = out.join(if slug == "performance" { format!("{slug}-{variant}.png") } else { format!("{slug}.png") });
        let _ = image::save_buffer(&path, &rgba, w as u32, tall as u32, image::ColorType::Rgba8);
        println!("{}", path.display());
        }
    }
    for k in neri_monitor_core::i18n::take_missed() {
        println!("no translation: {k:?}");
    }
    0
}

/// a made-up scan result for the Cleanup picture: the real scan reads the person's home folder, and a picture should not show its file names
fn demo_scan() -> neri_monitor_core::cleanup::ScanState {
    use neri_monitor_core::cleanup::*;
    let fe = |p: &str, size: u64, k: FileKind| FileEntry { path: std::path::PathBuf::from(p), size, modified: 1_700_000_000, kind: k, inode: 0 };
    ScanState {
        done: true,
        files_seen: 183_204,
        bytes_seen: 96 << 30,
        files: vec![fe("/home/demo/Videos/holiday.mkv", 4 << 30, FileKind::Video), fe("/home/demo/Downloads/installer.iso", 2 << 30, FileKind::Other), fe("/home/demo/Pictures/raw-1.cr2", 80 << 20, FileKind::Other)],
        dups: vec![DupGroup { size: 300 << 20, files: vec![fe("/home/demo/a/clip.mp4", 300 << 20, FileKind::Video), fe("/home/demo/b/clip copy.mp4", 300 << 20, FileKind::Video)], fingerprint: "x".into() }],
        caches: vec![CacheItem { label: "Browser cache".into(), path: std::path::PathBuf::from("/home/demo/.cache/browser"), size: 1 << 30, note: String::new(), safe: true, action: CacheAction::ContentsToTrash }],
        ..Default::default()
    }
}

/// The background recorder (`neri-monitor --collect`, run by the systemd user service when the person asked for recording while the window is closed): one tick a minute
/// through the same recorder the window uses. While a window is open (its heartbeat is fresh) it stays quiet, so the same minute is never written twice.
fn collect_forever() -> ! {
    use neri_monitor_core::{data, history, metric::{now_ms, Fs}, recorder::Recorder, store::Store};
    use std::sync::{Arc, Mutex};
    let shared: data::SharedRef = Arc::new(Mutex::new(data::Shared::default()));
    data::spawn(shared.clone(), None);
    let (store, _aside) = Store::open(&neri_monitor_core::store::default_path(), now_ms() as i64);
    let mut rec = Recorder::new(store, Fs::real());
    rec.keep_days = neri_monitor_core::prefs::load().keep_days;
    let mut tick = 0u64;
    loop {
        std::thread::sleep(std::time::Duration::from_secs(60));
        tick += 1;
        if let Ok(mut g) = shared.lock() {
            if let Some(s) = g.snap.clone() {
                history::append_sample(&history::Sample::from_now(&s, &g.slow));
            }
            if g.usage.dirty {
                g.usage.save();
            }
        }
        if !history::window_open() {
            rec.tick(now_ms());
            if tick % 5 == 0 {
                rec.slow(now_ms(), Some(&neri_monitor_core::neri::fetch()), &[]);
            }
        }
        history::touch_collector_lock();
    }
}
