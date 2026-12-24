//! macOS half of the DNS check: `networksetup`, `route`, `scutil` and `ping`.

use std::process::Command;

use super::{parse_ip, round1, Adapter, PROBES};
use serde_json::json;

fn output(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default()
}

/// The value after `key:` on the first line that has it.
fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    text.lines().find_map(|line| line.trim().strip_prefix(key)?.strip_prefix(':')).map(str::trim)
}

/// Network service name (such as "Wi-Fi") for a device (such as "en0").
fn service_for(order: &str, device: &str) -> Option<String> {
    let mut name = None;
    for line in order.lines() {
        if line.contains(&format!("Device: {device})")) {
            return name;
        }
        // "(1) Wi-Fi", or "(*) Wi-Fi" when the service is off.
        if let Some((_, rest)) = line.strip_prefix('(').and_then(|l| l.split_once(") ")) {
            name = Some(rest.to_string());
        }
    }
    None
}

fn addresses(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for token in text.split_whitespace() {
        if let Some(ip) = parse_ip(&json!(token)) {
            if !found.contains(&ip) {
                found.push(ip);
            }
        }
    }
    found
}

pub fn read_adapter() -> Adapter {
    let route = output("/sbin/route", &["-n", "get", "default"]);
    let Some(device) = field(&route, "interface") else { return Adapter::default() };
    let order = output("/usr/sbin/networksetup", &["-listnetworkserviceorder"]);
    // A VPN's device has no service, and its DNS is not ours to change.
    let Some(name) = service_for(&order, device) else { return Adapter::default() };

    let index = std::ffi::CString::new(device)
        .map(|device| unsafe { libc::if_nametoindex(device.as_ptr()) })
        .ok()
        .filter(|index| *index != 0);

    let configured = addresses(&output("/usr/sbin/networksetup", &["-getdnsservers", &name]));
    let dhcp = configured.is_empty();
    Adapter {
        name,
        index,
        dhcp,
        addresses: if dhcp {
            let resolvers: String = output("/usr/sbin/scutil", &["--dns"])
                .lines()
                .take_while(|line| !line.starts_with("resolver #2"))
                .filter(|line| line.contains("nameserver["))
                .collect::<Vec<_>>()
                .join("\n");
            addresses(&resolvers)
        } else {
            configured
        },
    }
}

/// Runs `networksetup` behind the standard administrator password prompt. The
/// values travel as arguments, never as part of the script text.
pub fn set_servers(_index: u32, adapter: &str, servers: Option<&[String]>) -> (bool, String) {
    const SCRIPT: &str = "on run argv
set cmd to \"/usr/sbin/networksetup -setdnsservers\"
repeat with a in argv
set cmd to cmd & \" \" & quoted form of a
end repeat
do shell script cmd with administrator privileges
end run";
    if adapter.is_empty() {
        return (false, "Could not identify an active network adapter.".into());
    }
    let mut command = Command::new("/usr/bin/osascript");
    command.args(["-e", SCRIPT, adapter]);
    match servers {
        Some(ips) => command.args(ips),
        None => command.arg("empty"),
    };
    match command.output() {
        Ok(out) if out.status.success() => (true, String::new()),
        Ok(out) => (false, String::from_utf8_lossy(&out.stderr).trim().to_string()),
        Err(e) => (false, e.to_string()),
    }
}

/// `(avg_ms, best_ms, sent, received)` from the summary `ping -q` prints.
fn parse_ping(text: &str) -> Option<(Option<f64>, Option<f64>, u32, u32)> {
    let counts = text.lines().find(|line| line.contains("packets transmitted"))?;
    let mut numbers = counts.split(',').filter_map(|part| part.split_whitespace().next()?.parse().ok());
    let (sent, received) = (numbers.next()?, numbers.next()?);
    // round-trip min/avg/max/stddev = 9.1/12.3/20.0/1.2 ms
    let times: Vec<f64> = text
        .lines()
        .find(|line| line.starts_with("round-trip"))
        .and_then(|line| line.split(" = ").nth(1))
        .map(|values| values.split(['/', ' ']).filter_map(|v| v.parse().ok()).collect())
        .unwrap_or_default();
    Some((times.get(1).copied(), times.first().copied(), sent, received))
}

/// ICMP echoes: `(avg_ms, best_ms, loss_pct, sent, received)`.
pub fn ping(ip: &str) -> (Option<f64>, Option<f64>, f64, u32, u32) {
    // 0.1 s is the shortest interval macOS allows without root.
    let text = output("/sbin/ping", &["-q", "-c", &PROBES.to_string(), "-i", "0.1", "-W", "400", ip]);
    match parse_ping(&text) {
        Some((avg, best, sent, received)) if sent > 0 => {
            let loss = sent.saturating_sub(received) as f64 / sent as f64 * 100.0;
            (avg.map(round1), best.map(round1), round1(loss), sent, received)
        }
        _ => (None, None, 100.0, 0, 0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_service_that_owns_a_device() {
        let order = "An asterisk (*) denotes that a network service is disabled.\n\
            (1) USB 10/100 LAN\n(Hardware Port: USB 10/100 LAN, Device: en7)\n\n\
            (2) Wi-Fi\n(Hardware Port: Wi-Fi, Device: en0)\n";
        assert_eq!(service_for(order, "en0").as_deref(), Some("Wi-Fi"));
        assert_eq!(service_for(order, "en7").as_deref(), Some("USB 10/100 LAN"));
        assert_eq!(service_for(order, "utun3"), None);
    }

    #[test]
    fn reads_the_ping_summary() {
        let ok = "--- 1.1.1.1 ping statistics ---\n\
            30 packets transmitted, 29 packets received, 3.3% packet loss\n\
            round-trip min/avg/max/stddev = 9.123/12.345/20.000/1.200 ms\n";
        assert_eq!(parse_ping(ok), Some((Some(12.345), Some(9.123), 30, 29)));
        let lost = "30 packets transmitted, 0 packets received, 100.0% packet loss\n";
        assert_eq!(parse_ping(lost), Some((None, None, 30, 0)));
        assert_eq!(parse_ping("ping: cannot resolve"), None);
    }

    #[test]
    fn keeps_only_ipv4_servers() {
        let text = "  nameserver[0] : 192.168.1.1\n  nameserver[1] : fe80::1\n  nameserver[2] : 192.168.1.1";
        assert_eq!(addresses(text), vec!["192.168.1.1".to_string()]);
        assert!(addresses("There aren't any DNS Servers set on Wi-Fi.").is_empty());
    }
}
