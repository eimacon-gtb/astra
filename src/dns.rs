//! Best DNS Check — port of the Python DNS methods.
//!
//! Two deliberate divergences:
//!   * latency is measured with `IcmpSendEcho` instead of parsing `ping.exe`
//!     output. The Python version spawned a console process per address and
//!     matched English text like `time=23ms`, which reports "Not tested" on a
//!     localised Windows;
//!   * every measurement runs concurrently, because 22 sequential ICMP runs of
//!     up to three seconds each makes the button feel broken.
//!
//! The functions take the config `Mutex` (not a `&mut Value`) so a PowerShell
//! call can never hold the lock while the user is dragging a slider.

use std::net::Ipv4Addr;
use std::sync::Mutex;

use serde_json::{json, Value};

#[cfg(windows)]
use crate::powershell;

#[cfg(target_os = "macos")]
#[path = "macos/dns.rs"]
mod platform;
#[cfg(target_os = "macos")]
use platform::{ping, read_adapter, set_servers};

const PROVIDERS: [(&str, [&str; 2]); 11] = [
    ("Cloudflare", ["1.1.1.1", "1.0.0.1"]),
    ("Google Public DNS", ["8.8.8.8", "8.8.4.4"]),
    ("Quad9", ["9.9.9.9", "149.112.112.112"]),
    ("OpenDNS", ["208.67.222.222", "208.67.220.220"]),
    ("AdGuard DNS", ["94.140.14.14", "94.140.15.15"]),
    ("Control D", ["76.76.2.0", "76.76.10.0"]),
    ("CleanBrowsing", ["185.228.168.9", "185.228.169.9"]),
    ("Alternate DNS", ["76.76.19.19", "76.223.122.150"]),
    ("Mullvad DNS", ["194.242.2.2", "194.242.2.3"]),
    ("Level3 DNS", ["4.2.2.1", "4.2.2.2"]),
    ("Verisign DNS", ["64.6.64.6", "64.6.65.6"]),
];

fn parse_ip(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    text.parse::<Ipv4Addr>().ok().map(|ip| ip.to_string())
}

/// The `tweaks.dns` object, created if a hand-edited config dropped it.
fn ensure_dns_node(config: &mut Value) -> &mut Value {
    if !config["tweaks"].is_object() {
        config["tweaks"] = json!({});
    }
    if !config["tweaks"]["dns"].is_object() {
        config["tweaks"]["dns"] = json!({
            "custom": [], "last_results": [], "previous": null,
            "original_dns": null, "last_applied": null
        });
    }
    &mut config["tweaks"]["dns"]
}

#[derive(Default)]
struct Adapter {
    name: String,
    index: Option<u32>,
    addresses: Vec<String>,
    dhcp: bool,
}

#[cfg(windows)]
fn read_adapter() -> Adapter {
    // The default route decides which adapter actually carries traffic; the
    // fallbacks keep this working on unusual network setups.
    let script = "$route=Get-NetRoute -DestinationPrefix '0.0.0.0/0' -ErrorAction SilentlyContinue | Where-Object {$_.State -ne 'Invalid'} | Sort-Object -Property RouteMetric,InterfaceMetric | Select-Object -First 1; $a=$null; if($route){$a=Get-NetAdapter -InterfaceIndex $route.InterfaceIndex -ErrorAction SilentlyContinue}; if(-not $a){$a=Get-NetAdapter | Where-Object {$_.Status -eq 'Up' -and $_.HardwareInterface} | Sort-Object -Property ifIndex | Select-Object -First 1}; if(-not $a){$a=Get-NetAdapter | Where-Object {$_.Status -eq 'Up'} | Sort-Object -Property ifIndex | Select-Object -First 1}; if($a){$d=Get-DnsClientServerAddress -InterfaceIndex $a.ifIndex -AddressFamily IPv4; $ip=Get-NetIPInterface -InterfaceIndex $a.ifIndex -AddressFamily IPv4; [pscustomobject]@{name=$a.Name;idx=$a.ifIndex;dns=@($d.ServerAddresses);dhcp=($ip.Dhcp -eq 'Enabled')} | ConvertTo-Json -Compress}";

    let (ok, out) = powershell::run_quick(script, 12);
    if !ok || out.is_empty() {
        return Adapter::default();
    }
    let Ok(value) = serde_json::from_str::<Value>(&out) else {
        return Adapter::default();
    };

    let mut adapter = Adapter {
        name: value["name"].as_str().unwrap_or_default().to_string(),
        index: value["idx"].as_u64().map(|v| v as u32),
        dhcp: value["dhcp"].as_bool().unwrap_or(false),
        addresses: Vec::new(),
    };

    match &value["dns"] {
        Value::Array(items) => {
            for item in items {
                if let Some(ip) = parse_ip(item) {
                    if !adapter.addresses.contains(&ip) {
                        adapter.addresses.push(ip);
                    }
                }
            }
        }
        single => {
            if let Some(ip) = parse_ip(single) {
                adapter.addresses.push(ip);
            }
        }
    }

    adapter
}

fn timestamp() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format!("unix {secs}")
}

/// Archive the machine's first-seen DNS setup, like the Python `original_dns`.
fn capture_original(config: &Mutex<Value>, adapter: &Adapter) {
    if adapter.index.is_none() || adapter.addresses.is_empty() {
        return;
    }
    let Ok(mut guard) = config.lock() else { return };
    if !guard["tweaks"]["dns"]["original_dns"].is_null() {
        return;
    }
    let snapshot = json!({
        "interface_index": adapter.index,
        "dhcp": adapter.dhcp,
        "addresses": adapter.addresses,
        "adapter": adapter.name,
        "captured_at": timestamp(),
    });
    ensure_dns_node(&mut guard)["original_dns"] = snapshot;
    let _ = crate::config::save(&guard);
}

fn custom_servers(config: &Mutex<Value>) -> Vec<String> {
    config
        .lock()
        .map(|guard| {
            guard["tweaks"]["dns"]["custom"]
                .as_array()
                .map(|a| a.iter().filter_map(parse_ip).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default()
}

fn cached_results(config: &Mutex<Value>) -> Value {
    config
        .lock()
        .map(|guard| guard["tweaks"]["dns"]["last_results"].clone())
        .unwrap_or(Value::Null)
}

fn can_restore(config: &Mutex<Value>) -> bool {
    config
        .lock()
        .map(|guard| !guard["tweaks"]["dns"]["previous"].is_null())
        .unwrap_or(false)
}

/// Provider rows: built-ins, saved custom servers, and what the machine uses.
fn provider_rows(custom: Vec<String>, adapter: &Adapter) -> Vec<Value> {
    let mut rows: Vec<Value> = PROVIDERS
        .iter()
        .map(|(name, ips)| {
            json!({
                "name": name,
                "ips": ips,
                "custom": false,
                "is_current": false,
            })
        })
        .collect();

    for ip in custom {
        let known = rows.iter().any(|row| {
            row["ips"]
                .as_array()
                .map(|ips| ips.iter().any(|v| v.as_str() == Some(ip.as_str())))
                .unwrap_or(false)
        });
        if !known {
            rows.push(json!({
                "name": "Custom DNS",
                "ips": [ip],
                "custom": true,
                "is_current": false,
            }));
        }
    }

    if !adapter.addresses.is_empty() {
        rows.push(json!({
            "name": "Current DNS (in use)",
            "ips": adapter.addresses,
            "custom": false,
            "is_current": true,
        }));
    }
    rows
}

/// Attach cached measurements. Untested providers keep `null` metrics rather
/// than pretending to have been measured.
fn with_measurements(rows: Vec<Value>, cached: &Value) -> Vec<Value> {
    let cached = cached.as_array().cloned().unwrap_or_default();

    rows.into_iter()
        .map(|mut row| {
            let ips: Vec<String> = row["ips"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                .unwrap_or_default();

            let mut measured: Vec<&Value> = Vec::new();
            for entry in &cached {
                let entry_ips: Vec<&str> = entry["ips"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_str()).collect())
                    .unwrap_or_default();
                if entry_ips.iter().any(|ip| ips.iter().any(|mine| mine == ip)) {
                    measured.push(entry);
                }
            }

            if measured.is_empty() {
                row["avg_ms"] = Value::Null;
                row["best_ms"] = Value::Null;
                row["loss_pct"] = Value::Null;
                return row;
            }

            let averages: Vec<f64> = measured.iter().filter_map(|m| m["avg_ms"].as_f64()).collect();
            let bests: Vec<f64> = measured.iter().filter_map(|m| m["best_ms"].as_f64()).collect();
            let losses: Vec<f64> = measured.iter().filter_map(|m| m["loss_pct"].as_f64()).collect();

            row["avg_ms"] = if averages.is_empty() {
                Value::Null
            } else {
                json!(round1(averages.iter().sum::<f64>() / averages.len() as f64))
            };
            row["best_ms"] = bests
                .iter()
                .cloned()
                .fold(None, |acc: Option<f64>, v| Some(acc.map_or(v, |a| a.min(v))))
                .map(|v| json!(v))
                .unwrap_or(Value::Null);
            row["loss_pct"] = if losses.is_empty() {
                Value::Null
            } else {
                json!(round1(losses.iter().sum::<f64>() / losses.len() as f64))
            };
            row
        })
        .collect()
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

fn current_text(adapter: &Adapter) -> String {
    if adapter.addresses.is_empty() {
        "Could not read current DNS".to_string()
    } else if adapter.dhcp {
        format!("Automatic (DHCP): {}", adapter.addresses.join(", "))
    } else {
        format!("Configured DNS: {}", adapter.addresses.join(", "))
    }
}

fn status_payload(adapter: &Adapter, rows: Vec<Value>, restore: bool) -> Value {
    json!({
        "adapter": if adapter.name.is_empty() { "Network adapter unavailable".to_string() } else { adapter.name.clone() },
        "interface_index": adapter.index,
        "current_dns": adapter.addresses,
        "dhcp": adapter.dhcp,
        "current_text": current_text(adapter),
        "results": rows,
        "can_restore": restore,
        "message": "DNS settings read.",
    })
}

pub fn status(config: &Mutex<Value>) -> Value {
    let adapter = read_adapter();
    capture_original(config, &adapter);
    let rows = with_measurements(
        provider_rows(custom_servers(config), &adapter),
        &cached_results(config),
    );
    status_payload(&adapter, rows, can_restore(config))
}

pub fn add_custom(config: &Mutex<Value>, ip: &str) -> Value {
    let Ok(parsed) = ip.trim().parse::<Ipv4Addr>() else {
        let mut result = status(config);
        result["message"] = json!("Enter a valid IPv4 address.");
        return result;
    };
    let ip = parsed.to_string();

    if let Ok(mut guard) = config.lock() {
        let custom = ensure_dns_node(&mut guard)["custom"]
            .as_array_mut()
            .expect("dns.custom is an array");
        if !custom.iter().any(|v| v.as_str() == Some(ip.as_str())) {
            custom.push(json!(ip));
        }
        let _ = crate::config::save(&guard);
    }

    let mut result = status(config);
    result["message"] = json!(format!("Added {ip}. Run Test DNS to measure it."));
    result
}

pub fn remove_custom(config: &Mutex<Value>, ip: &str) -> Value {
    if let Ok(mut guard) = config.lock() {
        if let Some(custom) = ensure_dns_node(&mut guard)["custom"].as_array_mut() {
            custom.retain(|v| v.as_str() != Some(ip));
        }
        let _ = crate::config::save(&guard);
    }
    status(config)
}

/// Probes per endpoint. Four echoes could only ever report loss in 25 % steps
/// (0 / 25 / 50 / 75 / 100), which read as buckets rather than a measurement;
/// 30 probes resolve it to ~3 % and, with the sent/received counts reported as
/// well, the number is the real fraction of the probes this endpoint answered.
const PROBES: u32 = 30;
/// Per-probe reply timeout.
#[cfg(windows)]
const PROBE_TIMEOUT_MS: u32 = 400;
/// Stop early once an endpoint has clearly stopped answering, so an unreachable
/// DNS server still costs about the same as the old four long timeouts.
#[cfg(windows)]
const GIVE_UP_AFTER: u32 = 5;

/// Point the adapter at `servers`, or back at DHCP when `None`. Asks for
/// administrator approval.
#[cfg(windows)]
fn set_servers(index: u32, _adapter: &str, servers: Option<&[String]>) -> (bool, String) {
    let target = match servers {
        None => "-ResetServerAddresses".to_string(),
        Some(ips) => {
            let list = ips.iter().map(|ip| format!("'{ip}'")).collect::<Vec<_>>().join(",");
            format!("-ServerAddresses @({list})")
        }
    };
    let script = format!(
        "$ErrorActionPreference=\"Stop\"; Set-DnsClientServerAddress -InterfaceIndex {index} {target}"
    );
    powershell::run(&script, true, std::time::Duration::from_secs(25))
}

/// ICMP echoes: `(avg_ms, best_ms, loss_pct, sent, received)`.
#[cfg(windows)]
fn ping(ip: &str) -> (Option<f64>, Option<f64>, f64, u32, u32) {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho, ICMP_ECHO_REPLY,
    };

    let Ok(address) = ip.parse::<Ipv4Addr>() else {
        return (None, None, 100.0, 0, 0);
    };
    // IcmpSendEcho wants the destination in network byte order.
    let destination = u32::from_ne_bytes(address.octets());
    let payload = [0x4eu8; 32];

    let mut samples: Vec<f64> = Vec::new();
    let mut sent = 0u32;
    let mut received = 0u32;
    let mut consecutive_lost = 0u32;

    unsafe {
        let handle = IcmpCreateFile();
        if handle.is_null() {
            return (None, None, 100.0, 0, 0);
        }

        for _ in 0..PROBES {
            // The reply buffer must hold the header plus the echoed payload.
            let mut buffer =
                vec![0u8; std::mem::size_of::<ICMP_ECHO_REPLY>() + payload.len() + 32];
            let count = IcmpSendEcho(
                handle,
                destination,
                payload.as_ptr().cast(),
                payload.len() as u16,
                std::ptr::null(),
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                PROBE_TIMEOUT_MS,
            );
            sent += 1;

            // The reply header sits at the front of the buffer.
            let ok = count != 0 && {
                let reply = &*(buffer.as_ptr() as *const ICMP_ECHO_REPLY);
                if reply.Status == 0 {
                    samples.push(reply.RoundTripTime as f64);
                    true
                } else {
                    false
                }
            };

            if ok {
                received += 1;
                consecutive_lost = 0;
            } else {
                consecutive_lost += 1;
                if consecutive_lost >= GIVE_UP_AFTER {
                    break;
                }
            }
        }

        IcmpCloseHandle(handle);
    }

    let loss = if sent == 0 {
        100.0
    } else {
        (sent - received) as f64 / sent as f64 * 100.0
    };

    if samples.is_empty() {
        return (None, None, round1(loss), sent, received);
    }
    let avg = samples.iter().sum::<f64>() / samples.len() as f64;
    let best = samples.iter().cloned().fold(f64::MAX, f64::min);
    (Some(round1(avg)), Some(best), round1(loss), sent, received)
}

pub fn test(config: &Mutex<Value>) -> Value {
    let adapter = read_adapter();
    capture_original(config, &adapter);

    let rows = with_measurements(
        provider_rows(custom_servers(config), &adapter),
        &cached_results(config),
    );

    let mut jobs: Vec<(usize, String)> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        if let Some(ips) = row["ips"].as_array() {
            for ip in ips.iter().filter_map(|v| v.as_str()) {
                jobs.push((index, ip.to_string()));
            }
        }
    }

    let handles: Vec<_> = jobs
        .into_iter()
        .map(|(index, ip)| std::thread::spawn(move || (index, ping(&ip))))
        .collect();

    type Ping = (Option<f64>, Option<f64>, f64, u32, u32);
    let mut results: Vec<(usize, Ping)> = Vec::new();
    for handle in handles {
        if let Ok(result) = handle.join() {
            results.push(result);
        }
    }

    let mut measured: Vec<Value> = Vec::new();
    for (index, row) in rows.iter().enumerate() {
        let samples: Vec<&Ping> = results
            .iter()
            .filter(|(i, _)| *i == index)
            .map(|(_, s)| s)
            .collect();

        let averages: Vec<f64> = samples.iter().filter_map(|s| s.0).collect();
        let bests: Vec<f64> = samples.iter().filter_map(|s| s.1).collect();
        let losses: Vec<f64> = samples.iter().map(|s| s.2).collect();
        // Probe counts travel with the percentage so the UI can show the real
        // fraction (e.g. 3.3 % from 1/30) instead of a rounded step.
        let sent: u32 = samples.iter().map(|s| s.3).sum();
        let received: u32 = samples.iter().map(|s| s.4).sum();

        measured.push(json!({
            "name": row["name"],
            "ips": row["ips"],
            "avg_ms": if averages.is_empty() { Value::Null } else { json!(round1(averages.iter().sum::<f64>() / averages.len() as f64)) },
            "best_ms": bests.iter().cloned().fold(None, |acc: Option<f64>, v| Some(acc.map_or(v, |a| a.min(v)))).map(|v| json!(v)).unwrap_or(Value::Null),
            "loss_pct": if losses.is_empty() { json!(100.0) } else { json!(round1(losses.iter().sum::<f64>() / losses.len() as f64)) },
            "sent": sent,
            "received": received,
            "custom": row["custom"],
            "is_current": row["is_current"],
        }));
    }

    let mut fastest: Option<Value> = None;
    let mut best_key = f64::MAX;
    for row in &measured {
        let (Some(avg), Some(loss)) = (row["avg_ms"].as_f64(), row["loss_pct"].as_f64()) else {
            continue;
        };
        if loss >= 100.0 {
            continue;
        }
        if avg < best_key {
            best_key = avg;
            fastest = Some(row.clone());
        }
    }

    if let Ok(mut guard) = config.lock() {
        let fastest_name = fastest
            .as_ref()
            .and_then(|f| f["name"].as_str().map(str::to_string));
        let node = ensure_dns_node(&mut guard);
        node["last_results"] = json!(measured);
        node["fastest_name"] = fastest_name.map(Value::String).unwrap_or(Value::Null);
        let _ = crate::config::save(&guard);
    }

    let message = match fastest.as_ref() {
        Some(f) => format!(
            "Fastest reachable DNS: {} ({} ms average ICMP response). This does not predict in-game ping.",
            f["name"].as_str().unwrap_or("unknown"),
            f["avg_ms"].as_f64().unwrap_or(0.0)
        ),
        None => "No DNS server replied to ping. Some DNS providers block ICMP, so results may be inconclusive.".to_string(),
    };

    let mut payload = status_payload(&adapter, rows, can_restore(config));
    payload["results"] = json!(measured);
    payload["fastest"] = fastest.unwrap_or(Value::Null);
    payload["message"] = json!(message);
    payload
}

fn snapshot(index: u32, dhcp: bool, addresses: &[String], adapter: &str) -> Value {
    json!({
        "interface_index": index,
        "dhcp": dhcp,
        "addresses": addresses,
        "adapter": adapter,
        "captured_at": timestamp(),
    })
}

pub fn apply(config: &Mutex<Value>, addresses: &[String]) -> Value {
    let mut valid: Vec<String> = Vec::new();
    for address in addresses {
        match address.parse::<Ipv4Addr>() {
            Ok(ip) => valid.push(ip.to_string()),
            Err(_) => return json!({ "ok": false, "message": "Invalid DNS address." }),
        }
    }
    if valid.is_empty() {
        return json!({ "ok": false, "message": "No DNS addresses selected." });
    }

    let current = status(config);
    let Some(index) = current["interface_index"].as_u64() else {
        return json!({ "ok": false, "message": "Could not identify an active network adapter." });
    };
    let index = index as u32;
    let dhcp = current["dhcp"].as_bool().unwrap_or(false);
    let adapter_name = current["adapter"].as_str().unwrap_or_default().to_string();
    let current_ips: Vec<String> = current["current_dns"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();

    let rollback = snapshot(index, dhcp, &current_ips, &adapter_name);

    // Persist both the permanent original record and the rollback snapshot
    // *before* UAC, so a crash mid-elevation can still be undone.
    let saved = match config.lock() {
        Ok(mut guard) => {
            let node = ensure_dns_node(&mut guard);
            if node["original_dns"].is_null() {
                node["original_dns"] = rollback.clone();
            }
            if node["previous"].is_null() {
                node["previous"] = rollback;
            }
            crate::config::save(&guard).is_ok()
        }
        Err(_) => false,
    };
    if !saved {
        return json!({
            "ok": false,
            "message": "Could not save the original/previous DNS settings to config.astra, so no changes were made.",
        });
    }

    let (ok, output) = set_servers(index, &adapter_name, Some(&valid));

    if let Ok(mut guard) = config.lock() {
        if ok {
            ensure_dns_node(&mut guard)["last_applied"] = json!({
                "interface_index": index,
                "addresses": valid,
            });
        }
        let _ = crate::config::save(&guard);
    }

    if ok {
        json!({
            "ok": true,
            "message": "DNS updated. If lookup fails, use Restore Previous DNS. This affects DNS lookups, not in-game ping.",
        })
    } else {
        json!({
            "ok": false,
            "message": format!(
                "DNS was not changed. Your previous DNS snapshot was saved. Approve the administrator prompt if shown, then try again. {}",
                truncate(&output, 180)
            ),
        })
    }
}

pub fn restore(config: &Mutex<Value>) -> Value {
    let previous = config
        .lock()
        .map(|guard| guard["tweaks"]["dns"]["previous"].clone())
        .unwrap_or(Value::Null);
    if previous.is_null() {
        return json!({ "ok": false, "message": "No previous DNS configuration has been saved." });
    }
    let Some(index) = previous["interface_index"].as_u64() else {
        return json!({ "ok": false, "message": "Saved network adapter is unavailable." });
    };
    let index = index as u32;

    let ips: Vec<String> = previous["addresses"]
        .as_array()
        .map(|a| a.iter().filter_map(parse_ip).collect())
        .unwrap_or_default();
    let servers = if previous["dhcp"].as_bool().unwrap_or(false) {
        None
    } else if ips.is_empty() {
        return json!({
            "ok": false,
            "message": "Previous static DNS addresses were not available to restore.",
        });
    } else {
        Some(ips.as_slice())
    };

    let adapter = previous["adapter"].as_str().unwrap_or_default();
    let (ok, output) = set_servers(index, adapter, servers);
    if ok {
        if let Ok(mut guard) = config.lock() {
            let node = ensure_dns_node(&mut guard);
            node["previous"] = Value::Null;
            node["last_applied"] = Value::Null;
            let _ = crate::config::save(&guard);
        }
        json!({ "ok": true, "message": "Previous DNS configuration restored." })
    } else {
        json!({
            "ok": false,
            "message": format!(
                "Could not restore DNS. Approve the administrator prompt if shown, then try again. {}",
                truncate(&output, 180)
            ),
        })
    }
}

fn truncate(text: &str, limit: usize) -> String {
    if text.chars().count() <= limit {
        return text.to_string();
    }
    text.chars().take(limit).collect::<String>() + "…"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ipv4_validation_is_strict() {
        assert_eq!(parse_ip(&json!("1.1.1.1")).as_deref(), Some("1.1.1.1"));
        assert_eq!(parse_ip(&json!(" 8.8.8.8 ")).as_deref(), Some("8.8.8.8"));
        assert!(parse_ip(&json!("1.1.1")).is_none());
        assert!(parse_ip(&json!("999.1.1.1")).is_none());
        assert!(parse_ip(&json!("not-an-ip")).is_none());
    }

    #[test]
    fn cached_measurements_attach_to_matching_rows() {
        let rows = vec![json!({"name":"Cloudflare","ips":["1.1.1.1","1.0.0.1"],"custom":false,"is_current":false})];
        let cached = json!([{"ips":["1.1.1.1"],"avg_ms":12.0,"best_ms":9.0,"loss_pct":0.0}]);
        let merged = with_measurements(rows, &cached);
        assert_eq!(merged[0]["avg_ms"], json!(12.0));
        assert_eq!(merged[0]["best_ms"], json!(9.0));
    }

    #[test]
    fn untested_rows_keep_null_metrics() {
        let rows = vec![json!({"name":"Quad9","ips":["9.9.9.9"],"custom":false,"is_current":false})];
        let merged = with_measurements(rows, &json!([]));
        assert!(merged[0]["avg_ms"].is_null());
        assert!(merged[0]["loss_pct"].is_null());
    }

    #[test]
    fn custom_servers_appear_as_their_own_row() {
        let adapter = Adapter {
            name: "Ethernet".into(),
            index: Some(4),
            addresses: vec!["192.168.1.1".into()],
            dhcp: true,
        };
        let rows = provider_rows(vec!["10.0.0.1".into()], &adapter);
        assert!(rows
            .iter()
            .any(|r| r["name"] == json!("Custom DNS") && r["ips"][0] == json!("10.0.0.1")));
        assert!(rows
            .iter()
            .any(|r| r["is_current"] == json!(true) && r["ips"][0] == json!("192.168.1.1")));
    }

    #[test]
    fn localhost_responds_to_icmp() {
        // 127.0.0.1 always answers, so this proves the ICMP path and the RTT
        // read are wired correctly without depending on the internet.
        let (avg, best, loss, sent, received) = ping("127.0.0.1");
        assert_eq!(loss, 0.0, "loopback should never lose packets");
        assert_eq!(sent, PROBES, "every scheduled probe should be sent");
        assert_eq!(received, sent, "loopback answers every probe");
        assert!(avg.is_some() && best.is_some());
        assert!(avg.unwrap() < 50.0);
    }
}
