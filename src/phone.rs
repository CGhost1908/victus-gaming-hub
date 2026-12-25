//! Serves the phone page on the local network while phone access is on.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use victushub::config::{Config, fan_key, mode_key};
use victushub::web::{Access, Key, PORT, Route, is_local, json_number, json_text, route};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::bios::Bios;
use crate::monitor::Monitor;
use crate::readings::Snapshot;
use crate::view::logo_png;

/// Posted to the main window with an index into `web::ORDERS`.
pub const WM_PHONE: u32 = WM_APP + 11;

const PAGE: &str = include_str!("../assets/phone.html");
const ICON: &[u8] = include_bytes!("../assets/phone_icon.png");
const PERIOD: Duration = Duration::from_secs(2);
/// Without a phone asking for this long the sensors are left alone.
const IDLE: Duration = Duration::from_secs(10);
const MAX_CLIENTS: usize = 8;
const MAX_HEAD: usize = 4096;
const CLIENT_TIME: Duration = Duration::from_secs(3);

struct Live {
    config: Config,
    message: String,
    /// Last time a phone asked for the state.
    asked: Option<Instant>,
    snapshot: Option<Snapshot>,
}

struct Shared {
    key: Key,
    window: isize,
    stop: AtomicBool,
    clients: AtomicUsize,
    live: Mutex<Live>,
}

impl Shared {
    fn live(&self) -> MutexGuard<'_, Live> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }
}

/// Dropping it closes the port.
pub struct Phone {
    shared: Arc<Shared>,
    sampler: thread::Thread,
    server: Option<JoinHandle<()>>,
}

pub fn new_key() -> windows::core::Result<Key> {
    let mut key = Key::default();
    // SAFETY: the buffer is a local slice; this flag needs no algorithm handle.
    unsafe { BCryptGenRandom(None, &mut key, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok()? };
    Ok(key)
}

/// This computer's address towards the router. Connecting a UDP socket only
/// picks the network adapter, it sends nothing.
pub fn access() -> Access {
    let address = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))
        .and_then(|socket| socket.connect(("192.0.2.1", 9)).map(|()| socket))
        .and_then(|socket| socket.local_addr());
    match address {
        Ok(address) if is_local(address.ip()) => {
            Access::Ready(format!("http://{}:{PORT}/", address.ip()))
        }
        _ => Access::NoNetwork,
    }
}

impl Phone {
    pub fn start(window: HWND, key: Key, config: Config) -> std::io::Result<Phone> {
        let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, PORT))?;
        let shared = Arc::new(Shared {
            key,
            window: window.0 as isize,
            stop: AtomicBool::new(false),
            clients: AtomicUsize::new(0),
            live: Mutex::new(Live {
                config,
                message: String::new(),
                asked: None,
                snapshot: None,
            }),
        });
        let for_sampler = Arc::clone(&shared);
        let sampler = thread::spawn(move || sample(&for_sampler)).thread().clone();
        let (for_server, wake) = (Arc::clone(&shared), sampler.clone());
        let server = thread::spawn(move || serve(&listener, &for_server, &wake));
        Ok(Phone {
            shared,
            sampler,
            server: Some(server),
        })
    }

    pub fn key(&self) -> Key {
        self.shared.key
    }

    pub fn publish(&self, config: Config, message: &str) {
        let mut live = self.shared.live();
        live.config = config;
        if live.message != message {
            live.message = message.into();
        }
    }
}

impl Drop for Phone {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        self.sampler.unpark();
        // Wakes the server from waiting for a phone; then the port is free.
        let woken = TcpStream::connect((Ipv4Addr::LOCALHOST, PORT)).is_ok();
        if let Some(server) = self.server.take().filter(|_| woken) {
            let _ = server.join();
        }
    }
}

/// Reads the sensors while a phone is watching, on its own thread.
fn sample(shared: &Shared) {
    let mut source: Option<(Bios, Monitor)> = None;
    while !shared.stopped() {
        let watched = shared.live().asked.is_some_and(|at| at.elapsed() < IDLE);
        if !watched {
            source = None;
            shared.live().snapshot = None;
            thread::park();
            continue;
        }
        if source.is_none() {
            source = Bios::connect().ok().map(|bios| {
                let monitor = Monitor::new(&bios);
                (bios, monitor)
            });
        }
        if let Some((bios, monitor)) = &mut source {
            monitor.sample(bios);
            shared.live().snapshot = Some(monitor.snapshot());
        }
        thread::park_timeout(PERIOD);
    }
}

fn serve(listener: &TcpListener, shared: &Arc<Shared>, sampler: &thread::Thread) {
    loop {
        let client = listener.accept();
        if shared.stopped() {
            return;
        }
        let Ok((stream, peer)) = client else {
            thread::sleep(Duration::from_millis(200));
            continue;
        };
        if !is_local(peer.ip()) || shared.clients.load(Ordering::Relaxed) >= MAX_CLIENTS {
            continue;
        }
        shared.clients.fetch_add(1, Ordering::Relaxed);
        let (shared, sampler) = (Arc::clone(shared), sampler.clone());
        thread::spawn(move || {
            // A phone that went away needs no answer.
            let _ = answer(stream, &shared, &sampler);
            shared.clients.fetch_sub(1, Ordering::Relaxed);
        });
    }
}

/// The request line and headers; an error if they are too long or too slow.
fn read_head(stream: &mut TcpStream) -> std::io::Result<String> {
    let start = Instant::now();
    let mut head = Vec::new();
    let mut part = [0; 1024];
    while !head.windows(4).any(|end| end == b"\r\n\r\n") {
        let count = stream.read(&mut part)?;
        if count == 0 || head.len() + count > MAX_HEAD || start.elapsed() > CLIENT_TIME {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        head.extend_from_slice(&part[..count]);
    }
    Ok(String::from_utf8_lossy(&head).into_owned())
}

fn answer(mut stream: TcpStream, shared: &Shared, sampler: &thread::Thread) -> std::io::Result<()> {
    stream.set_read_timeout(Some(CLIENT_TIME))?;
    stream.set_write_timeout(Some(CLIENT_TIME))?;
    let head = read_head(&mut stream)?;
    let state;
    let (status, kind, body): (&str, &str, &[u8]) = match route(&head, shared.key) {
        // Switched off while this request was on its way.
        _ if shared.stopped() => ("403 Forbidden", "text/plain", b""),
        Route::Page => ("200 OK", "text/html; charset=utf-8", PAGE.as_bytes()),
        Route::Icon => ("200 OK", "image/png", ICON),
        Route::Logo(theme) => ("200 OK", "image/png", logo_png(theme)),
        Route::State => {
            let mut live = shared.live();
            live.asked = Some(Instant::now());
            if live.snapshot.is_none() {
                sampler.unpark();
            }
            state = state_json(&live);
            ("200 OK", "application/json", state.as_bytes())
        }
        // Checked here, not only by hiding the buttons on the page.
        Route::Change(_) if !shared.live().config.phone.control => {
            ("403 Forbidden", "text/plain", b"")
        }
        Route::Change(order) => {
            let window = HWND(shared.window as *mut _);
            // SAFETY: posting to a window that is gone only fails.
            let sent = unsafe { PostMessageW(Some(window), WM_PHONE, WPARAM(order), LPARAM(0)) };
            let status = if sent.is_ok() {
                "202 Accepted"
            } else {
                "503 Service Unavailable"
            };
            (status, "text/plain", b"")
        }
        Route::Denied => ("403 Forbidden", "text/plain", b""),
        Route::NotFound => ("404 Not Found", "text/plain", b""),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\n\
         X-Content-Type-Options: nosniff\r\n\
         Content-Security-Policy: default-src 'none'; style-src 'unsafe-inline'; \
         script-src 'unsafe-inline'; connect-src 'self'; img-src 'self'; \
         base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\
         Connection: close\r\n\r\n",
        body.len(),
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)
}

fn state_json(live: &Live) -> String {
    let config = live.config;
    let mode = config
        .mode
        .map_or_else(|| "null".into(), |mode| json_text(mode_key(mode)));
    let mut text = format!(
        "{{\"mode\":{mode},\"fan\":{},\"theme\":{},\"accent\":\"#{:06x}\",\"message\":{},\"parts\":{},\"hide\":{},\"control\":{}",
        json_text(fan_key(config.fan)),
        json_text(config.theme.key()),
        config.theme.colors().0,
        json_text(&live.message),
        json_text(&config.phone.parts_text()),
        config.phone.hide,
        config.phone.control,
    );
    if let Some(Snapshot { readings, info, .. }) = &live.snapshot {
        let cpu = &readings.cpu;
        text.push_str(&format!(
            ",\"model\":{},\"cpu\":{{\"temp\":{},\"load\":{},\"watts\":{},\"mhz\":{}}}",
            json_text(&info.model),
            json_number(cpu.package.or(readings.sensor)),
            readings.cpu_load,
            json_number(cpu.watts.filter(|watts| watts.is_finite())),
            json_number(cpu.clock_mhz),
        ));
        if let Some(gpu) = readings.gpu {
            text.push_str(&format!(
                ",\"gpu\":{{\"temp\":{},\"load\":{},\"watts\":{},\"mhz\":{}}}",
                gpu.temp,
                gpu.load,
                json_number(gpu.watts.filter(|watts| watts.is_finite())),
                json_number(gpu.clock_mhz),
            ));
        }
        if let Some((cpu, gpu)) = readings.rpm {
            text.push_str(&format!(",\"rpm\":[{cpu},{gpu}]"));
        }
        if let Some((down, up)) = readings.network {
            text.push_str(&format!(",\"network\":[{down},{up}]"));
        }
        text.push_str(&format!(
            ",\"memory\":[{},{}],\"battery\":{},\"ac\":{}",
            readings.memory.0,
            readings.memory.1,
            json_number(readings.power.percent),
            readings.power.on_ac,
        ));
    }
    text.push('}');
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The status line for `request`, sent over a real socket.
    fn status(control: bool, request: &str) -> String {
        let mut config = Config::default();
        config.phone.control = control;
        let shared = Shared {
            key: Key::default(),
            window: 0,
            stop: AtomicBool::new(false),
            clients: AtomicUsize::new(0),
            live: Mutex::new(Live {
                config,
                message: String::new(),
                asked: None,
                snapshot: None,
            }),
        };
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let mut phone = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let key = victushub::web::key_text(shared.key);
        write!(phone, "{request} HTTP/1.1\r\nX-Key: {key}\r\n\r\n").unwrap();
        answer(listener.accept().unwrap().0, &shared, &thread::current()).unwrap();
        let mut reply = String::new();
        phone.read_to_string(&mut reply).unwrap();
        reply.lines().next().unwrap().to_owned()
    }

    #[test]
    fn watching_only_refuses_changes() {
        for change in ["POST /mode/eco", "POST /fan/max"] {
            assert_eq!(status(true, change), "HTTP/1.1 202 Accepted");
            assert_eq!(status(false, change), "HTTP/1.1 403 Forbidden");
        }
        assert_eq!(status(false, "GET /state"), "HTTP/1.1 200 OK");
    }
}
