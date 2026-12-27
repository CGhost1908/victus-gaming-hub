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
    /// How the app got onto this laptop.
    pub setup: String,
    pub windows: String,
    pub model: String,
    pub board: String,
    pub bios: String,
    pub cpu: String,
    pub gpu: String,
    /// State of the PawnIO driver.
    pub pawnio: String,
    /// What the fans accept and the chosen settings.
    pub fans: String,
    pub settings: String,
    pub omen_hub: bool,
    /// What the app could read or control, by name.
    pub works: Vec<(&'static str, bool)>,
}

fn or_unknown(text: &str) -> &str {
    let text = text.trim();
    if text.is_empty() { "unknown" } else { text }
}

fn yes_no(yes: bool) -> &'static str {
    if yes { "yes" } else { "no" }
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
             - App: {}\n- Installed with: {}\n- Windows: {}\n- Model: {}\n- Board: {}\n- BIOS: {}\n- CPU: {}\n- GPU: {}\n- PawnIO: {}\n- Fan control: {}\n\
             - Settings: {}\n- OMEN Gaming Hub installed: {}\n",
            or_unknown(&self.version),
            or_unknown(&self.setup),
            or_unknown(&self.windows),
            or_unknown(&self.model),
            or_unknown(&self.board),
            or_unknown(&self.bios),
            or_unknown(&self.cpu),
            or_unknown(&self.gpu),
            or_unknown(&self.pawnio),
            or_unknown(&self.fans),
            or_unknown(&self.settings),
            yes_no(self.omen_hub),
        );
        for (name, found) in &self.works {
            body.push_str(&format!("- {name}: {}\n", yes_no(*found)));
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

    /// The last line must survive the limit on a laptop with long names.
    #[test]
    fn a_full_report_fits() {
        let url = Device {
            version: "0.3.3".into(),
            setup: "winget or --install and install script".into(),
            windows: "25H2, build 26200".into(),
            model: "Victus by HP Gaming Laptop 16-r0xxx".into(),
            board: "8BBE".into(),
            bios: "F.27".into(),
            cpu: "AMD Ryzen 5 5600H with Radeon Graphics         ".into(),
            gpu: "NVIDIA GeForce RTX 3050 Laptop GPU".into(),
            pawnio: "installed, failed: Intel module C00000BB; AMD value FFFFFFFF".into(),
            fans: "levels up to 55, now 3400 / 3100 RPM".into(),
            settings: "mode performance, fans curve".into(),
            omen_hub: true,
            works: [
                "CPU temperature (PawnIO)",
                "Fan speed",
                "GPU readings",
                "Keyboard colour",
                "Keyboard light on/off",
                "Graphics mode",
            ]
            .map(|name| (name, true))
            .to_vec(),
        }
        .url();
        assert!(url.contains("Installed%20with%3A%20winget"));
        assert!(
            url.ends_with("Graphics%20mode%3A%20yes%0A"),
            "{}",
            url.len()
        );
    }

    #[test]
    fn missing_values_say_unknown_and_nothing_breaks_the_query() {
        let url = Device {
            model: "a&b=#c".into(),
            pawnio: "installed, failed: module C00000BB".into(),
            ..Device::default()
        }
        .url();
        assert!(url.contains("a%26b%3D%23c"));
        assert!(url.contains("Board%3A%20unknown"));
        assert!(url.contains("PawnIO%3A%20installed%2C%20failed%3A%20module%20C00000BB"));
    }
}
