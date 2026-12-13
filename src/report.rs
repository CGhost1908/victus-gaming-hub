//! The device report behind "Send feedback": a GitHub issue filled in with what
//! the app found on this laptop. The app itself sends nothing; the browser
//! shows the text and the user decides whether to submit it.

const ISSUES: &str = "https://github.com/CGhost1908/victus-gaming-hub/issues/new";
/// Longer addresses are refused by some browsers and by .url files.
const LIMIT: usize = 2000;

/// What is known about the laptop. No serial numbers and no user names.
#[derive(Default)]
pub struct Device {
    pub version: String,
    pub model: String,
    pub board: String,
    pub bios: String,
    pub cpu: String,
    pub gpu: String,
    /// What the app could read or control, by name.
    pub works: Vec<(&'static str, bool)>,
}

fn or_unknown(text: &str) -> &str {
    let text = text.trim();
    if text.is_empty() { "unknown" } else { text }
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|byte| {
            if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                char::from(byte).to_string()
            } else {
                format!("%{byte:02X}")
            }
        })
        .collect()
}

impl Device {
    fn body(&self) -> String {
        let mut body = format!(
            "**What works, what does not?**\n\n\n\n\
             ---\nFilled in by the app:\n\n\
             - App: {}\n- Model: {}\n- Board: {}\n- BIOS: {}\n- CPU: {}\n- GPU: {}\n",
            or_unknown(&self.version),
            or_unknown(&self.model),
            or_unknown(&self.board),
            or_unknown(&self.bios),
            or_unknown(&self.cpu),
            or_unknown(&self.gpu),
        );
        for (name, found) in &self.works {
            let answer = if *found { "yes" } else { "no" };
            body.push_str(&format!("- {name}: {answer}\n"));
        }
        body
    }

    /// Address of a new issue with the report filled in.
    pub fn url(&self) -> String {
        let title = format!(
            "[Device] {} {}",
            or_unknown(&self.board),
            or_unknown(&self.model)
        );
        let mut url = format!("{ISSUES}?title={}&body=", encode(&title));
        for part in self.body().split_inclusive('\n') {
            let next = encode(part);
            if url.len() + next.len() > LIMIT {
                break;
            }
            url.push_str(&next);
        }
        url
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_names_the_board_and_stays_short() {
        let device = Device {
            board: "8BBE".into(),
            model: "Victus 16".into(),
            cpu: "x".repeat(3000),
            works: vec![("Fan speed", true)],
            ..Device::default()
        };
        let url = device.url();
        assert!(url.contains("title=%5BDevice%5D%208BBE%20Victus%2016"));
        assert!(url.len() <= LIMIT);
    }

    #[test]
    fn missing_values_say_unknown_and_nothing_breaks_the_query() {
        let url = Device {
            model: "a&b=#c".into(),
            ..Device::default()
        }
        .url();
        assert!(url.contains("a%26b%3D%23c"));
        assert!(url.contains("Board%3A%20unknown"));
    }
}
