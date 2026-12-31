// Bambu Lab A1 over the local network. Needs LAN Only and Developer Mode on the
// printer for control. Nothing here talks to a cloud service.
use crate::{Edit, Reply, blood, model, with};
use anyhow::{Context, Result, bail, ensure};
use rustls::{
    ClientConfig, ClientConnection, DigitallySignedStruct, SignatureScheme, StreamOwned,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature},
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use serde_json::{Value, json};
use std::{
    io::{ErrorKind, Read, Write},
    net::{IpAddr, SocketAddr, TcpStream, UdpSocket},
    os::unix::fs::OpenOptionsExt,
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};
use tauri::ipc::Response;

type Tls = StreamOwned<ClientConnection, TcpStream>;
const WAIT: Duration = Duration::from_secs(8);

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Device {
    ip: IpAddr,
    serial: String,
    code: String,
    #[serde(default)]
    name: String,
    /// SHA-256 of the certificate seen first. Later connections must match it.
    #[serde(default)]
    pin: Option<String>,
}
#[derive(Default)]
struct State {
    status: &'static str,
    error: String,
    locked: bool,
    print: Value,
    job: Value,
    frame: Option<Vec<u8>>,
    watched: Option<Instant>,
}
struct Link {
    device: Device,
    tls: Arc<ClientConfig>,
    seen: Arc<Mutex<Option<String>>>,
    stop: AtomicBool,
    busy: AtomicBool,
    out: Mutex<Sender<Value>>,
    state: Mutex<State>,
}
static LINK: Mutex<Option<Arc<Link>>> = Mutex::new(None);
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}
fn link() -> Result<Arc<Link>> {
    lock(&LINK).clone().context("Chưa kết nối máy in")
}
fn text<T>(r: Result<T>) -> Reply<T> {
    r.map_err(|e| format!("{e:#}"))
}

// Printers use a private authority. Trust the certificate on first use, require
// the printer's serial inside it, and refuse any other certificate afterwards.
#[derive(Debug)]
struct Pinned {
    serial: String,
    pin: Option<String>,
    seen: Arc<Mutex<Option<String>>>,
    provider: Arc<CryptoProvider>,
}
impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        cert: &CertificateDer,
        _: &[CertificateDer],
        _: &ServerName,
        _: &[u8],
        _: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let hash = ring::digest::digest(&ring::digest::SHA256, cert);
        let hash: String = hash.as_ref().iter().map(|b| format!("{b:02x}")).collect();
        let named = cert
            .windows(self.serial.len())
            .any(|w| w == self.serial.as_bytes());
        if !named {
            return Err(rustls::Error::General(
                "Số sê-ri không khớp với máy ở địa chỉ này".into(),
            ));
        }
        if self.pin.as_ref().is_some_and(|p| *p != hash) {
            return Err(rustls::Error::General(
                "Chứng chỉ của máy in đã đổi. Nếu bạn vừa đặt lại máy, hãy quên máy rồi thêm lại"
                    .into(),
            ));
        }
        *lock(&self.seen) = Some(hash);
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &CertificateDer,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &CertificateDer,
        d: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}
impl Link {
    fn new(device: Device) -> Result<(Arc<Self>, Receiver<Value>)> {
        #[allow(deprecated)]
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let seen = Arc::new(Mutex::new(None));
        // One shared configuration also shares sessions, which the file server
        // requires between its control and data connections.
        let tls = ClientConfig::builder_with_provider(provider.clone())
            .with_protocol_versions(&[&rustls::version::TLS12])?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Pinned {
                serial: device.serial.clone(),
                pin: device.pin.clone(),
                seen: seen.clone(),
                provider,
            }))
            .with_no_client_auth();
        let (out, inbox) = channel();
        Ok((
            Arc::new(Link {
                device,
                tls: Arc::new(tls),
                seen,
                stop: AtomicBool::new(false),
                busy: AtomicBool::new(false),
                out: Mutex::new(out),
                state: Mutex::new(State {
                    status: "connecting",
                    print: json!({}),
                    ..Default::default()
                }),
            }),
            inbox,
        ))
    }
    fn port(&self, name: &str, port: u16) -> u16 {
        // Tests run against a stand-in printer on unprivileged ports.
        let shift = cfg!(debug_assertions) || std::env::var_os("VIG_PRINTER_TEST").is_some();
        shift
            .then(|| std::env::var(format!("VIG_{name}_PORT")).ok()?.parse().ok())
            .flatten()
            .unwrap_or(port)
    }
    fn tcp(&self, port: u16) -> Result<TcpStream> {
        let s = TcpStream::connect_timeout(&SocketAddr::new(self.device.ip, port), WAIT)
            .context("Không tới được máy in. Kiểm tra máy đang bật và cùng mạng Wi-Fi")?;
        s.set_read_timeout(Some(WAIT))?;
        s.set_write_timeout(Some(Duration::from_secs(30)))?;
        s.set_nodelay(true)?;
        Ok(s)
    }
    fn wrap(&self, tcp: TcpStream) -> Result<Tls> {
        let name = ServerName::try_from(self.device.serial.clone())?;
        let mut s = StreamOwned::new(ClientConnection::new(self.tls.clone(), name)?, tcp);
        while s.conn.is_handshaking() {
            s.conn
                .complete_io(&mut s.sock)
                .map_err(|e| anyhow::anyhow!("Bắt tay bảo mật thất bại: {e}"))?;
        }
        Ok(s)
    }
    fn send(&self, v: Value) -> Result<()> {
        ensure!(
            lock(&self.state).status == "online",
            "Máy in chưa sẵn sàng nhận lệnh"
        );
        lock(&self.out)
            .send(v)
            .ok()
            .context("Kết nối đã đóng")
    }
    fn job(&self, phase: &str, percent: u64, message: &str) {
        lock(&self.state).job = json!({"phase":phase,"percent":percent,"message":message});
    }
    fn printing(&self) -> bool {
        // Unknown counts as busy until the first full report arrives.
        !matches!(
            lock(&self.state).print["gcode_state"].as_str(),
            Some("IDLE" | "FINISH" | "FAILED")
        )
    }
}

// ---- MQTT 3.1.1, only what the printer needs ----
fn field(out: &mut Vec<u8>, s: &[u8]) {
    out.extend((s.len() as u16).to_be_bytes());
    out.extend(s);
}
fn packet(kind: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![kind];
    let mut n = body.len();
    loop {
        out.push((n % 128) as u8 | if n > 127 { 128 } else { 0 });
        n /= 128;
        if n == 0 {
            break;
        }
    }
    out.extend(body);
    out
}
/// Split one packet off the buffer once it is complete.
fn unpack(buf: &mut Vec<u8>) -> Result<Option<(u8, Vec<u8>)>> {
    let (mut n, mut at) = (0usize, 1);
    loop {
        let Some(&b) = buf.get(at) else {
            return Ok(None);
        };
        n |= ((b & 127) as usize) << (7 * (at - 1));
        at += 1;
        if b & 128 == 0 {
            break;
        }
        ensure!(at <= 4, "Dữ liệu MQTT không hợp lệ");
    }
    ensure!(n < 16 << 20, "Gói MQTT quá lớn");
    if buf.len() < at + n {
        return Ok(None);
    }
    let body = buf[at..at + n].to_vec();
    let kind = buf[0];
    buf.drain(..at + n);
    Ok(Some((kind, body)))
}
fn publish(serial: &str, v: &Value) -> Vec<u8> {
    let mut body = vec![];
    field(&mut body, format!("device/{serial}/request").as_bytes());
    body.extend(v.to_string().bytes());
    packet(0x30, &body)
}
fn merge(old: &mut Value, new: Value) {
    match (old, new) {
        (Value::Object(a), Value::Object(b)) => {
            for (k, v) in b {
                merge(a.entry(k).or_insert(Value::Null), v)
            }
        }
        (a, b) => *a = b,
    }
}
fn receive(l: &Link, body: &[u8]) {
    let Some(skip) = body
        .get(..2)
        .map(|b| 2 + u16::from_be_bytes([b[0], b[1]]) as usize)
    else {
        return;
    };
    let Ok(mut v) = serde_json::from_slice::<Value>(body.get(skip..).unwrap_or_default()) else {
        return;
    };
    let p = v["print"].take();
    if !p.is_object() {
        return;
    }
    let mut s = lock(&l.state);
    // The printer answers unsigned commands like this without Developer Mode.
    let reason = p["reason"].as_str().unwrap_or_default().to_lowercase();
    if reason.contains("verify failed") || p["err_code"].as_u64() == Some(84033543) {
        s.locked = true;
    } else if p["result"] == "success" && p["command"] != "push_status" {
        s.locked = false;
    }
    if p["command"] == "push_status" {
        if let Some(bits) = p["fun"]
            .as_str()
            .and_then(|f| u64::from_str_radix(f, 16).ok())
        {
            s.locked = bits & 0x2000_0000 != 0;
        }
        merge(&mut s.print, p);
    }
}
fn session(l: &Link, inbox: &Receiver<Value>) -> Result<()> {
    let mut s = l.wrap(l.tcp(l.port("MQTT", 8883))?)?;
    let mut body = vec![];
    field(&mut body, b"MQTT");
    body.extend([4, 0xC2, 0, 60]);
    let id = format!("vigstudio-{}", std::process::id());
    for v in [id.as_str(), "bblp", &l.device.code] {
        field(&mut body, v.as_bytes());
    }
    s.write_all(&packet(0x10, &body))?;
    s.sock.set_read_timeout(Some(Duration::from_millis(250)))?;
    let (mut buf, mut chunk) = (vec![], [0; 16384]);
    let (mut heard, mut pinged) = (Instant::now(), Instant::now());
    while !l.stop.load(Ordering::Relaxed) {
        match s.read(&mut chunk) {
            Ok(0) => bail!("Máy in đã đóng kết nối"),
            Ok(n) => {
                buf.extend(&chunk[..n]);
                heard = Instant::now();
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {}
            Err(e) => return Err(e.into()),
        }
        while let Some((kind, body)) = unpack(&mut buf)? {
            match kind >> 4 {
                2 => {
                    if body.get(1) != Some(&0) {
                        // Retrying a wrong code can lock the account on the printer.
                        l.stop.store(true, Ordering::Relaxed);
                        bail!("Mã truy cập không đúng. Xem lại mã trên màn hình máy in");
                    }
                    if let Some(pin) = lock(&l.seen).clone() {
                        remember(&Device {
                            pin: Some(pin),
                            ..l.device.clone()
                        })?;
                    }
                    let mut sub = vec![0, 1];
                    let topic = format!("device/{}/report", l.device.serial);
                    field(&mut sub, topic.as_bytes());
                    sub.push(0);
                    s.write_all(&packet(0x82, &sub))?;
                }
                9 => {
                    s.write_all(&publish(&l.device.serial, &refresh()))?;
                    let mut st = lock(&l.state);
                    st.status = "online";
                    st.error.clear();
                }
                3 => receive(l, &body),
                _ => {}
            }
        }
        while let Ok(v) = inbox.try_recv() {
            s.write_all(&publish(&l.device.serial, &v))?;
        }
        if pinged.elapsed() > Duration::from_secs(25) {
            s.write_all(&packet(0xC0, &[]))?;
            pinged = Instant::now();
        }
        ensure!(
            heard.elapsed() < Duration::from_secs(75),
            "Máy in không phản hồi"
        );
        s.flush()?;
    }
    let _ = s.write_all(&packet(0xE0, &[]));
    Ok(())
}
fn refresh() -> Value {
    json!({"pushing":{"sequence_id":"0","command":"pushall","version":1,"push_target":1}})
}
fn run(l: Arc<Link>, inbox: Receiver<Value>) {
    let mut wait = 2;
    while !l.stop.load(Ordering::Relaxed) {
        let start = Instant::now();
        let r = session(&l, &inbox);
        let mut s = lock(&l.state);
        s.status = "offline";
        if let Err(e) = r {
            s.error = format!("{e:#}");
        }
        // Commands meant for the lost connection must not fire later.
        while inbox.try_recv().is_ok() {}
        drop(s);
        wait = if start.elapsed().as_secs() > 60 {
            2
        } else {
            (wait * 2).min(30)
        };
        for _ in 0..wait * 4 {
            if l.stop.load(Ordering::Relaxed) {
                return;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let mut s = lock(&l.state);
        s.status = "connecting";
    }
}

// ---- Saved printer. The access code stays in a file only the user can read. ----
fn file() -> Result<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .context("Thiếu thư mục người dùng")?;
    Ok(base.join("vigstudio-lab/printer.json"))
}
fn saved() -> Option<Device> {
    serde_json::from_slice(&std::fs::read(file().ok()?).ok()?).ok()
}
fn remember(d: &Device) -> Result<()> {
    let path = file()?;
    std::fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension("new");
    let _ = std::fs::remove_file(&temp);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?
        .write_all(serde_json::to_string(d)?.as_bytes())?;
    std::fs::rename(temp, path)?;
    Ok(())
}

// ---- Commands for the page ----
#[tauri::command]
pub fn printer_saved() -> Value {
    saved().map_or(
        Value::Null,
        |d| json!({"ip":d.ip,"serial":d.serial,"name":d.name}),
    )
}
#[tauri::command]
pub async fn printer_connect(device: Option<Device>) -> Reply<()> {
    text((|| {
        let old = saved();
        let mut d = match device {
            Some(d) => d,
            None => old.clone().context("Chưa lưu máy in nào")?,
        };
        d.serial = d.serial.trim().to_uppercase();
        d.code = d.code.trim().to_string();
        ensure!(
            (10..=20).contains(&d.serial.len())
                && d.serial.bytes().all(|b| b.is_ascii_alphanumeric()),
            "Số sê-ri gồm khoảng 15 chữ và số, in trên máy hoặc trong Cài đặt → Thiết bị"
        );
        ensure!(
            d.code.len() == 8 && d.code.bytes().all(|b| b.is_ascii_alphanumeric()),
            "Mã truy cập gồm 8 ký tự, xem ở Cài đặt → WLAN trên máy in"
        );
        // Never trust a pin sent by the page. Keep the one stored for this printer.
        d.pin = old.filter(|o| o.serial == d.serial).and_then(|o| o.pin);
        close();
        let (l, inbox) = Link::new(d)?;
        *lock(&LINK) = Some(l.clone());
        std::thread::spawn(move || run(l, inbox));
        Ok(())
    })())
}
fn close() {
    if let Some(l) = lock(&LINK).take() {
        l.stop.store(true, Ordering::Relaxed);
    }
}
#[tauri::command]
pub fn printer_disconnect(forget: bool) -> Reply<()> {
    close();
    if forget {
        text(file()).map(|f| {
            let _ = std::fs::remove_file(f);
        })?;
    }
    Ok(())
}
#[tauri::command]
pub fn printer_state() -> Value {
    let Some(l) = lock(&LINK).clone() else {
        return json!({"status":"none"});
    };
    let s = lock(&l.state);
    json!({"status":s.status,"error":s.error,"locked":s.locked,"print":s.print,"job":s.job,
        "stopped":l.stop.load(Ordering::Relaxed),
        "device":{"ip":l.device.ip,"serial":l.device.serial,"name":l.device.name}})
}
fn command(kind: &str, value: f64, printing: bool) -> Result<Value> {
    let gcode = |s: String| json!({"print":{"sequence_id":"0","command":"gcode_line","param":s}});
    let simple = |s: &str| json!({"print":{"sequence_id":"0","command":s}});
    let idle = || {
        ensure!(!printing, "Máy đang in. Chỉ làm được khi máy rảnh");
        Ok(())
    };
    let within = |lo: f64, hi: f64| {
        ensure!((lo..=hi).contains(&value), "Giá trị ngoài giới hạn an toàn");
        Ok(())
    };
    Ok(match kind {
        "pause" | "resume" | "stop" => simple(kind),
        "refresh" => refresh(),
        "speed" => {
            within(1., 4.)?;
            json!({"print":{"sequence_id":"0","command":"print_speed","param":(value as u8).to_string()}})
        }
        "light" => {
            json!({"system":{"sequence_id":"0","command":"ledctrl","led_node":"chamber_light",
            "led_mode":if value > 0. {"on"} else {"off"},"led_on_time":500,"led_off_time":500,"loop_times":0,"interval_time":0}})
        }
        "nozzle" => {
            within(0., 260.)?;
            gcode(format!("M104 S{value:.0}\n"))
        }
        "bed" => {
            within(0., 80.)?;
            gcode(format!("M140 S{value:.0}\n"))
        }
        "home" => {
            idle()?;
            gcode("G28\n".into())
        }
        "x" | "y" | "z" => {
            idle()?;
            within(-50., 50.)?;
            let feed = if kind == "z" { 600 } else { 3000 };
            let axis = kind.to_uppercase();
            // Keep the firmware's end stops active for the whole move.
            gcode(format!(
                "M211 S\nM211 X1 Y1 Z1\nM1002 push_ref_mode\nG91\nG1 {axis}{value:.1} F{feed}\nM1002 pop_ref_mode\nM211 R\n"
            ))
        }
        "load" => {
            idle()?;
            within(0., 3.)?;
            json!({"print":{"sequence_id":"0","command":"ams_change_filament","ams_id":0,"slot_id":value as u8,"target":value as u8,"curr_temp":220,"tar_temp":220}})
        }
        "unload" => {
            idle()?;
            json!({"print":{"sequence_id":"0","command":"ams_change_filament","ams_id":0,"slot_id":255,"target":255,"curr_temp":220,"tar_temp":220}})
        }
        _ => bail!("Lệnh không hỗ trợ"),
    })
}
#[tauri::command]
pub fn printer_command(kind: String, value: f64) -> Reply<()> {
    text((|| {
        let l = link()?;
        l.send(command(&kind, value, l.printing())?)
    })())
}
/// Listen for printers announcing themselves on this network.
#[tauri::command]
pub async fn printer_scan() -> Reply<Value> {
    text((|| {
        use socket2::{Domain, Protocol, Socket, Type};
        let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
        s.set_reuse_address(true)?;
        s.bind(&SocketAddr::from(([0, 0, 0, 0], 2021)).into())
            .context("Không mở được cổng dò máy in")?;
        let s: UdpSocket = s.into();
        let group = [239, 255, 255, 250].into();
        let _ = s.join_multicast_v4(&group, &[0, 0, 0, 0].into());
        s.set_read_timeout(Some(Duration::from_millis(400)))?;
        let _ = s.send_to(
            b"M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1990\r\nMAN: \"ssdp:discover\"\r\nMX: 3\r\nST: urn:bambulab-com:device:3dprinter:1\r\n\r\n",
            (group, 1990),
        );
        let mut found = serde_json::Map::new();
        let mut buf = [0; 4096];
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(6) {
            let Ok((n, from)) = s.recv_from(&mut buf) else {
                continue;
            };
            if let Some(v) = announced(&String::from_utf8_lossy(&buf[..n]), from.ip()) {
                found.insert(v["serial"].as_str().unwrap_or_default().into(), v);
            }
        }
        Ok(Value::Array(found.into_iter().map(|(_, v)| v).collect()))
    })())
}
fn announced(msg: &str, from: IpAddr) -> Option<Value> {
    let get = |name: &str| {
        msg.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.trim().eq_ignore_ascii_case(name).then(|| v.trim())
        })
    };
    if !msg.contains("urn:bambulab-com:device:3dprinter") {
        return None;
    }
    let model = get("DevModel.bambu.com").unwrap_or_default();
    Some(
        json!({"serial":get("USN")?,"ip":from,"name":get("DevName.bambu.com").unwrap_or("Bambu Lab"),
        "a1":model == "N2S","lan":get("DevConnect.bambu.com") == Some("lan")}),
    )
}

// ---- Camera ----
fn camera(l: Arc<Link>) -> Result<()> {
    let mut s = l.wrap(l.tcp(l.port("CAMERA", 6000))?)?;
    let mut hello = vec![];
    for v in [0x40u32, 0x3000, 0, 0] {
        hello.extend(v.to_le_bytes());
    }
    for v in ["bblp", &l.device.code] {
        let mut b = v.as_bytes().to_vec();
        b.resize(32, 0);
        hello.extend(b);
    }
    s.write_all(&hello)?;
    s.flush()?;
    while !l.stop.load(Ordering::Relaxed) {
        let mut head = [0; 16];
        s.read_exact(&mut head)?;
        let n = u32::from_le_bytes(head[..4].try_into()?) as usize;
        ensure!((4..8 << 20).contains(&n), "Khung hình không hợp lệ");
        let mut jpeg = vec![0; n];
        s.read_exact(&mut jpeg)?;
        let mut st = lock(&l.state);
        if jpeg.starts_with(&[0xFF, 0xD8]) {
            st.frame = Some(jpeg);
        }
        // Stop when the page no longer asks. The printer allows few viewers.
        if st.watched.is_none_or(|t| t.elapsed() > Duration::from_secs(6)) {
            break;
        }
    }
    Ok(())
}
/// Latest camera image, or nothing yet. Asking keeps the camera running.
#[tauri::command]
pub fn printer_frame() -> Reply<Response> {
    let l = text(link())?;
    let mut s = lock(&l.state);
    let start = s
        .watched
        .is_none_or(|t| t.elapsed() > Duration::from_secs(8));
    s.watched = Some(Instant::now());
    let frame = s.frame.take().unwrap_or_default();
    drop(s);
    if start {
        std::thread::spawn(move || {
            let _ = camera(l);
        });
    }
    Ok(Response::new(frame))
}

// ---- File transfer (implicit FTPS) ----
struct Ftp<'a> {
    link: &'a Link,
    s: Tls,
    buf: Vec<u8>,
}
impl<'a> Ftp<'a> {
    fn open(link: &'a Link) -> Result<Self> {
        let s = link.wrap(link.tcp(link.port("FTP", 990))?)?;
        s.sock.set_read_timeout(Some(Duration::from_secs(20)))?;
        let mut f = Ftp {
            link,
            s,
            buf: vec![],
        };
        f.expect(220)?;
        f.ask("USER bblp", 331)?;
        f.ask(&format!("PASS {}", link.device.code), 230)
            .map_err(|_| anyhow::anyhow!("Máy in từ chối mã truy cập khi gửi tệp"))?;
        f.ask("PBSZ 0", 200)?;
        f.ask("PROT P", 200)?;
        f.ask("TYPE I", 200)?;
        Ok(f)
    }
    fn reply(&mut self) -> Result<(u32, String)> {
        loop {
            if let Some(end) = self.buf.iter().position(|&b| b == b'\n') {
                let line: Vec<u8> = self.buf.drain(..=end).collect();
                let line = String::from_utf8_lossy(&line).trim().to_string();
                // Multi-line answers end with "123 text" instead of "123-text".
                if let Some(code) = line.get(..3).and_then(|c| c.parse().ok())
                    && line.as_bytes().get(3) != Some(&b'-')
                {
                    return Ok((code, line));
                }
                continue;
            }
            let mut chunk = [0; 1024];
            let n = self.s.read(&mut chunk)?;
            ensure!(n > 0, "Máy in đóng kết nối gửi tệp");
            self.buf.extend(&chunk[..n]);
        }
    }
    fn expect(&mut self, code: u32) -> Result<String> {
        let (got, line) = self.reply()?;
        ensure!(got == code, "Máy in trả lời: {line}");
        Ok(line)
    }
    fn ask(&mut self, line: &str, code: u32) -> Result<String> {
        self.s.write_all(format!("{line}\r\n").as_bytes())?;
        self.s.flush()?;
        self.expect(code)
    }
    fn store(&mut self, name: &str, data: &[u8]) -> Result<()> {
        let line = self.ask("PASV", 227)?;
        let nums: Vec<u16> = line[line.find('(').context("Trả lời PASV lạ")?..]
            .split(|c: char| !c.is_ascii_digit())
            .filter_map(|v| v.parse().ok())
            .collect();
        ensure!(
            nums.len() == 6 && nums.iter().all(|&n| n < 256),
            "Trả lời PASV lạ"
        );
        // Only the port is used: data goes to the printer itself, nowhere else.
        let tcp = self.link.tcp(nums[4] * 256 + nums[5])?;
        self.s
            .write_all(format!("STOR {name}\r\n").as_bytes())?;
        self.s.flush()?;
        let mut d = self.link.wrap(tcp)?;
        let (code, line) = self.reply()?;
        ensure!(matches!(code, 125 | 150), "Máy in không nhận tệp: {line}");
        for (i, part) in data.chunks(32768).enumerate() {
            ensure!(
                !self.link.stop.load(Ordering::Relaxed),
                "Đã ngắt kết nối"
            );
            d.write_all(part)?;
            let sent = ((i + 1) * 32768).min(data.len());
            self.link.job(
                "upload",
                (sent * 100 / data.len()) as u64,
                "Đang gửi tệp đến máy in",
            );
        }
        d.conn.send_close_notify();
        d.flush()?;
        d.sock.shutdown(std::net::Shutdown::Write)?;
        self.s
            .sock
            .set_read_timeout(Some(Duration::from_secs(90)))?;
        let (code, line) = self.reply()?;
        ensure!(code == 226, "Máy in lưu tệp không thành công: {line}");
        Ok(())
    }
    fn size(&mut self, name: &str) -> Result<usize> {
        let line = self.ask(&format!("SIZE {name}"), 213)?;
        Ok(line[4..].trim().parse()?)
    }
}

#[derive(serde::Deserialize)]
pub struct Order {
    name: String,
    /// AMS slot for each project colour. Empty prints from the spool holder.
    slots: Vec<i32>,
    level: bool,
    flow: bool,
    start: bool,
    image: Vec<u8>,
    edit: Edit,
}
fn plain(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(48)
        .collect();
    let s = s.trim_matches('_').to_string();
    if s.is_empty() { "VigStudio".into() } else { s }
}
fn project(order: &Order, file: &str) -> Value {
    let ams = !order.slots.is_empty();
    let map = if ams { order.slots.clone() } else { vec![-1] };
    let detail: Vec<_> = map
        .iter()
        .map(|&s| {
            if s < 0 {
                json!({"ams_id":255,"slot_id":if ams {255} else {0}})
            } else {
                json!({"ams_id":s / 4,"slot_id":s % 4})
            }
        })
        .collect();
    // A fresh positive id lets the printer tell repeated jobs apart.
    let id = (std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |d| d.as_secs())
        % 2_000_000_000)
        .to_string();
    json!({"print":{"sequence_id":"1","command":"project_file","param":"Metadata/plate_1.gcode",
        "url":format!("file:///sdcard/{file}"),"file":file,"md5":"","subtask_name":file.trim_end_matches(".gcode.3mf"),
        "project_id":id,"profile_id":"0","task_id":id,"subtask_id":id,"bed_type":"textured_plate","timelapse":false,
        "bed_leveling":order.level,"auto_bed_leveling":order.level as u8,"flow_cali":order.flow,"extrude_cali_flag":order.flow as u8,
        "vibration_cali":false,"layer_inspect":false,"use_ams":ams,"ams_mapping":map,"ams_mapping2":detail}})
}
fn deliver(l: &Link, file: &str, data: &[u8], order: &Order) -> Result<()> {
    l.job("upload", 0, "Đang mở kết nối gửi tệp");
    let path = format!("/{file}");
    Ftp::open(l)?.store(&path, data)?;
    l.job("check", 100, "Đang kiểm tra tệp trên thẻ nhớ");
    // Large files can still be settling on the card after the transfer ends.
    let mut size = 0;
    for _ in 0..10 {
        size = Ftp::open(l)
            .and_then(|mut f| f.size(&path))
            .unwrap_or_default();
        if size == data.len() {
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    ensure!(
        size == data.len(),
        "Tệp trên máy in chưa đủ dung lượng. Kiểm tra thẻ nhớ rồi gửi lại"
    );
    if order.start {
        ensure!(!l.printing(), "Máy vừa nhận việc khác. Tệp đã nằm trên thẻ nhớ");
        l.send(project(order, file))?;
        l.job("sent", 100, "Đã gửi lệnh in. Theo dõi máy khi bắt đầu lớp đầu");
    } else {
        l.job("sent", 100, "Đã lưu tệp vào thẻ nhớ của máy in");
    }
    Ok(())
}
#[tauri::command]
pub async fn printer_send(order: Order) -> Reply<String> {
    text((|| {
        let l = link()?;
        ensure!(
            !order.start || !l.printing(),
            "Máy đang bận. Đợi in xong rồi gửi"
        );
        ensure!(
            order.slots.is_empty()
                || order.slots.len() == 4 && order.slots.iter().all(|s| (-1..4).contains(s)),
            "Khe AMS không hợp lệ"
        );
        let (data, file) = bundle(&order)?;
        ensure!(
            !l.busy.swap(true, Ordering::Relaxed),
            "Đang gửi một tệp khác"
        );
        let name = file.clone();
        std::thread::spawn(move || {
            if let Err(e) = deliver(&l, &file, &data, &order) {
                l.job("error", 0, &format!("{e:#}"));
            }
            l.busy.store(false, Ordering::Relaxed);
        });
        Ok(name)
    })())
}
fn bundle(order: &Order) -> Result<(Vec<u8>, String)> {
    with(|j| {
        let p = j.plan.as_ref().context("Cắt lớp trước")?;
        ensure!(
            p.floating.is_empty(),
            "Có vùng bắt đầu in thiếu điểm đỡ. Hãy kiểm tra lại."
        );
        let mut g = vec![];
        crate::a1::write(p, &mut g)?;
        let (grams, _, _) = crate::a1::estimate(p);
        let hash = blood::md5(&g).map(|b| format!("{b:02X}")).concat();
        let (seconds, metres) = crate::a1::usage(p);
        let info = model::JobInfo {
            seconds,
            grams,
            metres,
            support: p.support_mm > 0.,
        };
        let data = model::gcode_package(&g, &hash, &order.image, &order.edit.cfg, &info)?;
        Ok((data, format!("{}.gcode.3mf", plain(&order.name))))
    })
    .map_err(anyhow::Error::msg)
}
/// Hand the plate to Bambu Studio, which owns the Bambu account login. It gets the
/// project (shapes, colours, settings) and slices it again, because it only
/// accepts sliced files that it made itself.
#[tauri::command]
pub async fn open_studio(
    name: String,
    edit: Edit,
    objects: Vec<crate::workspace::Object>,
) -> Reply<()> {
    let path = std::env::temp_dir()
        .join(format!("vigstudio-{}", std::process::id()))
        .join(format!("{}.3mf", plain(&name)));
    with(|j| {
        let (m, cfg) =
            crate::workspace::compose(&j.workspace.now, &objects, edit.cfg, edit.palette)?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        let _ = std::fs::remove_file(&path);
        model::save_mesh(&path, &m, &cfg)
    })?;
    text(
        std::process::Command::new("bambu-studio")
            .arg(&path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|mut c| {
                std::thread::spawn(move || c.wait());
            })
            .context("Không mở được Bambu Studio. Hãy cài Bambu Studio trước"),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn packets() {
        let body = vec![7; 300];
        let whole = packet(0x30, &body);
        assert_eq!(whole[1..3], [0xAC, 2]);
        let mut buf = whole[..200].to_vec();
        assert!(unpack(&mut buf).unwrap().is_none());
        buf.extend(&whole[200..]);
        buf.extend([0xD0, 0]);
        assert_eq!(unpack(&mut buf).unwrap().unwrap(), (0x30, body));
        assert_eq!(unpack(&mut buf).unwrap().unwrap(), (0xD0, vec![]));
        assert!(unpack(&mut buf).unwrap().is_none());
        assert!(unpack(&mut vec![0x30, 255, 255, 255, 255, 1]).is_err());
    }
    #[test]
    fn reports_merge() {
        let mut v = json!({"a":{"b":1,"c":2},"t":[1,2]});
        merge(&mut v, json!({"a":{"b":3},"t":[4]}));
        assert_eq!(v, json!({"a":{"b":3,"c":2},"t":[4]}));
    }
    #[test]
    fn commands_stay_in_bounds() {
        assert!(command("nozzle", 400., false).is_err() && command("bed", 120., false).is_err());
        assert!(command("nozzle", f64::NAN, false).is_err());
        for k in ["home", "x", "load", "unload"] {
            assert!(command(k, 1., true).is_err() && command(k, 1., false).is_ok());
        }
        assert!(command("z", 80., false).is_err() && command("reboot", 0., false).is_err());
        assert!(command("stop", 0., true).is_ok());
    }
    #[test]
    fn md5_vectors() {
        let hex = |s: &str| {
            blood::md5(s.as_bytes())
                .map(|b| format!("{b:02x}"))
                .concat()
        };
        assert_eq!(hex(""), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex("abc"), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex(&"1234567890".repeat(8)),
            "57edf4a22be3c955ac49da2e2107b67a"
        );
        assert_eq!(hex(&"a".repeat(56)), "3b0c8ac703f828b04c6c197006d17218");
    }
    #[test]
    fn discovery() {
        let m = "NOTIFY * HTTP/1.1\r\nNT: urn:bambulab-com:device:3dprinter:1\r\nUSN: 03900A000000001\r\nDevModel.bambu.com: N2S\r\nDevName.bambu.com: A1 nha\r\nDevConnect.bambu.com: lan\r\n";
        let v = announced(m, [10, 0, 0, 5].into()).unwrap();
        assert_eq!(v["serial"], "03900A000000001");
        assert_eq!((&v["a1"], &v["lan"]), (&json!(true), &json!(true)));
        assert!(announced("NOTIFY * HTTP/1.1\r\nUSN: x\r\n", [10, 0, 0, 5].into()).is_none());
        assert_eq!(plain("Bàn PEI / 1.3mf"), "B_n_PEI___1_3mf");
    }
}
