//! What the phone page may ask for, and who may ask it. No sockets here.

use std::net::IpAddr;

use crate::config::{FanControl, Theme};
use crate::protocol::Mode;

pub const PORT: u16 = 8722;

/// Everything a phone can change; nothing else is reachable from the network.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    Mode(Mode),
    Fan(FanControl),
}

pub const ORDERS: [(&str, Order); 5] = [
    ("/mode/eco", Order::Mode(Mode::Eco)),
    ("/mode/balanced", Order::Mode(Mode::Balanced)),
    ("/mode/performance", Order::Mode(Mode::Performance)),
    ("/fan/auto", Order::Fan(FanControl::Auto)),
    ("/fan/max", Order::Fan(FanControl::Max)),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Route {
    /// The page itself, which holds nothing private.
    Page,
    Icon,
    Logo(Theme),
    State,
    /// Index into `ORDERS`.
    Change(usize),
    Denied,
    NotFound,
}

/// The state of phone access, as its screen shows it.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum Access {
    #[default]
    Off,
    /// The port could not be opened.
    Failed,
    NoNetwork,
    /// Address of the page, without the key.
    Ready(String),
}

/// 128 random bits a phone gets from the QR code.
pub type Key = [u8; 16];

pub fn key_text(key: Key) -> String {
    key.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn parse_key(text: &str) -> Option<Key> {
    if text.len() != 32 || !text.is_ascii() {
        return None;
    }
    let mut key = Key::default();
    for (i, byte) in key.iter_mut().enumerate() {
        *byte = u8::from_str_radix(text.get(i * 2..i * 2 + 2)?, 16).ok()?;
    }
    Some(key)
}

/// Takes equally long wherever the first difference is.
fn same_key(a: Key, b: Key) -> bool {
    a.iter().zip(b).fold(0, |diff, (x, y)| diff | (x ^ y)) == 0
}

/// Only the home network: a forwarded port must not open this to the internet.
pub fn is_local(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        IpAddr::V6(_) => false,
    }
}

/// Decides on the head of an HTTP request (request line and headers). The key
/// comes in its own header, which other web pages cannot send here.
pub fn route(head: &str, key: Key) -> Route {
    let mut lines = head.lines();
    let mut request = lines.next().unwrap_or_default().split(' ');
    let (Some(method), Some(path)) = (request.next(), request.next()) else {
        return Route::NotFound;
    };
    let wanted = match (method, path) {
        ("GET", "/") => return Route::Page,
        ("GET", "/icon.png") => return Route::Icon,
        ("GET", _) if path.starts_with("/logo/") => {
            let theme = Theme::ALL
                .into_iter()
                .find(|theme| path == format!("/logo/{}.png", theme.key()));
            return theme.map_or(Route::NotFound, Route::Logo);
        }
        ("GET", "/state") => Route::State,
        ("POST", _) => match ORDERS.iter().position(|(name, _)| *name == path) {
            Some(order) => Route::Change(order),
            None => return Route::NotFound,
        },
        _ => return Route::NotFound,
    };
    let given = lines
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.eq_ignore_ascii_case("x-key"))
        .and_then(|(_, value)| parse_key(value.trim()));
    if given.is_some_and(|given| same_key(given, key)) {
        wanted
    } else {
        Route::Denied
    }
}

/// A JSON string with its quotes.
pub fn json_text(text: &str) -> String {
    let mut out = String::from('"');
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A JSON number, or null without a value.
pub fn json_number(value: Option<impl std::fmt::Display>) -> String {
    value.map_or_else(|| "null".into(), |value| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: Key = [7; 16];

    fn ask(line: &str, key: &str) -> Route {
        route(
            &format!("{line} HTTP/1.1\r\nHost: x\r\nX-Key: {key}\r\n"),
            KEY,
        )
    }

    #[test]
    fn a_key_survives_the_config_file() {
        let key = std::array::from_fn(|i| i as u8 * 17);
        assert_eq!(parse_key(&key_text(key)), Some(key));
        for broken in ["", "12", &"g".repeat(32), &"é".repeat(16)] {
            assert_eq!(parse_key(broken), None);
        }
    }

    #[test]
    fn state_and_changes_need_the_right_key() {
        let right = key_text(KEY);
        let wrong = key_text([8; 16]);
        assert_eq!(ask("GET /state", &right), Route::State);
        assert_eq!(ask("POST /fan/max", &right), Route::Change(4));
        for line in ["GET /state", "POST /fan/max", "POST /mode/eco"] {
            assert_eq!(ask(line, &wrong), Route::Denied);
            assert_eq!(ask(line, ""), Route::Denied);
            assert_eq!(route(&format!("{line} HTTP/1.1\r\n"), KEY), Route::Denied);
        }
    }

    #[test]
    fn only_listed_changes_exist_and_only_by_post() {
        let key = key_text(KEY);
        for line in [
            "GET /fan/max",
            "POST /fan/manual",
            "POST /",
            "GET /../x",
            "",
        ] {
            assert_eq!(ask(line, &key), Route::NotFound, "{line}");
        }
        assert_eq!(route("", KEY), Route::NotFound);
        assert_eq!(route("GET / HTTP/1.1", KEY), Route::Page);
        assert_eq!(ask("GET /logo/fire.png", ""), Route::Logo(Theme::Fire));
        assert_eq!(ask("GET /logo/../state", &key), Route::NotFound);
    }

    #[test]
    fn the_internet_is_kept_out() {
        let local = |text: &str| is_local(text.parse().unwrap());
        assert!(local("192.168.1.20") && local("10.0.0.2") && local("127.0.0.1"));
        assert!(!local("8.8.8.8") && !local("172.32.0.1") && !local("2001:db8::1"));
    }

    #[test]
    fn json_text_is_escaped() {
        assert_eq!(json_text("a\"b\\c\n°"), "\"a\\\"b\\\\c\\u000a°\"");
        assert_eq!(json_number(Some(5)), "5");
        assert_eq!(json_number(None::<u32>), "null");
    }
}
