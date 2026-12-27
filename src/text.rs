//! Every visible text, in one place.

macro_rules! texts {
    ($($name:ident: $text:literal;)*) => {
        #[derive(Clone, Copy, Debug)]
        pub enum Text {
            $($name,)*
        }

        impl Text {
            pub fn get(self) -> &'static str {
                match self {
                    $(Text::$name => $text,)*
                }
            }
        }
    };
}

/// Replaces each `{}` in turn with the next value.
pub fn fill(template: &str, values: &[&str]) -> String {
    let mut parts = template.split("{}");
    let mut out = parts.next().unwrap_or_default().to_string();
    for (i, part) in parts.enumerate() {
        out.push_str(values.get(i).copied().unwrap_or_default());
        out.push_str(part);
    }
    out
}

texts! {
    // Screens
    Panel: "Dashboard";
    Hardware: "Hardware";
    Performance: "Performance";
    KeyboardLight: "Keyboard light";
    System: "System";
    Phone: "Phone";
    Settings: "Settings";
    // Modes and fans
    Eco: "Eco";
    Balanced: "Balanced";
    NoMode: "No mode selected";
    Auto: "Auto";
    Max: "Max";
    Curve: "Curve";
    Manual: "Manual";
    FanIsAuto: "Fans: auto";
    FanIsBios: "Fans: auto, BIOS takes over within 2 minutes";
    FanIsMax: "Fans: max";
    FanIsCurve: "Fans: custom curve";
    FanIsManual: "Fans: manual";
    NoFanLevels: "This laptop only lets apps choose Auto or Max for the fans";
    CpuFan: "CPU fan";
    GpuFan: "GPU fan";
    BothFans: "Both fans";
    FanTarget: "{}: {} RPM target";
    // Messages
    ErrorPrefix: "Error: {}";
    NoPawnIo: "PawnIO driver not found, so the chassis sensor is used for CPU temperature";
    SaveFailed: "Could not save settings: {}";
    ThemeChanged: "Theme: {}";
    GraphicsSaved: "Graphics mode saved; it applies after a restart";
    GraphicsConfirm: "Change the graphics mode? It takes effect after you restart the computer.";
    LightOn: "Keyboard light: on";
    LightOff: "Keyboard light: off";
    ColorChanged: "Keyboard colour changed";
    WinKeyFailed: "Could not lock the Windows key";
    SwitchOn: "{}: on";
    SwitchOff: "{}: off";
    ToBattery: "Running on battery";
    ToCharger: "Charger connected";
    // Tray
    OpenHub: "Open app";
    MaxFan: "Max fan";
    TipMax: " + max fan";
    TipCurve: " + fan curve";
    TipManual: " + manual fan";
    // Panel
    Processor: "PROCESSOR";
    GraphicsCard: "GRAPHICS";
    Load: "Load";
    Power: "Power";
    Clock: "Clock";
    Memory: "MEMORY";
    CleanMemory: "Clean";
    MemoryFreed: "{} freed";
    Fans: "FANS";
    Network: "NETWORK";
    BatteryTitle: "BATTERY";
    Total: "Total";
    Download: "Download";
    Upload: "Upload";
    State: "State";
    PluggedIn: "Plugged in";
    OnBattery: "On battery";
    Quick: "QUICK SETTINGS";
    ChassisSensor: "Chassis sensor";
    DiskUsed: "Disk C: used";
    GraphicsMode: "Graphics mode";
    Hybrid: "Hybrid";
    Discrete: "Discrete (NVIDIA)";
    Other: "Other";
    CoreTemps: "CORE TEMPERATURES";
    GetPawnIo: "Get PawnIO for CPU temperature";
    PawnIoNote: "The processor's own readings need the PawnIO driver.";
    PawnIoAfter: "The readings appear a few seconds after it is installed.";
    PawnIoFailed: "PawnIO could not read this processor. Settings > Send feedback tells us why";
    NoCores: "Core temperatures are not available";
    CoresIntelOnly: "Core temperatures are read on Intel processors only";
    // Performance
    ModeTitle: "PERFORMANCE MODE";
    FanTitle: "FAN CONTROL";
    PerFan: "Per-fan control →";
    CurveTitle: "FAN CURVE (RPM / °C)";
    Now: "now {}°";
    Chassis: "Chassis";
    FanLimit: "Fan limit";
    // Hardware
    OfMax: "{}% of max";
    Limit: "max {}";
    FreeGb: "{} GB free";
    TotalGb: "{} GB total";
    PluggedShort: "plugged in";
    BatteryShort: "on battery";
    Adapter: "ADAPTER";
    Connected: "Connected";
    Missing: "None";
    LoadShort: "load {}%";
    ManualTarget: "{} manual target";
    // Keyboard
    KeyboardTitle: "KEYBOARD";
    ColorTitle: "COLOUR";
    ColorUnreadable: "Could not read the colour table";
    // System
    GraphicsModeTitle: "GRAPHICS MODE";
    NoGraphics: "Graphics mode could not be read.";
    Charge: "Charge";
    Health: "Health";
    Capacity: "Capacity";
    AdapterRow: "Adapter";
    Charging: "Charging · {} W";
    Discharging: "On battery · {} W";
    SystemInfo: "SYSTEM INFORMATION";
    Model: "Model";
    CpuRow: "Processor";
    GpuRow: "Graphics card";
    MemoryRow: "Memory";
    SystemDisk: "System disk";
    DiskValue: "{} GB free / {} GB";
    AdapterOk: "Enough power";
    AdapterLow: "Adapter too weak";
    AdapterBattery: "On battery";
    AdapterFault: "Adapter fault";
    Unknown: "Unknown";
    // Settings
    ThemeTitle: "THEME";
    WelcomeQuestion: "Which performance mode should your laptop use?";
    EcoNote: "Quieter and cooler, longer on battery";
    BalancedNote: "Everyday use and most games";
    PerformanceNote: "Full power, louder fans";
    Feedback: "Send feedback";
    FeedbackNote: "Opens a GitHub issue with your laptop's details filled in. You see it before sending; the app sends nothing.";
    FeedbackOpened: "Report opened in your browser";
    LogoCredit: "Logo design credit: u/realdro_ and u/AceSepacio95 on Reddit";
    ThemeBlue: "Ice blue";
    ThemeFire: "Fire";
    ThemeNeon: "Neon";
    ThemeGreen: "Venom green";
    Behaviour: "BEHAVIOUR";
    Autostart: "Start with Windows";
    OverlaySwitch: "In-game overlay (Alt + X)";
    HudSwitch: "FPS and temperature bar (Alt + C)";
    Hud: "Performance bar";
    Rainbow: "Rainbow lighting";
    Preview: "PREVIEW";
    BarItems: "SHOW";
    BarSize: "SIZE";
    BarOpacity: "BACKGROUND OPACITY";
    BackgroundTitle: "BACKGROUND";
    BorderTitle: "BORDER";
    SideTitle: "SIDE";
    SidePanel: "Side panel";
    ShowBar: "Show (Alt + C)";
    ShowPanel: "Show (Alt + X)";
    MoveHint: "Click the screen to move it";
    LeftSide: "Left";
    RightSide: "Right";
    Gauges: "Gauges";
    Stats: "Stats";
    Modes: "Modes";
    FanRow: "Fans";
    QuickRow: "Quick";
    BorderNone: "None";
    BorderLine: "Line";
    BorderFrame: "Frame";
    BorderAccent: "Accent";
    HudFps: "FPS";
    HudCpu: "CPU";
    HudGpu: "GPU";
    HudRam: "RAM";
    HudFan: "Fan";
    Small: "Small";
    Normal: "Normal";
    Large: "Large";
    TraySwitch: "Show tray icon";
    Overlay: "Overlay";
    HybridNote: "Intel drives the screen, NVIDIA joins in games. Longer battery life.";
    DiscreteNote: "NVIDIA drives the screen directly. More FPS, less delay, more power.";
    RestartNote: "Switching needs a restart";
    OmenKeyTitle: "OMEN KEY";
    OmenOther: "Open OMEN Gaming Hub";
    OmenOpen: "Open this app";
    OmenCycle: "Switch mode";
    OmenNothing: "Do nothing";
    OmenKeyNote: "What the OMEN key does while this app runs.";
    OmenKeyOurs: "OMEN Gaming Hub gives up this key while this app runs, except while its own window is open.";
    WinKeyLock: "Windows key lock";
    PowerSync: "Sync Windows power mode";
    BatteryEco: "Eco on battery";
    BatteryLight: "Keyboard light off on battery";
    AutoFansSwitch: "App-controlled auto fans";
    OmenHubOffer: "Make Victus Gaming Hub your default? The OMEN key will open it instead of OMEN Gaming Hub.";
    OmenHubAccept: "Set as default";
    OmenHubDecline: "No thanks";
    OmenBoxTitle: "OMEN GAMING HUB";
    BlockOmenHubSwitch: "Block OMEN Gaming Hub";
    OmenBlockNote: "Keeps it and its background programs closed.";
    OmenRemoveNote: "Remove it so nothing else sets the fans.";
    OmenRemove: "Remove OMEN Gaming Hub";
    OmenRemoveConfirm: "Click again to remove";
    OmenRemoving: "Removing...";
    OmenRemoved: "OMEN Gaming Hub was removed. The Microsoft Store has it if you want it back.";
    OmenRemoveFailed: "Windows could not remove OMEN Gaming Hub. Try Windows Settings > Apps.";
    OmenKeyBlocked: "OMEN Gaming Hub is blocked, so this key cannot open it.";
    // Phone
    PhoneTitle: "PHONE ACCESS";
    PhoneCodeTitle: "QR CODE";
    PhoneSwitch: "Show this laptop on a phone";
    PhoneControl: "Let the phone change the mode and fans";
    PhoneHideTitle: "HIDE BUTTONS IN DISPLAY MODE";
    PhoneHideShort: "After 5 s";
    PhoneHideLong: "After 15 s";
    PhoneHideNever: "Never";
    PhoneHideNote: "Tapping the phone's screen brings them back.";
    PartClock: "Clock";
    PartGraphs: "Graphs";
    PartFans: "Fans";
    PartMemory: "Memory";
    PartNetwork: "Network";
    PartBattery: "Battery";
    PhoneOn: "Phone access: on";
    PhoneNowOff: "Phone access: off";
    PhoneOff: "Turn on phone access to see the code";
    PhoneFailed: "Port 8722 is used by another program";
    PhoneNoNetwork: "Connect this laptop to your network first";
    PhoneStepWifi: "1. Connect the phone to the same Wi-Fi as this laptop.";
    PhoneStepScan: "2. Scan the code with the phone's camera and open the link.";
    PhoneStepSave: "3. Add the page to the home screen to keep it.";
    PhoneCan: "The page shows live readings. If allowed, it sets the mode, and the fans to Auto or Max.";
    PhoneRunning: "It works while this app runs, also from the tray.";
    PhonePrivate: "Anyone with this code can use the page, so do not share it.";
    PhoneRevoke: "Turning access off locks every phone out; turning it on makes a new code.";
    PhoneTrusted: "The connection is not encrypted. Use it only on a network you trust.";
    Hotkeys: "HOTKEYS";
    MaxFanToggle: "Toggle max fan";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_placeholders_in_order() {
        assert_eq!(fill("{}: {} RPM", &["CPU", "3000"]), "CPU: 3000 RPM");
        assert_eq!(fill("{}% of max", &["56"]), "56% of max");
        assert_eq!(fill("plain", &[]), "plain");
    }
}
