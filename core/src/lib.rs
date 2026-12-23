//! Neri Monitor's core: everything that is not a window. The collectors read the machine, the history keeps what they read, the diagnostics and the
//! explanations say what it means, `neri` asks the desktop about its own health. The app (a separate crate) only draws this.
//! Nothing in here may depend on a UI crate: `cargo tree -p neri-monitor-core` shows no egui, and a test checks it.

pub mod anomaly;
pub mod changes;
pub mod checkup;
pub mod classify;
pub mod cleanup;
pub mod cleanview;
pub mod collect;
pub mod crashes;
pub mod data;
pub mod diagnostics;
pub mod events;
pub mod histview;
pub mod history;
pub mod hub;
pub mod i18n;
pub mod i18n_pt_br;
pub mod i18n_ru;
pub mod identity;
pub mod icon;
pub mod investigate;
pub mod ioview;
pub mod knowledge;
pub mod level;
pub mod memstate;
pub mod metric;
pub mod linux;
pub mod neri;
pub mod peak;
pub mod perfview;
pub mod prefs;
pub mod proclist;
pub mod procact;
pub mod recorder;
pub mod report;
pub mod state;
pub mod startctl;
pub mod startview;
pub mod store;
pub mod volumes;
pub mod why;
pub mod words;

#[cfg(test)]
mod tests {
    /// the promise in the header: no UI crate among the core's dependencies
    #[test]
    fn the_core_has_no_ui_dependency() {
        let manifest = include_str!("../Cargo.toml");
        for ui in ["egui", "eframe", "winit", "wgpu", "glow", "image"] {
            assert!(!manifest.contains(ui), "{ui} must not be a dependency of the core");
        }
    }
}
