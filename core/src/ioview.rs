//! The Storage and Network pages without a window: who is moving data right now, who wrote most since they started, which programs use the internet, and what
//! the open connections say. Both front-ends call this.

use crate::data::{Conn, NetApp, ProcInfo};

/// the programs reading or writing right now, busiest first
pub fn busiest_io(procs: &[ProcInfo], n: usize) -> Vec<&ProcInfo> {
    let mut v: Vec<&ProcInfo> = procs.iter().filter(|p| p.read_bps + p.write_bps > 0).collect();
    v.sort_by_key(|p| std::cmp::Reverse(p.read_bps + p.write_bps));
    v.truncate(n);
    v
}

/// who wrote most since it started (what matters for an SSD's wear); programs that wrote nothing are left out
pub fn lifetime_writers(procs: &[ProcInfo], n: usize) -> Vec<&ProcInfo> {
    let mut v: Vec<&ProcInfo> = procs.iter().filter(|p| p.total_written > 0).collect();
    v.sort_by_key(|p| std::cmp::Reverse(p.total_written));
    v.truncate(n);
    v
}

/// the programs using the internet now, busiest first
pub fn busiest_net(apps: &[NetApp], n: usize) -> Vec<&NetApp> {
    let mut v: Vec<&NetApp> = apps.iter().filter(|a| a.rx_bps + a.tx_bps > 0).collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.rx_bps + a.tx_bps));
    v.truncate(n);
    v
}

/// "host:port" into (host, port); an IPv6 address keeps its colons
pub fn endpoint(e: &str) -> (String, String) {
    match e.rsplit_once(':') {
        Some((h, p)) => (h.to_string(), p.to_string()),
        None => (e.to_string(), String::new()),
    }
}

/// one line per established connection that goes somewhere: (program, where, the kind of service by its port). Listeners and local links are left out.
pub fn outgoing(conns: &[Conn], n: usize) -> Vec<(String, String, String)> {
    let mut v = vec![];
    for c in conns {
        if c.state != "ESTAB" && c.state != "ESTABLISHED" {
            continue;
        }
        let (host, port) = endpoint(&c.remote);
        if host.is_empty() || host.starts_with("127.") || host == "[::1]" || host == "::1" {
            continue;
        }
        let service = crate::level::port_name(&port).map(|s| s.to_string()).unwrap_or_default();
        v.push((c.process.clone(), c.remote.clone(), service));
        if v.len() >= n {
            break;
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str, r: u64, w: u64, tw: u64) -> ProcInfo {
        ProcInfo { name: name.into(), read_bps: r, write_bps: w, total_written: tw, ..Default::default() }
    }

    #[test]
    fn busiest_and_lifetime_lists_leave_out_the_idle() {
        let ps = vec![p("a", 0, 0, 0), p("b", 10, 5, 100), p("c", 100, 0, 5)];
        assert_eq!(busiest_io(&ps, 5).iter().map(|x| x.name.as_str()).collect::<Vec<_>>(), ["c", "b"]);
        assert_eq!(lifetime_writers(&ps, 1)[0].name, "b");
        assert_eq!(lifetime_writers(&ps, 5).len(), 2);
        let apps = vec![NetApp { name: "x".into(), pid: 1, rx_bps: 0, tx_bps: 0 }, NetApp { name: "y".into(), pid: 2, rx_bps: 5, tx_bps: 5 }];
        assert_eq!(busiest_net(&apps, 3).len(), 1);
    }

    #[test]
    fn endpoints_split_at_the_last_colon_and_local_links_are_left_out() {
        assert_eq!(endpoint("1.2.3.4:443"), ("1.2.3.4".into(), "443".into()));
        assert_eq!(endpoint("[::1]:80"), ("[::1]".into(), "80".into()));
        assert_eq!(endpoint("nohost"), ("nohost".into(), String::new()));
        let c = |remote: &str, state: &str| Conn { pid: 1, process: "firefox".into(), proto: "tcp".into(), local: "x".into(), remote: remote.into(), state: state.into() };
        let v = outgoing(&[c("93.184.216.34:443", "ESTAB"), c("127.0.0.1:631", "ESTAB"), c("0.0.0.0:22", "LISTEN")], 10);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].0, "firefox");
    }
}
