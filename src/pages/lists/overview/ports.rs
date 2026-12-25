//! What listens for others.

use std::net::IpAddr;

use super::programs::known_as;
use crate::metrics::{Metric, NetworkListeningRow};
use crate::pages::lists::joined;
use crate::pages::{Entry, Mark};
use crate::state::AppState;
use crate::ui::kit::capital;

/// What a port is for, where it isn't one of the user's own programs that has it.
fn usual(port: f64) -> Option<&'static str> {
    Some(match port as u32 {
        22 => "SSH",
        53 => "DNS",
        67 | 68 | 546 | 547 => "DHCP",
        80 | 443 => "a web server",
        123 => "time",
        631 => "printing",
        5353 | 5355 => "device discovery",
        41641 => "Tailscale",
        51820 => "WireGuard",
        _ => return None,
    })
}

/// A program that waits for others is no trouble in itself. It is one where nothing keeps them off.
/// What is open comes first. A program is there once for each reach, as a game has dozens of ports, and they
/// come and go. It is in the order of its name then, so that no rows change places. Of others' programs only the
/// service is known. The ports that nobody is known to have may be of different programs, and stay apart.
pub fn ports(s: &AppState) -> Vec<Entry> {
    let unguarded = s.metrics.flag(Metric::SecurityFirewall) == Some(false);
    let owner = |r: &NetworkListeningRow| if r.program.is_empty() { r.service.clone() } else { r.program.clone() };
    let mut all = s.metrics.table::<NetworkListeningRow>();
    all.sort_by_cached_key(|r| (!r.open, r.address != "Everywhere", owner(r).to_lowercase()));
    let mut groups: Vec<(NetworkListeningRow, Vec<u32>, Vec<String>)> = Vec::new();
    for r in all {
        let (port, protocol) = (r.port as u32, r.protocol.clone());
        let same = |had: &NetworkListeningRow| {
            (&had.program, &had.service, had.open, &had.address) == (&r.program, &r.service, r.open, &r.address)
                && (!owner(&r).is_empty() || had.port == r.port)
        };
        let Some((_, ports, protocols)) = groups.iter_mut().find(|(had, ..)| same(had)) else {
            groups.push((r, vec![port], vec![protocol]));
            continue;
        };
        if !ports.contains(&port) {
            ports.push(port);
        }
        if !protocols.contains(&protocol) {
            protocols.push(protocol);
        }
    }
    let entry = |(r, mut ports, mut protocols): (NetworkListeningRow, Vec<u32>, Vec<String>)| {
        ports.sort();
        protocols.sort();
        let usual = usual(r.port).filter(|_| ports.len() == 1);
        // One for all that listen, not one of this machine. No program has that by chance.
        let shared = r.address.parse::<IpAddr>().is_ok_and(|address| address.is_multicast());
        let (program, what_for) = match usual {
            what if !r.program.is_empty() => {
                let what = what.filter(|_| shared).map_or(String::new(), capital);
                (known_as(&r.app, &r.program).0.to_string(), what)
            }
            // Few know what is behind a name such as "avahi-daemon". That of "sshd" says it.
            what if !r.service.is_empty() => {
                let what = what.filter(|what| !r.service.to_lowercase().contains(&what.to_lowercase()));
                (r.service.clone(), what.map_or(String::new(), capital))
            }
            Some(what) => (format!("A system program, usually {what}"), String::new()),
            None => ("A system program".into(), String::new()),
        };
        let everywhere = r.open && r.address == "Everywhere";
        let at = format!("Open at {}", r.address);
        let from = match everywhere {
            true if unguarded => "Open to the network, and the firewall is off",
            true => "Open to the network",
            false if !r.open => "This machine only",
            false if shared => "Open to the network",
            false => &at,
        };
        let (value, range) = match ports[..] {
            [one] => (format!("Port {one}"), String::new()),
            [one, other] => (format!("Ports {one} and {other}"), String::new()),
            // More of them would be in the way, and say little.
            _ => (format!("{} ports", ports.len()), format!("{} to {}", ports[0], ports[ports.len() - 1])),
        };
        // It is still the same row with another port.
        let key = if owner(&r).is_empty() { r.id } else { format!("{} {}", owner(&r), r.address) };
        let entry = Entry::new(key, program).detail(joined(&[&what_for, from, &protocols.join(" and "), &range]));
        entry.mark(Mark::Reach { open: r.open }).value(value).alert(everywhere && unguarded)
    };
    groups.into_iter().map(entry).collect()
}
