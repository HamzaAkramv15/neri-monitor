//! The Performance page without a window: the graphics words and readings, and the small figures the other tabs show. Both front-ends use it.

use crate::collect::gpu::{Info, Kind};
use crate::data::{DiskInfo, Snapshot};
use crate::metric::{Kind as MKind, Metric};

/// the sentence about the device's state, in words a person uses (English; translated when shown). The flag says it is a normal state, not a problem.
pub fn gpu_state_words(i: &Info, firmware_off: bool) -> (&'static str, bool) {
    match (i.kind, i.awake, i.driver.is_some()) {
        (_, _, false) => ("No driver is using this graphics chip, so the system cannot read or use it.", false),
        (Kind::Dedicated, Some(false), _) => ("Asleep to save the battery. It wakes by itself when a program needs it. This is normal, and it is not woken just to read it.", true),
        (Kind::Dedicated, _, _) if firmware_off => ("Switched off by the laptop's firmware.", true),
        (Kind::Dedicated, _, _) => ("Awake and available.", true),
        (Kind::Integrated, _, _) => ("The graphics built into the processor. It is always on.", true),
    }
}

/// the one neutral sentence when a device gives no readings, with the reason that applies
pub fn gpu_no_readings(awake: Option<bool>, vendor: &str) -> &'static str {
    match (awake, vendor) {
        (Some(false), _) => "No readings while it sleeps: reading it would wake it and cost battery.",
        (_, "intel") => "The Intel driver gives the clock but no load figure that can be read without extra permission.",
        (_, "nvidia") => "Readings come from nvidia-smi, which is not installed or did not answer.",
        _ => "The driver does not give readings this monitor can use.",
    }
}

/// what the driver gave for one device; a reading that is not there is None, never zero
#[derive(Debug, Default, PartialEq)]
pub struct GpuReadings {
    pub busy_pct: Option<f32>,
    /// the load is an estimate (Intel), say so
    pub busy_estimated: bool,
    pub vram_used: Option<f64>,
    pub vram_total: Option<f64>,
    pub temp: Option<String>,
    pub clock: Option<String>,
    pub power: Option<String>,
}

impl GpuReadings {
    pub fn any(&self) -> bool {
        self.busy_pct.is_some() || self.vram_used.is_some() || self.temp.is_some() || self.clock.is_some() || self.power.is_some()
    }
}

pub fn gpu_readings(all: &[Metric], id: &str) -> GpuReadings {
    let m = |w: &str| {
        let want = format!("{id}.{w}");
        all.iter().find(|m| m.id == want).filter(|m| m.is_ok())
    };
    let busy = m("busy_pct");
    GpuReadings {
        busy_pct: busy.and_then(|b| b.value).map(|v| v as f32),
        busy_estimated: busy.is_some_and(|b| b.kind == MKind::Estimated),
        vram_used: m("vram_used").and_then(|x| x.value),
        vram_total: m("vram_total").and_then(|x| x.value),
        temp: m("temp").map(|x| x.shown()),
        clock: m("freq_act_mhz").or(m("freq_mhz")).map(|x| x.shown()),
        power: m("power_w").map(|x| x.shown()),
    }
}

/// is the dedicated card switched off by the laptop's firmware (a normal state on a hybrid laptop)
pub fn firmware_off(all: &[Metric]) -> bool {
    all.iter().any(|m| m.id == "gpu.dedicated" && m.text.as_deref().is_some_and(|t| t.contains("switched off by the laptop's firmware")))
}

/// percent of a drive in use
pub fn disk_used_pct(d: &DiskInfo) -> f32 {
    if d.total == 0 {
        0.0
    } else {
        100.0 - d.avail as f32 * 100.0 / d.total as f32
    }
}

/// the drives worth listing: real ones, without pseudo file systems and without duplicates of the same device
pub fn real_disks(s: &Snapshot) -> Vec<&DiskInfo> {
    let mut seen = std::collections::HashSet::new();
    s.disks.iter().filter(|d| d.total > 0 && !matches!(d.fs.as_str(), "tmpfs" | "devtmpfs" | "squashfs" | "overlay") && seen.insert((d.name.clone(), d.mount.clone()))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metric::{Metric, Unit};

    fn info(kind: Kind, awake: Option<bool>, driver: bool) -> Info {
        Info { id: "gpu.card1".into(), name: "G".into(), vendor: "nvidia", kind, awake, driver: driver.then(|| "x".to_string()) }
    }

    #[test]
    fn a_sleeping_card_is_normal_and_a_missing_driver_is_not() {
        assert!(gpu_state_words(&info(Kind::Dedicated, Some(false), true), false).1);
        assert!(!gpu_state_words(&info(Kind::Integrated, None, false), false).1);
        assert_eq!(gpu_state_words(&info(Kind::Dedicated, None, true), true).0, "Switched off by the laptop's firmware.");
        assert_eq!(gpu_state_words(&info(Kind::Integrated, None, true), false).0, "The graphics built into the processor. It is always on.");
    }

    #[test]
    fn readings_that_are_not_there_stay_none() {
        let all = vec![Metric::ok("gpu.card1.busy_pct", "Load", 40.0, Unit::Percent, "x", 1), Metric::ok("gpu.card1.temp", "Temperature", 55.0, Unit::Celsius, "x", 1)];
        let r = gpu_readings(&all, "gpu.card1");
        assert_eq!(r.busy_pct, Some(40.0));
        assert!(r.temp.is_some() && r.vram_used.is_none() && r.power.is_none());
        assert!(r.any());
        assert!(!gpu_readings(&all, "gpu.other").any());
        assert!(gpu_no_readings(Some(false), "nvidia").contains("sleeps"));
        assert!(gpu_no_readings(None, "intel").contains("Intel"));
        assert!(!firmware_off(&all));
    }

    #[test]
    fn drives_are_counted_once_and_percentages_are_sane() {
        let d = |n: &str, fs: &str, t: u64, a: u64| DiskInfo { name: n.into(), mount: "/".into(), fs: fs.into(), total: t, avail: a, ..Default::default() };
        assert_eq!(disk_used_pct(&d("a", "ext4", 100, 25)), 75.0);
        assert_eq!(disk_used_pct(&d("a", "ext4", 0, 0)), 0.0);
        let s = Snapshot { disks: vec![d("a", "ext4", 100, 25), d("a", "ext4", 100, 25), d("t", "tmpfs", 100, 100)], ..Default::default() };
        assert_eq!(real_disks(&s).len(), 1);
    }
}
