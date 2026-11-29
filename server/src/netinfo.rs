//! Network diagnostic endpoints, ported from the omni CLI `net` and `port`
//! modules: public IP + geo lookup, DNS records, TCP ping, whois, HTTP
//! fetch, statuspage probes, and port check/find/scan.
//!
//! Everything here is blocking (UDP/TCP sockets, ureq, sysinfo) — handlers
//! must call these via `tokio::task::spawn_blocking`.

use std::io::{BufRead, Read};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};
use serde::Serialize;
use sysinfo::Networks;

// ---- shared HTTP client (omni `requests.rs` parity) ----

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .into()
}

fn http_get(url: &str) -> Result<Vec<u8>> {
    let mut resp = agent().get(url).call()?;
    let mut buf = Vec::new();
    resp.body_mut().as_reader().read_to_end(&mut buf)?;
    Ok(buf)
}

/// Generic request mirroring omni `requests::request` — GET/POST/PUT/DELETE
/// with an optional byte body and `key:value` headers. Returns
/// (status, content_type, body); 4xx/5xx are returned, not errors.
pub fn http_fetch(
    method: &str,
    url: &str,
    body: Option<&[u8]>,
    headers: &[(String, String)],
) -> Result<(u16, String, Vec<u8>)> {
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(30)))
        .http_status_as_error(false)
        .build()
        .new_agent();
    let mut resp = match method.to_uppercase().as_str() {
        "GET" => {
            let mut req = agent.get(url);
            for (k, v) in headers {
                req = req.header(k.as_str(), v.as_str());
            }
            req.call()?
        }
        "POST" => {
            let mut req = agent.post(url);
            for (k, v) in headers {
                req = req.header(k.as_str(), v.as_str());
            }
            req.send(body.unwrap_or(&[]))?
        }
        "PUT" => {
            let mut req = agent.put(url);
            for (k, v) in headers {
                req = req.header(k.as_str(), v.as_str());
            }
            req.send(body.unwrap_or(&[]))?
        }
        "DELETE" => {
            let mut req = agent.delete(url);
            for (k, v) in headers {
                req = req.header(k.as_str(), v.as_str());
            }
            req.call()?
        }
        m => anyhow::bail!("unsupported method: {m}"),
    };
    let status = resp.status().as_u16();
    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let mut buf = Vec::new();
    resp.body_mut().as_reader().read_to_end(&mut buf)?;
    Ok((status, content_type, buf))
}

// ---- GET /net/ip — public IP + geo (omni `net ip`) ----

#[derive(Debug, Serialize)]
pub struct IpInfo {
    pub ip: String,
    pub version: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub city: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub region: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub country_name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub country_code: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub postal: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub latitude: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub longitude: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub timezone: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub org: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub asn: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct IpResponse {
    /// Public IP geo info; `None` when both providers fail.
    pub public: Option<IpInfo>,
    /// LAN interfaces from sysinfo (`name` + `addr/prefix` list).
    pub interfaces: Vec<IpInterface>,
}

#[derive(Debug, Serialize)]
pub struct IpInterface {
    pub name: String,
    pub addresses: Vec<String>,
}

pub fn ip_info() -> IpResponse {
    IpResponse {
        public: public_ip_info().ok(),
        interfaces: lan_interfaces(),
    }
}

fn lan_interfaces() -> Vec<IpInterface> {
    let Ok(nets) = Networks::new_with_refreshed_list() else {
        return Vec::new();
    };
    let mut out: Vec<IpInterface> = nets
        .iter()
        .map(|(name, data)| IpInterface {
            name: name.to_string_lossy().into_owned(),
            addresses: data.ip_networks().iter().map(|n| n.to_string()).collect(),
        })
        .filter(|i| !i.addresses.is_empty())
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn public_ip_info() -> Result<IpInfo> {
    let ip = fetch_public_ip()?;
    match fetch_ipinfo(&ip) {
        Ok(mut info) => {
            info.provider = Some("IPinfo".to_string());
            Ok(info)
        }
        Err(e) => {
            tracing::debug!("ipinfo failed ({e}), falling back to ipapi");
            let mut info = fetch_ipapi(&ip)?;
            info.provider = Some("ipapi".to_string());
            Ok(info)
        }
    }
}

fn fetch_public_ip() -> Result<String> {
    let body = http_get("https://api.ipify.org?format=json")
        .map_err(|e| anyhow!("failed to fetch public IP: {e}"))?;
    let v: serde_json::Value =
        serde_json::from_slice(&body).map_err(|e| anyhow!("failed to parse IP response: {e}"))?;
    v["ip"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| anyhow!("failed to parse IP response: missing ip field"))
}

fn sfield(d: &serde_json::Value, k: &str) -> String {
    d[k].as_str().unwrap_or("").to_string()
}

fn fetch_ipinfo(ip: &str) -> Result<IpInfo> {
    let body = http_get(&format!("https://ipinfo.io/{ip}/json"))
        .map_err(|e| anyhow!("IPinfo request failed: {e}"))?;
    let d: serde_json::Value =
        serde_json::from_slice(&body).map_err(|e| anyhow!("failed to parse IPinfo: {e}"))?;
    let (lat, lon) = sfield(&d, "loc")
        .split_once(',')
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .unwrap_or_default();
    Ok(IpInfo {
        ip: sfield(&d, "ip"),
        version: if ip.contains(':') { "IPv6" } else { "IPv4" }.to_string(),
        city: sfield(&d, "city"),
        region: sfield(&d, "region"),
        country_name: sfield(&d, "country"),
        country_code: sfield(&d, "country"),
        postal: sfield(&d, "postal"),
        latitude: lat,
        longitude: lon,
        timezone: sfield(&d, "timezone"),
        org: sfield(&d, "org"),
        asn: sfield(&d, "org"),
        provider: None,
    })
}

fn fetch_ipapi(ip: &str) -> Result<IpInfo> {
    let body = http_get(&format!("https://ipapi.co/{ip}/json/"))
        .map_err(|e| anyhow!("ipapi request failed: {e}"))?;
    let d: serde_json::Value =
        serde_json::from_slice(&body).map_err(|e| anyhow!("failed to parse ipapi: {e}"))?;
    let f = |k: &str| d[k].as_f64().unwrap_or(0.0);
    Ok(IpInfo {
        ip: sfield(&d, "ip"),
        version: sfield(&d, "version"),
        city: sfield(&d, "city"),
        region: sfield(&d, "region"),
        country_name: sfield(&d, "country_name"),
        country_code: sfield(&d, "country_code"),
        postal: sfield(&d, "postal"),
        latitude: format!("{:?}", f("latitude")),
        longitude: format!("{:?}", f("longitude")),
        timezone: sfield(&d, "timezone"),
        org: sfield(&d, "org"),
        asn: sfield(&d, "asn"),
        provider: None,
    })
}

// ---- GET /net/dns — DNS records (omni `net ip dns`) ----

const TYPE_A: u16 = 1;
const TYPE_NS: u16 = 2;
const TYPE_CNAME: u16 = 5;
const TYPE_MX: u16 = 15;
const TYPE_TXT: u16 = 16;
const TYPE_AAAA: u16 = 28;

#[derive(Debug, Default, Serialize)]
pub struct DnsResult {
    pub domain: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub a: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aaaa: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cname: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mx: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ns: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub txt: Vec<String>,
}

/// `record_type`: comma-separated subset of a,aaaa,cname,mx,ns,txt
/// (empty = all).
pub fn dns_lookup(domain: &str, record_type: &str) -> Result<DnsResult> {
    let types: Vec<String> = if record_type.trim().is_empty() {
        ["a", "aaaa", "cname", "mx", "ns", "txt"]
            .into_iter()
            .map(String::from)
            .collect()
    } else {
        record_type
            .split(',')
            .map(|t| t.trim().to_lowercase())
            .filter(|t| !t.is_empty())
            .collect()
    };

    let mut result = DnsResult {
        domain: domain.to_string(),
        ..Default::default()
    };

    for t in &types {
        match t.as_str() {
            "a" | "aaaa" => {
                let want_v4 = t == "a";
                if let Ok(ips) = lookup(domain, if want_v4 { TYPE_A } else { TYPE_AAAA }) {
                    for ip in ips {
                        if ip.is_ipv4() == want_v4 {
                            if want_v4 {
                                result.a.push(ip.to_string());
                            } else {
                                result.aaaa.push(ip.to_string());
                            }
                        }
                    }
                }
            }
            "cname" => {
                if let Ok(names) = lookup_names(domain, TYPE_CNAME) {
                    if let Some(first) = names.first() {
                        result.cname = first.trim_end_matches('.').to_string();
                    }
                }
            }
            "mx" => {
                if let Ok(mxs) = lookup_mx(domain) {
                    for (pref, host) in mxs {
                        let host = host.trim_end_matches('.');
                        if !host.is_empty() {
                            result.mx.push(format!("{host} (priority {pref})"));
                        }
                    }
                }
            }
            "ns" => {
                if let Ok(names) = lookup_names(domain, TYPE_NS) {
                    for n in names {
                        let n = n.trim_end_matches('.');
                        if !n.is_empty() {
                            result.ns.push(n.to_string());
                        }
                    }
                }
            }
            "txt" => {
                if let Ok(txts) = lookup_txt(domain) {
                    result.txt.extend(txts);
                }
            }
            other => anyhow::bail!("unsupported record type: {other}"),
        }
    }
    Ok(result)
}

fn nameservers() -> Vec<IpAddr> {
    let mut out = Vec::new();
    if let Ok(conf) = std::fs::read_to_string("/etc/resolv.conf") {
        for line in conf.lines() {
            if let Some(ns) = line.strip_prefix("nameserver") {
                if let Ok(ip) = ns.trim().parse::<IpAddr>() {
                    out.push(ip);
                }
            }
        }
    }
    if out.is_empty() {
        out.push(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)));
    }
    out
}

fn encode_name(name: &str) -> Vec<u8> {
    let mut out = Vec::new();
    for label in name.trim_end_matches('.').split('.') {
        if label.is_empty() {
            continue;
        }
        out.push(label.len().min(63) as u8);
        out.extend_from_slice(&label.as_bytes()[..label.len().min(63)]);
    }
    out.push(0);
    out
}

fn build_query(domain: &str, qtype: u16) -> Vec<u8> {
    let id: u16 = rand::random();
    let mut pkt = Vec::with_capacity(512);
    pkt.extend_from_slice(&id.to_be_bytes());
    pkt.extend_from_slice(&0x0100u16.to_be_bytes()); // RD
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QDCOUNT
    pkt.extend_from_slice(&0u16.to_be_bytes());
    pkt.extend_from_slice(&0u16.to_be_bytes());
    pkt.extend_from_slice(&0u16.to_be_bytes());
    pkt.extend_from_slice(&encode_name(domain));
    pkt.extend_from_slice(&qtype.to_be_bytes());
    pkt.extend_from_slice(&1u16.to_be_bytes()); // QCLASS IN
    pkt
}

fn exchange(domain: &str, qtype: u16) -> Result<Vec<u8>> {
    let pkt = build_query(domain, qtype);
    let mut last_err = anyhow!("no nameservers configured");
    for ns in nameservers() {
        let sock = match UdpSocket::bind("0.0.0.0:0") {
            Ok(s) => s,
            Err(e) => {
                last_err = anyhow!("{e}");
                continue;
            }
        };
        sock.set_read_timeout(Some(Duration::from_secs(5))).ok();
        let server = SocketAddr::new(ns, 53);
        if sock.send_to(&pkt, server).is_err() {
            last_err = anyhow!("send to {server} failed");
            continue;
        }
        let mut buf = [0u8; 4096];
        match sock.recv_from(&mut buf) {
            Ok((n, _)) => return Ok(buf[..n].to_vec()),
            Err(e) => last_err = anyhow!("dns {server}: {e}"),
        }
    }
    Err(last_err)
}

struct Packet<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> Packet<'a> {
    fn u16(&mut self) -> Option<u16> {
        let v = u16::from_be_bytes([*self.buf.get(self.pos)?, *self.buf.get(self.pos + 1)?]);
        self.pos += 2;
        Some(v)
    }
    fn u32(&mut self) -> Option<u32> {
        let v = u32::from_be_bytes([
            *self.buf.get(self.pos)?,
            *self.buf.get(self.pos + 1)?,
            *self.buf.get(self.pos + 2)?,
            *self.buf.get(self.pos + 3)?,
        ]);
        self.pos += 4;
        Some(v)
    }
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.buf.get(self.pos..self.pos + n)?;
        self.pos += n;
        Some(s)
    }
    fn name(&mut self) -> Option<String> {
        let mut labels = Vec::new();
        let mut pos = self.pos;
        let mut jumped = false;
        let mut end = self.pos;
        let mut hops = 0usize;
        loop {
            hops += 1;
            if hops > 128 {
                return None;
            }
            let len = *self.buf.get(pos)? as usize;
            if len & 0xC0 == 0xC0 {
                if !jumped {
                    end = pos + 2;
                    jumped = true;
                }
                let off = ((len & 0x3F) << 8) | (*self.buf.get(pos + 1)? as usize);
                pos = off;
                continue;
            }
            if len == 0 {
                if !jumped {
                    end = pos + 1;
                }
                break;
            }
            pos += 1;
            let label = self.buf.get(pos..pos + len)?;
            labels.push(String::from_utf8_lossy(label).into_owned());
            pos += len;
        }
        self.pos = end;
        Some(labels.join("."))
    }
    fn answers(&mut self) -> Vec<(u16, usize, usize)> {
        let mut out = Vec::new();
        let _id = self.u16();
        let _flags = self.u16();
        let qd = self.u16().unwrap_or(0) as usize;
        let an = self.u16().unwrap_or(0) as usize;
        let _ns_count = self.u16();
        let _ar = self.u16();
        for _ in 0..qd {
            self.name();
            self.u16();
            self.u16();
        }
        for _ in 0..an {
            self.name();
            let Some(atype) = self.u16() else { break };
            self.u16(); // class
            self.u32(); // ttl
            let Some(rdlen) = self.u16().map(|v| v as usize) else {
                break;
            };
            let start = self.pos;
            if self.take(rdlen).is_none() {
                break;
            }
            out.push((atype, start, self.pos));
        }
        out
    }
}

fn parse_answers(packet: &[u8], qtype: u16) -> Vec<(u16, usize, usize)> {
    let mut p = Packet {
        buf: packet,
        pos: 0,
    };
    p.answers()
        .into_iter()
        .filter(|(t, _, _)| *t == qtype)
        .collect()
}

fn lookup(domain: &str, qtype: u16) -> Result<Vec<IpAddr>> {
    let packet = exchange(domain, qtype)?;
    let mut out = Vec::new();
    for (_, start, end) in parse_answers(&packet, qtype) {
        let rdata = &packet[start..end];
        match qtype {
            TYPE_A if rdata.len() == 4 => {
                out.push(IpAddr::V4(Ipv4Addr::new(
                    rdata[0], rdata[1], rdata[2], rdata[3],
                )));
            }
            TYPE_AAAA if rdata.len() == 16 => {
                let mut o = [0u8; 16];
                o.copy_from_slice(rdata);
                out.push(IpAddr::V6(Ipv6Addr::from(o)));
            }
            _ => {}
        }
    }
    Ok(out)
}

fn lookup_names(domain: &str, qtype: u16) -> Result<Vec<String>> {
    let packet = exchange(domain, qtype)?;
    let mut out = Vec::new();
    for (_, start, _) in parse_answers(&packet, qtype) {
        let mut p = Packet {
            buf: &packet,
            pos: start,
        };
        if let Some(name) = p.name() {
            out.push(name);
        }
    }
    Ok(out)
}

fn lookup_mx(domain: &str) -> Result<Vec<(u16, String)>> {
    let packet = exchange(domain, TYPE_MX)?;
    let mut out = Vec::new();
    for (_, start, _) in parse_answers(&packet, TYPE_MX) {
        if start + 2 > packet.len() {
            continue;
        }
        let pref = u16::from_be_bytes([packet[start], packet[start + 1]]);
        let mut p = Packet {
            buf: &packet,
            pos: start + 2,
        };
        if let Some(name) = p.name() {
            out.push((pref, name));
        }
    }
    Ok(out)
}

fn lookup_txt(domain: &str) -> Result<Vec<String>> {
    let packet = exchange(domain, TYPE_TXT)?;
    let mut out = Vec::new();
    for (_, start, end) in parse_answers(&packet, TYPE_TXT) {
        let rdata = &packet[start..end];
        let mut pos = 0usize;
        let mut parts = Vec::new();
        while pos < rdata.len() {
            let len = rdata[pos] as usize;
            pos += 1;
            if pos + len > rdata.len() {
                break;
            }
            parts.push(String::from_utf8_lossy(&rdata[pos..pos + len]).to_string());
            pos += len;
        }
        if !parts.is_empty() {
            out.push(parts.concat());
        }
    }
    Ok(out)
}

// ---- GET /net/ping — TCP connect latency (omni `net ping`) ----

#[derive(Debug, Serialize)]
pub struct PingAttempt {
    pub seq: u32,
    pub success: bool,
    pub latency_ms: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub error: String,
}

#[derive(Debug, Serialize)]
pub struct PingSummary {
    pub host: String,
    pub port: u16,
    pub sent: u32,
    pub successes: u32,
    pub failures: u32,
    pub loss_percent: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avg_ms: Option<f64>,
    pub results: Vec<PingAttempt>,
}

/// `timeout` is seconds (fractional ok). `count` clamped to 1..=20.
pub fn tcp_ping(host: &str, port: u16, count: u32, timeout_secs: f64) -> Result<PingSummary> {
    let count = count.clamp(1, 20);
    let timeout = Duration::from_secs_f64(timeout_secs.clamp(0.1, 30.0));
    let addr = format!("{host}:{port}");
    let resolved = addr
        .to_socket_addrs()
        .ok()
        .and_then(|mut it| it.next())
        .ok_or_else(|| anyhow!("lookup {addr}: no such host"))?;

    let mut results = Vec::with_capacity(count as usize);
    let mut total_ms = 0.0f64;
    for i in 0..count {
        let start = Instant::now();
        let conn = TcpStream::connect_timeout(&resolved, timeout);
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        match conn {
            Ok(c) => {
                drop(c);
                total_ms += elapsed_ms;
                results.push(PingAttempt {
                    seq: i + 1,
                    success: true,
                    latency_ms: (elapsed_ms * 10.0).round() / 10.0,
                    error: String::new(),
                });
            }
            Err(e) => results.push(PingAttempt {
                seq: i + 1,
                success: false,
                latency_ms: 0.0,
                error: e.to_string(),
            }),
        }
    }
    let successes = results.iter().filter(|r| r.success).count() as u32;
    Ok(PingSummary {
        host: host.to_string(),
        port,
        sent: count,
        successes,
        failures: count - successes,
        loss_percent: (count - successes) as f64 / count as f64 * 100.0,
        avg_ms: (successes > 0).then(|| (total_ms / successes as f64 * 10.0).round() / 10.0),
        results,
    })
}

// ---- GET /net/whois — whois lookup (omni `net whois`) ----

fn whois_server(domain: &str) -> String {
    let parts: Vec<&str> = domain.split('.').collect();
    if parts.len() < 2 {
        return "whois.iana.org".to_string();
    }
    match parts[parts.len() - 1] {
        "com" | "net" => "whois.verisign-grs.com",
        "org" => "whois.pir.org",
        "io" => "whois.nic.io",
        "dev" => "whois.nic.dev",
        "app" => "whois.nic.google",
        "ai" => "whois.nic.ai",
        "me" => "whois.nic.me",
        "co" => "whois.nic.co",
        "uk" => "whois.nic.uk",
        "de" => "whois.denic.de",
        "jp" => "whois.jprs.jp",
        "fr" => "whois.nic.fr",
        "xyz" => "whois.nic.xyz",
        other => return format!("whois.nic.{other}"),
    }
    .to_string()
}

pub fn whois(domain: &str, server: &str) -> Result<String> {
    let domain = domain.trim();
    if domain.is_empty() {
        anyhow::bail!("domain is required");
    }
    let server = if server.trim().is_empty() {
        whois_server(domain)
    } else {
        server.trim().to_string()
    };
    let addr = format!("{server}:43");
    let conn = TcpStream::connect_timeout(
        &addr
            .to_socket_addrs()
            .context("resolve whois server")?
            .next()
            .context("no address")?,
        Duration::from_secs(10),
    )
    .with_context(|| format!("connect to {server}"))?;
    conn.set_read_timeout(Some(Duration::from_secs(10))).ok();
    conn.set_write_timeout(Some(Duration::from_secs(10))).ok();
    let mut w = conn.try_clone()?;
    use std::io::Write;
    writeln!(w, "{domain}")?;
    let reader = std::io::BufReader::new(conn);
    let mut lines = Vec::new();
    for line in reader.lines() {
        lines.push(line?);
    }
    Ok(lines.join("\n"))
}

// ---- GET /net/status — statuspage.io probes (omni `net status`) ----

#[derive(Debug, Serialize)]
pub struct ServiceStatus {
    pub group: &'static str,
    pub name: String,
    /// "Healthy" | "Offline" | "Error: …"
    pub status: String,
}

fn status_services() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        (
            "atlassian",
            "analytics",
            "https://analytics.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "atlas",
            "https://atlas.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "compass",
            "https://compass.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "confluence",
            "https://confluence.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "developer",
            "https://developer.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "guard",
            "https://guard.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "jira-service-management",
            "https://jira-service-management.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "jira-software",
            "https://jira-software.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "opsgenie",
            "https://opsgenie.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "partners",
            "https://partners.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "support",
            "https://support.status.atlassian.com/api/v2/status.json",
        ),
        (
            "atlassian",
            "trello",
            "https://trello.status.atlassian.com/api/v2/status.json",
        ),
        (
            "crypto",
            "hedera",
            "https://status.hedera.com/api/v2/status.json",
        ),
        (
            "crypto",
            "polygon",
            "https://status.polygon.technology/api/v2/status.json",
        ),
        (
            "crypto",
            "solana",
            "https://status.solana.com/api/v2/status.json",
        ),
        (
            "serverless",
            "cloudflare",
            "https://www.cloudflarestatus.com/api/v2/status.json",
        ),
        (
            "serverless",
            "flyio",
            "https://status.flyio.net/api/v2/status.json",
        ),
        (
            "serverless",
            "netlify",
            "https://www.netlifystatus.com/api/v2/status.json",
        ),
        (
            "serverless",
            "render",
            "https://status.render.com/api/v2/status.json",
        ),
        (
            "serverless",
            "supabase",
            "https://status.supabase.com/api/v2/status.json",
        ),
        (
            "serverless",
            "vercel",
            "https://www.vercel-status.com/api/v2/status.json",
        ),
        (
            "saas",
            "bitbucket",
            "https://bitbucket.status.atlassian.com/api/v2/status.json",
        ),
        (
            "saas",
            "github",
            "https://www.githubstatus.com/api/v2/status.json",
        ),
        ("saas", "npm", "https://status.npmjs.org/api/v2/status.json"),
        (
            "saas",
            "canva",
            "https://www.canvastatus.com/api/v2/status.json",
        ),
        (
            "saas",
            "figma",
            "https://status.figma.com/api/v2/status.json",
        ),
    ]
}

#[derive(serde::Deserialize)]
struct StatuspageResponse {
    status: StatuspageStatus,
}

#[derive(serde::Deserialize)]
struct StatuspageStatus {
    indicator: String,
}

fn probe(url: &str) -> String {
    match http_get(url) {
        Ok(body) => match serde_json::from_slice::<StatuspageResponse>(&body) {
            Ok(resp) if resp.status.indicator == "none" => "Healthy".to_string(),
            Ok(_) => "Offline".to_string(),
            Err(e) => format!("Error: {e}"),
        },
        Err(e) => format!("Error: {e}"),
    }
}

/// Probes run in parallel — 26 sequential HTTPS fetches would take seconds.
pub fn service_statuses() -> Vec<ServiceStatus> {
    let services = status_services();
    let results: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = services
            .iter()
            .map(|(_, _, url)| s.spawn(move || probe(url)))
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect()
    });
    services
        .into_iter()
        .zip(results)
        .map(|((group, name, _), status)| ServiceStatus {
            group,
            name: name.to_string(),
            status,
        })
        .collect()
}

// ---- port check / find / scan (omni `port` module) ----

const COMMON_PORTS: &[(u16, &str)] = &[
    (21, "FTP"),
    (22, "SSH"),
    (23, "Telnet"),
    (25, "SMTP"),
    (53, "DNS"),
    (80, "HTTP"),
    (110, "POP3"),
    (143, "IMAP"),
    (443, "HTTPS"),
    (465, "SMTPS"),
    (587, "SMTP Submission"),
    (993, "IMAPS"),
    (995, "POP3S"),
    (1433, "MSSQL"),
    (3306, "MySQL"),
    (3389, "RDP"),
    (5432, "PostgreSQL"),
    (6379, "Redis"),
    (8080, "HTTP-Alt"),
    (8443, "HTTPS-Alt"),
    (27017, "MongoDB"),
];

fn port_name(port: u16) -> &'static str {
    COMMON_PORTS
        .iter()
        .find(|(p, _)| *p == port)
        .map(|(_, n)| *n)
        .unwrap_or("Unknown")
}

/// Port spec like `22,80,443` or `8000-8100`; empty = common ports.
pub fn build_port_list(spec: &str) -> Vec<u16> {
    if spec.trim().is_empty() {
        let mut ports: Vec<u16> = COMMON_PORTS.iter().map(|(p, _)| *p).collect();
        ports.sort_unstable();
        return ports;
    }
    let mut ports = Vec::new();
    for part in spec.split(',') {
        let part = part.trim();
        if let Some((start, end)) = part.split_once('-') {
            if let (Ok(start), Ok(end)) = (start.trim().parse::<u16>(), end.trim().parse::<u16>()) {
                if start <= end {
                    ports.extend(start..=end);
                }
            }
        } else if let Ok(p) = part.parse::<u16>() {
            ports.push(p);
        }
    }
    ports.sort_unstable();
    ports.dedup();
    ports
}

pub fn check_port_open(target: &str, timeout_secs: u64) -> bool {
    let addrs: Vec<_> = match target.to_socket_addrs() {
        Ok(a) => a.collect(),
        Err(_) => return false,
    };
    for addr in addrs {
        if TcpStream::connect_timeout(&addr, Duration::from_secs(timeout_secs)).is_ok() {
            return true;
        }
    }
    false
}

#[derive(Debug, Serialize)]
pub struct OpenPort {
    pub port: u16,
    pub name: &'static str,
}

#[derive(Debug, Serialize)]
pub struct ScanResult {
    pub host: String,
    pub open_ports: Vec<OpenPort>,
}

/// `host` empty = localhost. `ports` empty = common ports.
pub fn scan_ports(host: &str, ports: &str, timeout_secs: u64) -> ScanResult {
    let dial_host = if host.trim().is_empty() {
        "localhost"
    } else {
        host.trim()
    };
    let open_ports = build_port_list(ports)
        .into_iter()
        .filter(|p| check_port_open(&format!("{dial_host}:{p}"), timeout_secs))
        .map(|p| OpenPort {
            port: p,
            name: port_name(p),
        })
        .collect();
    ScanResult {
        host: host.to_string(),
        open_ports,
    }
}

/// First available port in `start..=end` on localhost.
pub fn find_port(start: u16, end: u16) -> Result<u16> {
    for port in start..=end {
        if !check_port_open(&format!("localhost:{port}"), 1) {
            return Ok(port);
        }
    }
    Err(anyhow!("no available ports in range {start}-{end}"))
}
