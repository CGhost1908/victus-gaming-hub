//! Renders every screen with sample data to `target/preview/*.png`.
//! Needs no admin rights and no HP hardware: `cargo run --example preview`.
#![allow(dead_code, unused_imports)]
#[path = "../src/command.rs"]
mod command;
#[path = "../src/gdip.rs"]
mod gdip;
#[path = "../src/readings.rs"]
mod readings;
#[path = "../src/view/mod.rs"]
mod view;

/// Stand-in for the real app state, filled with sample values.
mod app {
    use victushub::config::Config;

    use crate::command::Screen;
    use crate::readings::Snapshot;

    pub struct App {
        pub config: Config,
        pub fan_max: u8,
        pub monitor: Snapshot,
        pub graphics: Option<u8>,
        pub backlight: Option<bool>,
        pub color: Option<[u8; 3]>,
        pub message: String,
        pub screen: Screen,
        pub selected_fan: usize,
        pub autostart: bool,
        pub phone: victushub::web::Access,
        pub panel_tab: bool,
        pub cpu_driver: super::readings::CpuDriver,
        pub gpu_curve_shown: bool,
        pub offers_omen_key: bool,
        pub cleaning: victushub::cleaning::Cleaning,
        pub omen_installed: bool,
        pub omen_removal: victushub::omen::Removal,
        pub ask_mode: bool,
        pub hovered_mode: Option<victushub::protocol::Mode>,
    }
}

use command::Screen;
use readings::*;
use victushub::cleaning::Cleaning;
use victushub::config::{Config, FanControl, Theme};
use victushub::curve::Curve;
use victushub::protocol::Mode;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::GdiPlus::*;
use windows::core::{GUID, HSTRING};

fn sample(theme: Theme, screen: Screen) -> app::App {
    let mut history = Histories::default();
    for i in 0..60 {
        let wave = (i as f32 / 6.0).sin();
        history.cpu_temp.push(62.0 + wave * 9.0);
        history.cpu_load.push(35.0 + wave * 25.0);
        history.gpu_temp.push(66.0 + (i as f32 / 9.0).cos() * 5.0);
        history.gpu_load.push(70.0 + wave * 20.0);
    }
    app::App {
        config: Config {
            theme,
            mode: Some(Mode::Performance),
            fan: FanControl::Manual,
            manual: [34, 30],
            ..Default::default()
        },
        fan_max: 55,
        monitor: Snapshot {
            readings: Readings {
                cpu_load: 34,
                cpu: CpuReading {
                    package: Some(71),
                    cores: vec![
                        65, 65, 63, 63, 67, 67, 63, 63, 67, 67, 67, 67, 71, 71, 70, 70,
                    ],
                    clock_mhz: Some(3800),
                    watts: Some(16.9),
                },
                sensor: Some(52),
                gpu: Some(GpuReading {
                    temp: 64,
                    load: 71,
                    watts: Some(78.4),
                    clock_mhz: Some(2370),
                    vram: Some((3_600 << 20, 8_188 << 20)),
                }),
                memory: (11 << 30, 16 << 30),
                rpm: Some((3400, 3100)),
                network: Some((2_400_000, 180_000)),
                disk: Some((212 << 30, 476 << 30)),
                power: Power {
                    on_ac: true,
                    percent: Some(87),
                },
                battery: Battery {
                    rate: Some(24_500),
                    full: Some(64_200),
                    design: Some(70_070),
                },
                adapter: Some(1),
            },
            history,
            info: Info {
                board: "8BBE".into(),
                model: "Victus by HP Gaming Laptop 16-r0xxx".into(),
                cpu: "13th Gen Intel(R) Core(TM) i5-13500H".into(),
                gpu: "NVIDIA GeForce RTX 4060 Laptop GPU".into(),
                bios: "F.00".into(),
            },
        },
        graphics: Some(0),
        backlight: Some(true),
        color: Some([0, 110, 255]),
        message: String::new(),
        screen,
        selected_fan: 0,
        autostart: true,
        phone: victushub::web::Access::Off,
        panel_tab: false,
        cpu_driver: CpuDriver::Ready,
        gpu_curve_shown: false,
        offers_omen_key: false,
        cleaning: victushub::cleaning::Cleaning::Idle,
        omen_installed: false,
        omen_removal: victushub::omen::Removal::Idle,
        ask_mode: false,
        hovered_mode: None,
    }
}

type Painter = fn(&gdip::Canvas, &app::App, &view::Art);

fn render(app: &app::App, name: &str, size: (i32, i32), paint: Painter) {
    let art = view::Art::load(app.config.theme);
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, size.0, size.1);
        SelectObject(memory, bitmap.into());
        paint(&gdip::Canvas::new(memory, 1.0).expect("canvas"), app, &art);
        let mut image = std::ptr::null_mut();
        GdipCreateBitmapFromHBITMAP(bitmap, HPALETTE::default(), &mut image);
        let png = GUID::from_u128(0x557cf406_1a04_11d3_9a73_0000f81ef32e);
        GdipSaveImageToFile(image.cast(), &HSTRING::from(name), &png, std::ptr::null());
        GdipDisposeImage(image.cast());
    }
}

fn main() {
    let session = gdip::Session::start().expect("GDI+");
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/target/preview");
    std::fs::create_dir_all(folder).expect("create target/preview");
    for screen in Screen::ALL {
        let name = format!("{folder}/{screen:?}.png");
        let size = (view::WIDTH, view::HEIGHT);
        let app = sample(Theme::Fire, screen);
        render(&app, &name.replace('/', r"\"), size, view::paint);
    }
    let name = format!("{folder}/SidePanel.png").replace('/', r"\");
    let size = (view::overlay::WIDTH, view::overlay::HEIGHT);
    let app = sample(Theme::Fire, Screen::Panel);
    render(&app, &name, size, |canvas, app, art| {
        view::overlay::draw(canvas, app, art, view::overlay::HEIGHT as f32);
    });
    let name = format!("{folder}/OverlayPanelTab.png").replace('/', r"\");
    let size = (view::WIDTH, view::HEIGHT);
    let mut app = sample(Theme::Fire, Screen::Overlay);
    app.panel_tab = true;
    render(&app, &name, size, view::paint);
    for (removal, suffix) in [
        (victushub::omen::Removal::Idle, "Omen"),
        (victushub::omen::Removal::ASK, "OmenRemove"),
    ] {
        let name = format!("{folder}/Settings{suffix}.png").replace('/', r"\\");
        let mut app = sample(Theme::Fire, Screen::Settings);
        app.omen_installed = true;
        app.omen_removal = removal;
        let blocked = removal != victushub::omen::Removal::Idle;
        app.config = app.config.with_omen_hub_blocked(blocked);
        render(&app, &name, size, view::paint);
    }
    let now = std::time::Instant::now();
    let states = [
        (Cleaning::Running { since: now }, "Running"),
        (
            Cleaning::Done {
                before: 12 << 30,
                after: 11 << 30,
                at: now - std::time::Duration::from_secs(1),
            },
            "Done",
        ),
    ];
    for (cleaning, suffix) in states {
        for screen in [Screen::Panel, Screen::Hardware] {
            let name = format!("{folder}/Clean{suffix}{screen:?}.png").replace('/', r"\\");
            let mut app = sample(Theme::Fire, screen);
            app.cleaning = cleaning;
            render(&app, &name, size, view::paint);
        }
    }
    for (theme, suffix) in [(Theme::Fire, ""), (Theme::Green, "Green")] {
        let name = format!("{folder}/OmenKeyOffer{suffix}.png").replace('/', r"\\");
        let mut app = sample(theme, Screen::Panel);
        app.offers_omen_key = true;
        render(&app, &name, size, view::paint);
    }
    let name = format!("{folder}/PerformanceSplit.png").replace('/', r"\\");
    let mut app = sample(Theme::Fire, Screen::Performance);
    app.config.fan = FanControl::Curve;
    app.config = app.config.with_split_curves(true).with_fan_curve(
        true,
        Curve {
            levels: [18, 20, 26, 36, 50],
        },
    );
    app.gpu_curve_shown = true;
    render(&app, &name, size, view::paint);
    for (name, driver) in [
        ("NoPawnIo", CpuDriver::NotInstalled),
        ("PawnIoFailed", CpuDriver::Failed(String::new())),
    ] {
        let name = format!("{folder}/{name}.png").replace('/', r"\\");
        let mut app = sample(Theme::Fire, Screen::Panel);
        app.cpu_driver = driver;
        app.monitor.info.cpu = "AMD Ryzen 5 5600H with Radeon Graphics".into();
        app.monitor.readings.cpu.package = None;
        app.monitor.readings.cpu.cores.clear();
        render(&app, &name, size, view::paint);
    }
    let name = format!("{folder}/Welcome.png").replace('/', r"\\");
    let mut app = sample(Theme::Fire, Screen::Panel);
    app.ask_mode = true;
    app.hovered_mode = Some(victushub::protocol::Mode::Eco);
    render(&app, &name, size, view::paint);
    let name = format!("{folder}/PhoneOn.png").replace('/', r"\\");
    let mut app = sample(Theme::Fire, Screen::Phone);
    app.config.phone_key = Some([0xA5; 16]);
    app.phone = victushub::web::Access::Ready("http://192.168.1.20:8722/".into());
    render(&app, &name, size, view::paint);
    let name = format!("{folder}/OverlayBare.png").replace('/', r"\\");
    let mut app = sample(Theme::Fire, Screen::Overlay);
    app.config.hud.look.opacity = 25;
    render(&app, &name, size, view::paint);
    let name = format!("{folder}/Hud.png").replace('/', r"\");
    let size = (view::hud::width(app.config.hud), view::hud::HEIGHT);
    render(&app, &name, size, |canvas, app, _| {
        let accent = app.config.theme.colors().0;
        view::hud::paint(
            canvas,
            app.config.hud,
            &app.monitor.readings,
            Some(144),
            accent,
        );
    });
    println!("wrote {folder}");
    drop(session);
}
