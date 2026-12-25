//! Renderizza le schermate della shell in PNG 720x1280 (risoluzione del Lumia 735)
//! con il renderer software, senza display. Uso: cheip-screens <cartella>

use cheip_shell::controller;
use cheip_shell::*;
use chrono::NaiveDate;
use slint::platform::software_renderer::{MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType};
use slint::platform::{Platform, WindowAdapter, WindowEvent};
use slint::ComponentHandle;
use slint::Model;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

// CHEIP_W / CHEIP_H: another screen size (pixels at scale 2)
fn w_px() -> u32 { std::env::var("CHEIP_W").ok().and_then(|v| v.parse().ok()).unwrap_or(720) }
fn h_px() -> u32 { std::env::var("CHEIP_H").ok().and_then(|v| v.parse().ok()).unwrap_or(1280) }

struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    clock: Rc<Cell<Duration>>,
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> Duration {
        self.clock.get()
    }
}

struct Ctx {
    window: Rc<MinimalSoftwareWindow>,
    clock: Rc<Cell<Duration>>,
    out: String,
    frames: Vec<image::RgbImage>,
}

impl Ctx {
    fn advance(&self, ms: u64) {
        let steps = (ms / 16).max(1);
        for _ in 0..steps {
            self.clock.set(self.clock.get() + Duration::from_millis(ms / steps));
            slint::platform::update_timers_and_animations();
        }
    }

    fn shot(&mut self, name: &str) {
        self.window.request_redraw();
        let mut buf = vec![PremultipliedRgbaColor::default(); (w_px() * h_px()) as usize];
        self.window.draw_if_needed(|r| {
            r.render(&mut buf, w_px() as usize);
        });
        let mut img = image::RgbImage::new(w_px(), h_px());
        for (i, p) in buf.iter().enumerate() {
            img.put_pixel(i as u32 % w_px(), i as u32 / w_px(), image::Rgb([p.red, p.green, p.blue]));
        }
        let path = format!("{}/{:02}-{name}.png", self.out, self.frames.len() + 1);
        img.save(&path).expect("salvataggio PNG");
        println!("{path}");
        self.frames.push(img);
    }
}

fn sh(cmd: &str, args: &[&str]) -> bool {
    std::process::Command::new(cmd).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

/// Home finta con media veri: immagini, video, musica con tag, PDF, DOCX
fn demo_home(home: &std::path::Path) {
    use std::io::Write;
    let _ = std::fs::remove_dir_all(home);
    for d in ["Documents", "Downloads", "Pictures", "Movies", "Music"] {
        std::fs::create_dir_all(home.join(d)).unwrap();
    }
    // Immagini astratte generate: niente foto vere
    let palette = [(198, 255, 61), (255, 122, 26), (61, 169, 255), (255, 79, 163), (177, 140, 255), (40, 40, 40), (255, 210, 60), (60, 220, 170), (230, 230, 230)];
    for (i, (r, g, b)) in palette.iter().enumerate() {
        let img = image::RgbImage::from_fn(600, 600, |x, y| {
            let t = ((x as f32 / 600.0) + (y as f32 / 600.0)) / 2.0;
            let ring = (((x as f32 - 300.0).powi(2) + (y as f32 - 300.0).powi(2)).sqrt() / (40.0 + i as f32 * 8.0)) as u32 % 2;
            let k = if ring == 0 { 1.0 } else { 0.55 };
            image::Rgb([(*r as f32 * k * (1.0 - t * 0.5)) as u8, (*g as f32 * k * (1.0 - t * 0.5)) as u8, (*b as f32 * k * (1.0 - t * 0.5)) as u8])
        });
        img.save(home.join(format!("Pictures/IMG_2026112{}_{:02}.jpg", i % 5, i))).unwrap();
    }
    let movies = home.join("Movies");
    for (name, src, d) in [("Sunset test.mp4", "mandelbrot=size=640x360:rate=15", "4"), ("Bars.mp4", "smptehdbars=size=640x360:rate=15", "75"), ("Life.mp4", "life=size=640x360:rate=15:mold=10:ratio=0.2", "12"), ("Pattern.mp4", "testsrc2=size=640x360:rate=15", "203")] {
        let out = movies.join(name);
        sh("ffmpeg", &["-y", "-f", "lavfi", "-i", src, "-t", d, "-c:v", "mpeg4", "-q:v", "8", out.to_str().unwrap()]);
    }
    let cover = home.join("cover.png");
    image::RgbImage::from_fn(400, 400, |x, y| {
        let v = ((x / 50 + y / 50) % 2) as u8;
        if v == 0 { image::Rgb([198, 255, 61]) } else { image::Rgb([20, 20, 20]) }
    })
    .save(&cover)
    .unwrap();
    let music = home.join("Music");
    for (i, (title, artist, secs)) in [("Night Drive", "Second Dream", "214"), ("Lake Maggiore", "Second Dream", "187"), ("Overtake", "Cheip", "163"), ("Garage Loop", "Cheip", "241")].iter().enumerate() {
        let out = music.join(format!("{:02} {title}.flac", i + 1));
        let mut args = vec!["-y", "-f", "lavfi", "-i", "anullsrc=r=22050:cl=mono"];
        if i < 2 {
            args.extend(["-i", cover.to_str().unwrap(), "-map", "0:a", "-map", "1:v", "-disposition:v", "attached_pic"]);
        }
        let t = format!("title={title}");
        let a = format!("artist={artist}");
        args.extend(["-t", secs, "-metadata", &t, "-metadata", &a, out.to_str().unwrap()]);
        sh("ffmpeg", &args);
    }
    let _ = std::fs::remove_file(&cover);
    // PDF con testo, creato con MuPDF
    let page = home.join("page.txt");
    std::fs::write(&page, "%%MediaBox 0 0 360 500\n%%Font F1 Helvetica\nBT /F1 26 Tf 30 430 Td (Cheip OS) Tj ET\nBT /F1 13 Tf 30 400 Td (Installation guide for MSM8x26 Lumias) Tj ET\nBT /F1 11 Tf 30 360 Td (1. Back up the eMMC in mass storage mode) Tj ET\nBT /F1 11 Tf 30 340 Td (2. Boot menu, BootShim, lk2nd) Tj ET\nBT /F1 11 Tf 30 320 Td (3. Write the Cheip OS image) Tj ET\n").unwrap();
    sh("mutool", &["create", "-o", home.join("Documents/Cheip OS install guide.pdf").to_str().unwrap(), page.to_str().unwrap(), page.to_str().unwrap()]);
    sh("mutool", &["create", "-o", home.join("Downloads/lk2nd-notes.pdf").to_str().unwrap(), page.to_str().unwrap()]);
    let _ = std::fs::remove_file(&page);
    let docx = home.join("Documents/Client brief.docx");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&docx).unwrap());
    z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
    z.write_all(b"<w:document><w:body><w:p><w:r><w:t>Client brief</w:t></w:r></w:p><w:p><w:r><w:t>Build a launcher with round minimal icons, ChromeOS style.</w:t></w:r></w:p><w:p><w:r><w:t>Files app with gallery, video and music player.</w:t></w:r></w:p></w:body></w:document>").unwrap();
    z.finish().unwrap();
    std::fs::write(home.join("Documents/groceries.txt"), "Milk\nBread\nCat food\n").unwrap();
    std::fs::write(home.join("Downloads/firmware.zip"), vec![0u8; 3_400_000]).unwrap();
    std::fs::write(home.join("Downloads/Speed Launcher.apk"), cheip_shell::apk::demo_apk("org.cheipstudio.speedlauncher", "2.4.0", 24, 26)).unwrap();
}

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "screens".into());
    std::fs::create_dir_all(&out).unwrap();
    for e in std::fs::read_dir(&out).unwrap().flatten() {
        if e.path().extension().map(|x| x == "png").unwrap_or(false) {
            let _ = std::fs::remove_file(e.path());
        }
    }

    let home = std::env::temp_dir().join("cheip-demo-home");
    demo_home(&home);
    std::env::set_var("HOME", &home);
    std::env::set_var("XDG_CACHE_HOME", home.join(".cache"));
    std::env::set_var("CHEIP_AUDIO_SINK", "fakesink");

    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    let clock = Rc::new(Cell::new(Duration::ZERO));
    slint::platform::set_platform(Box::new(Headless { window: window.clone(), clock: clock.clone() })).unwrap();
    let mut ctx = Ctx { window: window.clone(), clock, out: out.clone(), frames: vec![] };

    let ui = AppWindow::new().unwrap();
    let splash = std::env::var("CHEIP_SPLASH").is_ok();
    ui.global::<Shell>().set_show_splash(splash);
    ui.show().unwrap();
    window.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 2.0 });
    window.set_size(slint::PhysicalSize::new(w_px(), h_px()));

    let now = NaiveDate::from_ymd_opt(2026, 11, 25).unwrap().and_hms_opt(22, 51, 0).unwrap();
    // CHEIP_FIRST: the phone as it starts the very first time (no saved data)
    let first = std::env::var("CHEIP_FIRST").is_ok();
    let store = if first { cheip_shell::store::Store::memory(cheip_shell::store::Data::first_start()) } else { cheip_shell::demo::store() };
    let st = controller::wire(&ui, store, now, false);

    if !first {
        cheip_shell::demo::apply(&ui, &st);
    }
    // CHEIP_REAL: only what works on the Lumia today (no Wi-Fi or modem icons)
    if std::env::var("CHEIP_REAL").is_ok() {
        let sys = ui.global::<cheip_shell::Sys>();
        sys.set_has_wifi(false);
        sys.set_has_cell(false);
        sys.set_wifi_on(false);
    }
    // CHEIP_ANIMCHECK: is anything forcing endless redraws on the idle home (lite, charging)?
    if std::env::var("CHEIP_ANIMCHECK").is_ok() {
        ui.global::<cheip_shell::Theme>().set_lite(true);
        let sys = ui.global::<cheip_shell::Sys>();
        sys.set_charging(true);
        sys.set_has_battery(true);
        sys.set_has_backlight(false);
        if let Ok(b) = std::env::var("CHEIP_BRIGHT") { sys.set_brightness(b.parse().unwrap_or(1.0)); }
        println!("ANIMCHECK brightness={}", sys.get_brightness());
        for _ in 0..3 { ctx.advance(1000); ctx.shot("animcheck"); }
        // One idle second at 60 Hz: how many frames does Slint want to repaint?
        let mut frames = 0;
        for _ in 0..60 {
            ctx.advance(16);
            let mut buf = vec![PremultipliedRgbaColor::default(); (w_px() * h_px()) as usize];
            if window.draw_if_needed(|r| { r.render(&mut buf, w_px() as usize); }) { frames += 1; }
        }
        println!("ANIMCHECK idle repaints per second={frames} active_animations={}", window.has_active_animations());
        // Cost of one full-screen frame (what every animation step pays on the phone)
        let mut buf = vec![PremultipliedRgbaColor::default(); (w_px() * h_px()) as usize];
        let t0 = std::time::Instant::now();
        let n: usize = std::env::var("CHEIP_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(200);
        for _ in 0..n {
            window.request_redraw();
            window.draw_if_needed(|r| { r.render(&mut buf, w_px() as usize); });
        }
        println!("ANIMCHECK full frame {:.1} ms on this PC", t0.elapsed().as_secs_f64() * 1000.0 / n as f64);
        return;
    }
    let shell = ui.global::<Shell>();
    let set = ui.global::<Settings>();
    let open = |id: &str| shell.invoke_open_app(id.into(), 152.0, 300.0, 56.0);
    // CHEIP_ONLY=pages: the pages made of tiles, in the theme CHEIP_THEME
    if std::env::var("CHEIP_ONLY").map(|v| v == "pages").unwrap_or(false) {
        use slint::platform::PointerEventButton;
        let t = ui.global::<cheip_shell::TilesG>();
        let tap = |ctx: &mut Ctx, x: f32, y: f32| {
            let position = slint::LogicalPosition::new(x, y);
            window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
            ctx.advance(48);
            window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
            ctx.advance(500);
        };
        let au = ui.global::<cheip_shell::Audio>();
        t.invoke_set_auto(false);
        t.invoke_set_on(true);
        t.invoke_set_style("look".into(), 1);
        t.invoke_set_style("theme".into(), std::env::var("CHEIP_THEME").ok().and_then(|v| v.parse().ok()).unwrap_or(0));
        if std::env::var("CHEIP_LIGHT").is_ok() { t.invoke_set_mode(1); }
        ctx.advance(1200);
        // CHEIP_HOMES=1: the home of the sixteen designs, morning, work and night
        if std::env::var("CHEIP_HOMES").is_ok() {
            shell.invoke_unlock();
            ctx.advance(900);
            if t.get_choosing() { ctx.shot("choose"); }
            t.set_choosing(false);
            for n in 0..16 {
                t.invoke_set_style("theme".into(), n);
                for m in 0..3 {
                    t.invoke_set_mode(m);
                    ctx.advance(900);
                    ctx.shot(&format!("h-{n:02}-{m}"));
                }
            }
            return;
        }
        let first = t.get_choosing();
        t.set_choosing(false);
        ctx.shot("p-lock");
        au.set_active(true);
        au.set_playing(true);
        au.set_title("Night Drive".into());
        au.set_sub("Second Dream".into());
        au.set_pos("1:09".into());
        au.set_dur("3:23".into());
        au.set_source("Music".into());
        au.set_progress(0.34);
        ctx.advance(300);
        ctx.shot("p-lock-music");
        shell.invoke_unlock();
        ctx.advance(900);
        ctx.shot("p-home");
        if first {
            t.set_choosing(true);
            ctx.advance(300);
            ctx.shot("p-choose");
            t.set_choosing(false);
        }
        shell.set_controls_open(true);
        ctx.advance(800);
        ctx.shot("p-panel");
        ui.global::<Sys>().set_brightness(0.7);
        // the handle at the bottom edge unfolds it
        let y = std::env::var("CHEIP_HANDLE").ok().and_then(|v| v.parse().ok()).unwrap_or(692.0);
        tap(&mut ctx, w_px() as f32 / 4.0, y);
        ctx.advance(500);
        ctx.shot("p-panel-full");
        shell.set_controls_open(false);
        ctx.advance(600);
        au.set_active(false);
        open("calculator");
        ctx.advance(1100);
        let c = ui.global::<cheip_shell::Calc>();
        for k in ["1", "2", "×", "( )", "3", "+", "4", "( )"] { c.invoke_key(k.into()); }
        ctx.advance(200);
        ctx.shot("p-calc");
        for k in ["=", "AC", "9", "9", "÷", "4", "=", "AC", "sin", "3", "0"] { c.invoke_key(k.into()); }
        let (w, h) = (w_px() as f32 / 2.0, h_px() as f32 / 2.0);
        let base = h - 78.0;
        tap(&mut ctx, w / 2.0, base);
        ctx.shot("p-calc-science");
        tap(&mut ctx, w - 50.0, base);
        ctx.shot("p-calc-history");
        shell.invoke_close_app();
        ctx.advance(900);
        let ph = ui.global::<Phone>();
        open("phone");
        ctx.advance(1100);
        for (k, n) in ["p-keypad", "p-recent", "p-contacts"].into_iter().enumerate() {
            ph.set_tab(k as i32);
            ctx.advance(400);
            ctx.shot(n);
        }
        shell.invoke_close_app();
        ctx.advance(900);
        open("messages");
        ctx.advance(1100);
        ctx.shot("p-messages");
        tap(&mut ctx, 120.0, 170.0);
        ctx.advance(500);
        ctx.shot("p-thread");
        ui.global::<Msg>().invoke_close_thread();
        shell.invoke_close_app();
        ctx.advance(900);
        open("notes");
        ctx.advance(1100);
        ctx.shot("p-notes");
        tap(&mut ctx, w - 38.0, 60.0);
        ctx.shot("p-notes-menu");
        tap(&mut ctx, 20.0, h - 200.0);
        tap(&mut ctx, 120.0, 170.0);
        ctx.advance(500);
        ctx.shot("p-note");
        shell.invoke_close_app();
        ctx.advance(900);
        // not in the preview's own list of apps
        shell.set_app_id("music".into());
        shell.set_app_open(true);
        ctx.advance(1100);
        ctx.shot("p-music");
        let track = |t: &str, s: &str, p: bool| cheip_shell::MediaRow { title: t.into(), sub: s.into(), letter: t.chars().next().unwrap().to_string().into(), playing: p, ..Default::default() };
        ui.global::<cheip_shell::Music>().set_tracks(slint::ModelRc::new(slint::VecModel::from(vec![track("Night Drive", "Second Dream", true), track("Slow Monsoon", "Rain mix", false), track("Terrace Lights", "Evening", false), track("A long song name that needs two lines", "Someone", false), track("Kite", "Someone", false)])));
        au.set_active(true);
        ctx.advance(300);
        ctx.shot("p-music-list");
        au.set_active(true);
        au.set_full(true);
        ctx.advance(400);
        ctx.shot("p-now");
        au.set_full(false);
        au.set_active(false);
        shell.invoke_close_app();
        ctx.advance(900);
        let we = ui.global::<cheip_shell::Weather>();
        // no place is saved here: the page as it is with one
        we.on_opened(|| {});
        we.set_temp("29°".into());
        we.set_place("Ahmedabad".into());
        we.set_desc("Partly cloudy".into());
        we.set_feels_n("31°".into());
        we.set_humidity("48%".into());
        we.set_wind("11 km/h".into());
        we.set_sun("7:17 / 17:58".into());
        we.set_lo_all(15);
        we.set_hi_all(31);
        let g = ui.global::<cheip_shell::Icons>().get_sun_f();
        we.set_days(slint::ModelRc::new(slint::VecModel::from([("Today", 29), ("Fri", 30), ("Sat", 29), ("Sun", 28), ("Mon", 27)].map(|(d, hi)| cheip_shell::WxDay { day: d.into(), glyph: g.clone(), lo: 16, hi, rain: "".into(), desc: "Sunny".into() }).to_vec())));
        we.set_hours(slint::ModelRc::new(slint::VecModel::from((12..20).map(|h| cheip_shell::WxHour { time: format!("{h}:00").into(), temp: "28°".into(), glyph: g.clone(), rain: "".into() }).collect::<Vec<_>>())));
        for m in 0..3 {
            t.invoke_set_mode(m);
            ctx.advance(900);
            ctx.shot(&format!("p-home-{m}"));
        }
        t.invoke_find("".into());
        t.set_apps_open(true);
        ctx.advance(700);
        ctx.shot("p-allpages");
        t.set_apps_open(false);
        ctx.advance(500);
        let ck = ui.global::<Clock>();
        open("clock");
        ctx.advance(1100);
        for k in 0..4 {
            ck.set_tab(k);
            ctx.advance(300);
            ctx.shot(&format!("p-clock-{k}"));
        }
        ck.set_timer_input("500".into());
        ck.set_tab(2);
        ck.invoke_timer_start();
        ctx.advance(300);
        ctx.shot("p-clock-run");
        ck.invoke_timer_reset();
        shell.invoke_close_app();
        ctx.advance(900);
        for id in ["weather", "browser", "settings", "calendar", "files"] {
            shell.set_app_id(id.into());
            shell.set_app_open(true);
            ctx.advance(600);
            we.set_adding(false);
            std::thread::sleep(std::time::Duration::from_millis(60));
            ctx.advance(100);
            we.set_adding(false);
            ctx.advance(600);
            ctx.shot(&format!("p-x-{id}"));
            shell.invoke_close_app();
            ctx.advance(900);
        }
        ph.set_call_name("Papa".into());
        ph.set_call_initial("P".into());
        ph.set_call_number("+91 98765 00000".into());
        ph.set_incoming(true);
        ctx.advance(800);
        ctx.shot("p-call-in");
        ph.set_incoming(false);
        ph.set_in_call(true);
        ph.set_call_time("0:42".into());
        ctx.advance(300);
        ctx.shot("p-call");
        ph.set_call_pad(true);
        ctx.advance(300);
        ctx.shot("p-call-pad");
        return;
    }
    // CHEIP_ONLY=tiles: the tiles home, its three layouts, editing, the apps
    if std::env::var("CHEIP_ONLY").map(|v| v == "tiles").unwrap_or(false) {
        use slint::platform::PointerEventButton;
        let t = ui.global::<cheip_shell::TilesG>();
        let pos = slint::LogicalPosition::new;
        let down = |x: f32, y: f32| window.dispatch_event(WindowEvent::PointerPressed { position: pos(x, y), button: PointerEventButton::Left });
        let to = |x: f32, y: f32| window.dispatch_event(WindowEvent::PointerMoved { position: pos(x, y) });
        let up = |x: f32, y: f32| window.dispatch_event(WindowEvent::PointerReleased { position: pos(x, y), button: PointerEventButton::Left });
        let w = ui.global::<Weather>();
        w.set_temp("18°".into());
        w.set_place("Sesto Calende".into());
        w.set_desc("Mostly sunny".into());
        let au = ui.global::<cheip_shell::Audio>();
        au.set_active(true);
        au.set_playing(true);
        au.set_title("Night Drive".into());
        au.set_sub("Second Dream".into());
        au.set_progress(0.42);
        t.invoke_set_auto(false);
        t.invoke_set_on(true);
        ctx.advance(1500);
        ctx.shot("tiles-lock");
        shell.invoke_unlock();
        ctx.advance(900);
        t.invoke_set_mode(0);
        ctx.advance(700);
        ctx.shot("tiles-morning");
        t.invoke_set_mode(1);
        ctx.advance(700);
        ctx.shot("tiles-work");
        t.invoke_set_mode(2);
        ctx.advance(700);
        ctx.shot("tiles-night");
        if w_px() > h_px() { return; }
        // a finger to the right: back to Work
        down(120.0, 250.0);
        for k in 1..=10 { ctx.advance(16); to(120.0 + k as f32 * 14.0, 250.0); }
        up(260.0, 250.0);
        ctx.advance(700);
        println!("TILES swipe: mode {}", t.get_mode());
        t.invoke_set_mode(0);
        ctx.advance(700);
        // held: edit; then the clock dragged over the weather
        down(80.0, 340.0);
        ctx.advance(700);
        up(80.0, 340.0);
        ctx.advance(400);
        println!("TILES hold: edit {}", t.get_edit());
        ctx.shot("tiles-edit");
        down(80.0, 340.0);
        for k in 1..=12 { ctx.advance(40); to(80.0 + k as f32 * 6.0, 340.0 - k as f32 * 15.0); }
        ctx.shot("tiles-drag");
        up(152.0, 160.0);
        ctx.advance(600);
        ctx.shot("tiles-moved");
        t.set_adding(true);
        ctx.advance(700);
        ctx.shot("tiles-add");
        t.set_adding(false);
        ctx.advance(400);
        t.set_styling(true);
        ctx.advance(700);
        ctx.shot("tiles-style");
        t.set_styling(false);
        t.set_edit(false);
        ctx.advance(400);
        // the other tiles, on an empty Work layout, in three looks
        let day = |d: &str, g: slint::SharedString, lo: i32, hi: i32| cheip_shell::WxDay { day: d.into(), glyph: g, lo, hi, rain: "".into(), desc: "".into() };
        let ic = ui.global::<cheip_shell::Icons>();
        w.set_days(slint::ModelRc::new(slint::VecModel::from(vec![day("Today", ic.get_sun_f(), 9, 18), day("Thu", ic.get_cloud_f(), 8, 15), day("Fri", ic.get_rain_f(), 7, 12), day("Sat", ic.get_cloud_f(), 6, 14), day("Sun", ic.get_sun_f(), 8, 17)])));
        t.invoke_set_mode(1);
        ctx.advance(600);
        for set in [["clock", "photo", "forecast", "controls", "people", "alarm", "stopwatch"], ["search", "sliders", "world", "storage", "memory", "app:com.whatsapp", "app:camera"]] {
            while t.get_tiles().row_count() > 0 {
                t.invoke_remove(0);
                ctx.advance(48);
            }
            for k in set {
                t.invoke_add(k.into());
                ctx.advance(48);
            }
            std::thread::sleep(Duration::from_millis(400));
            ctx.advance(400);
            ctx.shot("tiles-new");
            for (n, (shape, tint, glass, face)) in [(1, 1, 2, 1), (2, 2, 1, 2), (0, 2, 2, 1)].into_iter().enumerate() {
                for (k, v) in [("shape", shape), ("tint", tint), ("glass", glass), ("face", face)] { t.invoke_set_style(k.into(), v); }
                ctx.advance(400);
                ctx.shot(&format!("tiles-look-{n}"));
            }
            for (k, v) in [("shape", 0), ("tint", 0), ("glass", 1), ("face", 0)] { t.invoke_set_style(k.into(), v); }
        }
        // every other size of them
        for i in 0..t.get_tiles().row_count() { t.invoke_resize(i as i32); }
        ctx.advance(500);
        ctx.shot("tiles-sizes");
        t.invoke_reset();
        ctx.advance(300);
        t.set_edit(false);
        ctx.advance(400);
        println!("TILES waiting before {}", t.get_waiting());
        t.invoke_reply("On my way".into());
        ctx.advance(3200);
        println!("TILES waiting after {}", t.get_waiting());
        t.invoke_find("".into());
        t.set_apps_open(true);
        ctx.advance(700);
        ctx.shot("tiles-apps");
        // every Collage theme, morning layout, light and dark
        if std::env::var("CHEIP_THEMES").is_ok() {
            t.set_apps_open(false);
            t.invoke_set_mode(0);
            ctx.advance(500);
            for th in 0..16 {
                t.invoke_set_style("theme".into(), th);
                ctx.advance(300);
                ctx.shot(&format!("tiles-theme-{th:02}"));
            }
            t.invoke_set_style("theme".into(), 0);
        }
        t.set_apps_open(false);
        ctx.advance(500);
        shell.set_controls_open(true);
        ctx.advance(800);
        ctx.shot("tiles-controls");
        shell.set_controls_open(false);
        ctx.advance(500);
        open("settings");
        ctx.advance(700);
        set.set_page("style".into());
        ctx.advance(500);
        ctx.shot("tiles-settings");
        shell.invoke_close_app();
        ctx.advance(700);
        t.invoke_set_on(false);
        ctx.advance(700);
        ctx.shot("tiles-off");
        return;
    }

    // CHEIP_ONLY=mail: just the Mail app (setup, list, folders, reading, writing)
    if std::env::var("CHEIP_ONLY").map(|v| v == "mail").unwrap_or(false) {
        ctx.advance(1500);
        shell.invoke_unlock();
        ctx.advance(800);
        open("mail");
        ctx.advance(900);
        ui.global::<cheip_shell::MailG>().invoke_email_typed("eugenio@gmail.com".into());
        ctx.advance(300);
        ctx.shot("mail-setup");
        cheip_shell::ctl_mail::preview(&ui);
        ctx.advance(900);
        ctx.shot("mail");
        ui.global::<cheip_shell::MailG>().set_drawer(true);
        ctx.advance(700);
        ctx.shot("mail-folders");
        ui.global::<cheip_shell::MailG>().set_drawer(false);
        ctx.advance(500);
        cheip_shell::ctl_mail::preview_read(&ui);
        ctx.advance(160);
        ctx.shot("mail-opening");
        ctx.advance(700);
        ctx.shot("mail-read");
        ui.global::<cheip_shell::MailG>().invoke_compose();
        ctx.advance(160);
        ctx.shot("mail-compose-in");
        ctx.advance(700);
        ctx.shot("mail-compose");
        return;
    }
    // CHEIP_FIRST: first start home, its edit state, the big clock's
    // Customize sheet, the widget picker, small widgets with the big one,
    // a widget held and dragged, and the calendar's new event sheet
    if first {
        let press = |x: f32, y: f32| window.dispatch_event(WindowEvent::PointerPressed { position: slint::LogicalPosition::new(x, y), button: slint::platform::PointerEventButton::Left });
        let mv = |x: f32, y: f32| window.dispatch_event(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(x, y) });
        let release = |x: f32, y: f32| window.dispatch_event(WindowEvent::PointerReleased { position: slint::LogicalPosition::new(x, y), button: slint::platform::PointerEventButton::Left });
        let sys = ui.global::<cheip_shell::Sys>();
        ui.global::<Weather>().set_temp("8°".into());
        ui.global::<Weather>().set_place("Sesto Calende".into());
        ui.global::<Weather>().set_desc("Mostly sunny".into());
        shell.invoke_unlock();
        ctx.advance(1500);
        ctx.shot("first-home");
        // hold the big clock: edit mode with its remove and edit buttons
        // the middle of the big clock, whatever the screen size
        let (hx, hy) = (w_px() as f32 / 4.0, 48.0 + (h_px() as f32 / 2.0 - 160.0) * 0.3);
        press(hx, hy);
        ctx.advance(600);
        release(hx, hy);
        ctx.advance(700);
        ctx.shot("first-hold-hero");
        sys.set_hero_sheet(true);
        ctx.advance(700);
        ctx.shot("hero-customize");
        sys.set_hero_alpha(0.15);
        sys.set_hero_tone(2);
        ctx.advance(500);
        ctx.shot("hero-customize-glass");
        sys.set_hero_alpha(0.94);
        sys.set_hero_tone(0);
        sys.set_hero_sheet(false);
        ctx.advance(600);
        shell.set_widget_picker(true);
        ctx.advance(800);
        ctx.shot("widget-picker");
        press(180.0, 560.0);
        for k in 1..=12 { ctx.advance(16); mv(180.0, 560.0 - k as f32 * 30.0); }
        release(180.0, 200.0);
        ctx.advance(1200);
        ctx.shot("widget-picker-scrolled");
        // drag the sheet down by its header: it follows the finger
        press(180.0, 100.0);
        for k in 1..=6 { ctx.advance(16); mv(180.0, 100.0 + k as f32 * 20.0); }
        ctx.advance(16);
        ctx.shot("widget-picker-dragging");
        release(180.0, 220.0);
        ctx.advance(800);
        shell.set_widget_picker(false);
        shell.invoke_widget_add("weather".into());
        shell.invoke_widget_add("bat".into());
        shell.set_edit_mode(false);
        ctx.advance(900);
        ctx.shot("home-hero-and-widgets");
        // hold the second small widget and drag it onto the first
        let (sw, sh) = (w_px() as f32 / 2.0, h_px() as f32 / 2.0);
        let wy = 48.0 + 2.0 * ((sh - 108.0 - 48.0 - 8.0) / 4.0) + 50.0;
        let _ = sw;
        press(270.0 * sw / 360.0, wy);
        ctx.advance(600);
        for k in 1..=8 { ctx.advance(16); mv(270.0 - k as f32 * 20.0, wy + 4.0); }
        ctx.advance(200);
        ctx.shot("widget-drag");
        release(110.0, wy + 4.0);
        ctx.advance(800);
        shell.set_edit_mode(false);
        ctx.advance(500);
        // edit mode with 4, 3 and 2 columns: no badge or label over another
        sys.invoke_hero_set(false);
        for c in [4, 3, 2] {
            ui.global::<Style>().set_grid_cols(c);
            shell.set_edit_mode(true);
            ctx.advance(900);
            ctx.shot(&format!("edit-cols-{c}"));
        }
        ui.global::<Style>().set_grid_cols(4);
        sys.invoke_hero_set(true);
        shell.set_edit_mode(false);
        ctx.advance(600);
        open("calendar");
        ctx.advance(900);
        let (w, h) = (w_px() as f32 / 2.0, h_px() as f32 / 2.0);
        press(w - 56.0, h - 56.0);
        release(w - 56.0, h - 56.0);
        release(304.0, 584.0);
        ctx.advance(700);
        ctx.shot("calendar-new-event");
        return;
    }

    // CHEIP_DETOX: the Detox app, every clock style on the Detox home, night
    // CHEIP_SIM: the SIM PIN screen, then the PUK one
    if std::env::var("CHEIP_SIM").is_ok() {
        shell.invoke_unlock();
        ctx.advance(600);
        let g = ui.global::<cheip_shell::SimG>();
        g.set_retries(3);
        g.set_shown(true);
        ctx.advance(600);
        ctx.shot("sim-pin");
        g.set_wrong(true);
        g.set_retries(2);
        ctx.advance(300);
        ctx.shot("sim-wrong");
        g.set_wrong(false);
        g.set_puk(true);
        g.set_retries(10);
        ctx.advance(300);
        ctx.shot("sim-puk");
        return;
    }
    if std::env::var("CHEIP_DETOX").is_ok() {
        shell.invoke_unlock();
        ctx.advance(1200);
        let d = ui.global::<DetoxG>();
        let it = |id: &str, name: &str, g: slint::SharedString, on: bool| DetoxItem { id: id.into(), name: name.into(), glyph: g, on };
        let ic = ui.global::<Icons>();
        let all = vec![
            it("phone", "Phone", ic.get_phone_f(), true),
            it("messages", "Messages", ic.get_message_f(), true),
            it("camera", "Camera", ic.get_camera_f(), false),
            it("org.videolan.vlc", "VLC", ic.get_music_f(), true),
            it("notes", "Notes", ic.get_notes_f(), false),
            it("browser", "Browser", ic.get_globe_f(), false),
        ];
        let chosen: Vec<DetoxItem> = all.iter().filter(|a| a.on).cloned().collect();
        d.set_apps(slint::ModelRc::new(slint::VecModel::from(all)));
        d.set_chosen(slint::ModelRc::new(slint::VecModel::from(chosen)));
        d.set_words_a("twenty five past".into());
        d.set_words_b("ten".into());
        d.set_since("Detox for 1 h 20 min".into());
        d.set_style(0);
        open("detox");
        ctx.advance(1200);
        ctx.shot("detox-app");
        d.set_picking(true);
        ctx.advance(700);
        ctx.shot("detox-pick");
        d.set_picking(false);
        ctx.advance(500);
        shell.invoke_close_app();
        ctx.advance(900);
        d.set_active(true);
        d.set_intro(true);
        ctx.advance(16);
        ctx.shot("detox-intro-start");
        ctx.advance(450);
        ctx.shot("detox-intro");
        ctx.advance(500);
        ctx.shot("detox-intro-late");
        ctx.advance(2000);
        for i in 0..12 {
            d.set_style(i);
            d.set_color(if i >= 8 { (i - 6) as i32 } else { 0 });
            ctx.advance(500);
            ctx.shot(&format!("detox-home-{i}"));
        }
        ctx.shot("detox-home-nohint");
        d.set_style(8);
        d.set_color(5);
        d.set_night(true);
        d.set_drift_x(0.2);
        d.set_drift_y(0.65);
        ctx.advance(5000);
        ctx.shot("detox-night");
        d.set_landscape(true);
        d.set_style(0);
        ctx.advance(5000);
        ctx.shot("detox-bedside");
        return;
    }
    // CHEIP_PREVIEW: the screens added lately (Store, new contact with country
    // code, new message with contacts, keyboard edit bar)
    if std::env::var("CHEIP_PREVIEW").is_ok() {
        let tap = |x: f32, y: f32| {
            let p = slint::LogicalPosition::new(x, y);
            window.dispatch_event(WindowEvent::PointerPressed { position: p, button: slint::platform::PointerEventButton::Left });
            window.dispatch_event(WindowEvent::PointerReleased { position: p, button: slint::platform::PointerEventButton::Left });
        };
        ui.global::<Style>().invoke_set_wallpaper(1);
        ctx.advance(500);
        ui.global::<Sys>().set_w_show(true);
        ui.global::<Sys>().set_w_ram(true);
        ui.global::<Sys>().set_w_bat(true);
        shell.invoke_widget_add("weather".into());
        shell.invoke_widget_add("music".into());
        ui.global::<Weather>().set_temp("8°".into());
        ui.global::<Weather>().set_place("Sesto Calende".into());
        ui.global::<Weather>().set_desc("Mostly sunny".into());
        ui.global::<Style>().set_labels(false);
        // lock screen: notification icons, one opened, the player
        {
            let au = ui.global::<cheip_shell::Audio>();
            au.set_active(true); au.set_playing(true); au.set_title("Midnight Synthwave".into()); au.set_sub("Kiasmos · Aether Sessions".into()); au.set_progress(0.62);
        }
        ctx.advance(600);
        ctx.shot("lock-icons");
        tap(156.0, 640.0 - 172.0);
        ctx.advance(500);
        ctx.shot("lock-peek");
        ui.global::<Sys>().set_lock_type(1);
        tap(180.0, 640.0 - 96.0);
        ctx.advance(500);
        ctx.shot("lock-pin");
        ui.global::<Sys>().set_lock_type(2);
        ctx.advance(400);
        ctx.shot("lock-pattern");
        ui.global::<Sys>().set_lock_type(0);
        tap(180.0, 640.0 - 110.0 + 24.0); // Cancel closes the pad
        ctx.advance(400);
        shell.set_controls_open(true);
        ctx.advance(700);
        ctx.shot("shade-player");
        shell.set_controls_open(false);
        ctx.advance(500);
        shell.invoke_unlock();
        ctx.advance(1500);
        ctx.shot("home-widgets");
        open("messages");
        ctx.advance(900);
        shell.invoke_close_app();
        ctx.advance(1500);
        ctx.shot("home-running");
        ui.global::<Style>().set_labels(true);
        ctx.advance(600);
        ctx.shot("home-labels");
        shell.set_edit_mode(true);
        ctx.advance(900);
        ctx.shot("home-edit");
        shell.set_widget_picker(true);
        ctx.advance(900);
        ctx.shot("home-widget-picker");
        shell.set_widget_picker(false);
        shell.set_edit_mode(false);
        ctx.advance(600);
        {
            use slint::Model;
            let ids: Vec<String> = shell.get_dock().iter().map(|a| a.id.to_string()).collect();
            let n = ids.len();
            for (k, id) in ids.iter().enumerate() {
                shell.invoke_unpin(id.into());
                ctx.advance(900);
                ctx.shot(&format!("home-dock-{}", n - k - 1));
            }
            for id in ids.iter() {
                shell.invoke_pin(id.into());
            }
            ctx.advance(600);
        }
        ctx.advance(600);
        open("settings");
        ctx.advance(900);
        set.invoke_open_page("lockscreen".into());
        ctx.advance(700);
        ctx.shot("settings-lockscreen");
        set.set_lock_setup(1);
        set.set_lock_setup_open(true);
        ctx.advance(600);
        ctx.shot("settings-lock-setpin");
        set.set_lock_setup_open(false);
        ctx.advance(300);
        set.invoke_open_page("display".into());
        ctx.advance(700);
        ctx.shot("settings-display");
        {
            let y = ui.global::<Sys>();
            y.set_battery(64); y.set_has_battery(true); y.set_charging(false); y.set_eco_on(true);
            y.set_bat_time("About 9 h 40 min left".into());
            y.set_bat_current("Using 182 mA".into());
            y.set_bat_health("Not reported by this battery".into());
            y.set_bat_cycles("3.4 since Cheip OS was installed".into());
            y.set_saver_auto(15); y.set_low_warn(15);
            y.set_cpu_clock("787 MHz now, top 787 MHz".into());
            y.set_gpu_clock("200 MHz now, top 320 MHz".into());
            y.set_cores("2 of 4 on".into());
            y.set_mem_used(352); y.set_mem_total(737); y.set_swap_used(146); y.set_swap_total(1105);
        }
        set.invoke_open_page("nightlight".into());
        ctx.advance(300);
        set.invoke_row_toggled("p:nightlight".into(), true);
        ctx.advance(600);
        eprintln!("night-alpha after switch: {}", ui.global::<Sys>().get_night_alpha());
        ctx.shot("settings-nightlight-on");
        ui.global::<Shell>().set_controls_open(true);
        ctx.advance(600);
        ui.global::<Sys>().set_qs_edit(true);
        ctx.advance(400);
        ctx.shot("qs-edit");
        ui.global::<Sys>().invoke_qs_remove("torcia".into());
        ctx.advance(400);
        ctx.shot("qs-edit-removed");
        ui.global::<Sys>().invoke_qs_reset();
        ui.global::<Sys>().set_qs_edit(false);
        ui.global::<Shell>().set_controls_open(false);
        ctx.advance(600);
        set.invoke_row_toggled("p:nightlight".into(), false);
        ctx.advance(300);
        set.invoke_open_page("lockscreen".into());
        ctx.advance(300);
        set.invoke_row_clicked("opt:lock_left".into());
        ctx.advance(500);
        ctx.shot("settings-choice-sheet");
        set.set_choice_open(false);
        ctx.advance(400);
        set.invoke_open_page("battery".into());
        ctx.advance(700);
        ctx.shot("settings-battery");
        set.invoke_open_page("system".into());
        ctx.advance(700);
        ctx.shot("settings-system");
        ui.global::<Sys>().set_mem_used(352);
        set.invoke_open_page("style".into());
        ctx.advance(700);
        ctx.shot("settings-style");
        ui.global::<Sys>().set_android_ready(false);
        ui.global::<Sys>().set_android_state("Not set up yet. Set up downloads Android for the apps, about 600 MB over Wi-Fi".into());
        set.invoke_open_page("android".into());
        ctx.advance(700);
        ctx.shot("settings-android");
        ui.global::<Sys>().set_android_state("Downloading Android: 212 of 598 MB".into());
        ui.global::<Sys>().set_android_phase("download".into());
        ui.global::<Sys>().set_android_progress(212.0 / 598.0);
        ctx.advance(300);
        ctx.shot("settings-android-download");
        shell.invoke_close_app();
        ctx.advance(800);
        cheip_shell::ctl_store::push(&ui);
        let g = ui.global::<StoreG>();
        let mk = |id: &str, name: &str, sum: &str, action: &str, busy: bool, p: f32| StoreItem {
            id: id.into(), glyph: "".into(), name: name.into(), summary: sum.into(),
            category: (match id { "com.aurora.store" => "Stores", "org.schabi.newpipe" | "org.videolan.vlc" => "Video", "app.organicmaps" => "Maps", "org.telegram.messenger" => "Chat", _ => "Podcasts" }).into(),
            version: "".into(), size: "18 MB".into(),
            icon: slint::Image::default(), has_icon: false, action: action.into(), busy, progress: p, fixed: false,
        };
        g.set_apps(slint::ModelRc::new(slint::VecModel::from(vec![
            mk("com.aurora.store", "Aurora Store", "Apps from Google Play, without a Google account", "Install", false, 0.0),
            mk("org.schabi.newpipe", "NewPipe", "Lightweight YouTube frontend", "Downloading 12 MB of 18 MB", true, 0.66),
            mk("org.videolan.vlc", "VLC", "Plays every video and music file", "Open", false, 0.0),
            mk("app.organicmaps", "Organic Maps", "Offline maps for travellers", "Install", false, 0.0),
            mk("org.telegram.messenger", "Telegram FOSS", "Fast and secure messaging", "Install", false, 0.0),
            mk("de.danoeh.antennapod", "AntennaPod", "Podcast player", "Install", false, 0.0),
        ])));
        let ups = vec![
            mk("org.videolan.vlc", "VLC", "Plays every video and music file", "Update", false, 0.0),
            mk("org.schabi.newpipe", "NewPipe", "Lightweight YouTube frontend", "Updating…", true, 0.9),
            mk("app.organicmaps", "Organic Maps", "Offline maps for travellers", "Waiting…", true, 0.0),
        ];
        g.set_updates(slint::ModelRc::new(slint::VecModel::from(ups)));
        open("store");
        ctx.advance(900);
        ctx.shot("store-apps");
        g.set_updates_open(true);
        ctx.advance(900);
        ctx.shot("store-updates");
        g.set_updates(slint::ModelRc::new(slint::VecModel::from(Vec::<StoreItem>::new())));
        ctx.advance(300);
        ctx.shot("store-updates-none");
        g.set_updates_open(false);
        ctx.advance(600);
        // search
        g.set_query("v".into());
        g.set_results(slint::ModelRc::new(slint::VecModel::from(vec![
            mk("org.videolan.vlc", "VLC", "Plays every video and music file", "Open", false, 0.0),
            mk("app.organicmaps", "Organic Maps", "Offline maps for travellers", "Install", false, 0.0),
        ])));
        ctx.advance(400);
        ctx.shot("store-search");
        g.set_query("zzz".into());
        g.set_results(slint::ModelRc::new(slint::VecModel::from(Vec::<StoreItem>::new())));
        ctx.advance(300);
        ctx.shot("store-search-empty");
        g.set_query("".into());
        // the app page, with three sample screenshots
        let shot_img = |hue: u8| {
            let (w, h) = (150u32, 300u32);
            let mut buf = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(w, h);
            for (i, px) in buf.make_mut_slice().iter_mut().enumerate() {
                let y = (i as u32 / w) * 255 / h;
                *px = slint::Rgb8Pixel { r: hue, g: (40 + y / 3) as u8, b: (220 - y / 2) as u8 };
            }
            slint::Image::from_rgb8(buf)
        };
        g.set_detail(mk("org.videolan.vlc", "VLC", "Plays every video and music file", "Open", false, 0.0));
        g.set_detail_meta("Version 3.6.2  ·  38 MB  ·  VideoLAN  ·  GPL-2.0  ·  Updated 12 Nov 2026".into());
        g.set_detail_desc("VLC is a free and open source cross-platform multimedia player that plays most multimedia files, discs, devices and network streams. Subtitles, chapters, equalizer, picture in picture and audio boost included.".into());
        g.set_detail_shots(slint::ModelRc::new(slint::VecModel::from(vec![shot_img(240), shot_img(120), shot_img(30)])));
        g.set_detail_open(true);
        ctx.advance(900);
        ctx.shot("store-detail");
        g.set_detail(mk("app.organicmaps", "Organic Maps", "Offline maps for travellers", "Downloading 9 MB of 21 MB", true, 0.43));
        g.set_detail_desc("Detailed offline maps for hiking, cycling and driving, with search and turn by turn directions. No ads, no tracking.".into());
        g.set_detail_meta("Version 2026.11  ·  21 MB  ·  Organic Maps  ·  Apache-2.0".into());
        g.set_detail_shots(slint::ModelRc::new(slint::VecModel::from(Vec::<slint::Image>::new())));
        ctx.advance(400);
        ctx.shot("store-detail-busy");
        g.set_detail_open(false);
        ctx.advance(600);
        g.set_tab(1);
        ctx.advance(400);
        ctx.shot("store-linux");
        g.set_tab(2);
        ctx.advance(400);
        ctx.shot("store-system");
        g.invoke_search("ra".into());
        ctx.advance(400);
        ctx.shot("store-search");
        g.invoke_search("".into());
        cheip_shell::ctl_store::open_detail(&ui, "sys:weather");
        ctx.advance(800);
        ctx.shot("store-system-detail");
        g.set_detail_open(false);
        ctx.advance(600);
        ui.global::<AppOpts>().invoke_show("weather".into());
        ctx.advance(400);
        ctx.shot("app-options");
        ui.global::<AppOpts>().set_open(false);
        ctx.advance(600);
        shell.invoke_close_app();
        ctx.advance(800);
        open("phone");
        ctx.advance(900);
        ui.global::<Phone>().set_tab(std::env::var("CHEIP_PHONE_TAB").ok().and_then(|v| v.parse().ok()).unwrap_or(2));
        ctx.advance(400);
        ctx.shot("phone-contacts");
        tap(273.0, 516.0);
        ctx.advance(600);
        ctx.shot("phone-new-contact");
        let (cx, cy) = std::env::var("CHEIP_CHIP").ok().and_then(|v| { let mut i = v.split(','); Some((i.next()?.parse().ok()?, i.next()?.parse().ok()?)) }).unwrap_or((70.0f32, 200.0f32));
        tap(cx, cy);
        ctx.advance(600);
        ctx.shot("phone-country");
        shell.invoke_close_app();
        ctx.advance(800);
        open("messages");
        ctx.advance(900);
        tap(275.0, 588.0);
        ctx.advance(600);
        ctx.shot("messages-new");
        // every Cheip app with its gear, and the options of a few
        if let Ok(mut o) = cheip_shell::controller::OPTIONAL_ON.lock() {
            o.extend(["2048", "tower", "weather", "music", "radio"].map(String::from));
        }
        cheip_shell::ctl_audio::preview(&ui);
        for app in ["camera", "clock", "notes", "calculator", "calendar", "files", "store", "detox", "music", "2048", "tower"] {
            shell.invoke_close_app();
            ctx.advance(500);
            open(app);
            ctx.advance(900);
            ctx.shot(&format!("app-{app}"));
            if app == "calendar" {
                tap(180.0, 490.0);
                ctx.advance(700);
                ctx.shot("calendar-edit");
                tap(330.0, 140.0);
                ctx.advance(200);
                tap(180.0, 100.0);
                ctx.advance(600);
                ui.global::<Cal>().invoke_select(10);
                ctx.advance(400);
                ctx.shot("calendar-empty-day");
                tap(304.0, 584.0);
                ctx.advance(700);
                ctx.shot("calendar-new");
                tap(180.0, 100.0);
                ctx.advance(600);
            }
        }
        for app in ["phone", "browser", "store"] {
            ui.global::<AppOpts>().invoke_show(app.into());
            ctx.advance(600);
            ctx.shot(&format!("options-{app}"));
            ui.global::<AppOpts>().set_open(false);
            ctx.advance(400);
        }
        shell.invoke_close_app();
        ctx.advance(600);
        open("settings");
        ctx.advance(900);
        ui.global::<Settings>().invoke_open_page("devices".into());
        ctx.advance(700);
        ctx.shot("settings-usb");
        let d = |m: &str, n: &str, p: bool, c: bool| cheip_shell::system::BtDev { mac: m.into(), name: n.into(), paired: p, connected: c };
        cheip_shell::ctl_settings::demo_bt(
            &ui,
            vec![
                d("11:22:33:44:55:66", "JBL Flip 4", true, true),
                d("22:33:44:55:66:77", "Car audio", true, false),
                d("33:44:55:66:77:88", "Sony WH-1000XM3", false, false),
            ],
        );
        ctx.advance(700);
        ctx.shot("settings-bluetooth");
        // an outside app opening: the Cheip loader, then its first start note
        shell.invoke_close_app();
        ctx.advance(500);
        open("browser");
        shell.set_wl_app(true);
        shell.set_wl_has_frame(false);
        shell.set_wl_status("Opening…".into());
        ctx.advance(450);
        ctx.shot("app-opening");
        shell.set_wl_status("Starting Android. The first time today takes a minute or two".into());
        ctx.advance(900);
        ctx.shot("app-opening-android");
        return;
    }

    if splash {
        ui.global::<Style>().invoke_set_wallpaper(1);
        for (ms, name) in [(150u64, "boot-1"), (450, "boot-2"), (900, "boot-3"), (1700, "boot-4"), (700, "boot-5")] {
            ctx.advance(ms);
            ctx.shot(name);
        }
        return;
    }
    ctx.advance(600);
    if std::env::var("CHEIP_EMPTY").is_ok() {
        use cheip_shell::{Msg, Notes, Phone};
        ui.global::<Phone>().set_recents(Default::default());
        ui.global::<Phone>().set_contacts(Default::default());
        ui.global::<Msg>().set_threads(Default::default());
        ui.global::<Notes>().set_notes(Default::default());
        for (app, tab, name) in [("phone", 1, "empty-recents"), ("phone", 2, "empty-contacts"), ("messages", 0, "empty-messages"), ("notes", 0, "empty-notes")] {
            open(app);
            ctx.advance(700);
            if app == "phone" { ui.global::<Phone>().set_tab(tab); ctx.advance(200); }
            ctx.shot(name);
            shell.invoke_close_app();
            ctx.advance(600);
        }
        return;
    }
    // CHEIP_CHROME: the system around the apps (shade, three buttons) at
    // this size, for landscape and tablet checks
    if std::env::var("CHEIP_CHROME").is_ok() {
        ctx.advance(600);
        ctx.shot("chrome-lock");
        shell.invoke_unlock();
        ctx.advance(900);
        ctx.shot("chrome-home");
        shell.set_controls_open(true);
        ctx.advance(900);
        ctx.shot("chrome-shade");
        shell.set_controls_open(false);
        ctx.advance(900);
        ui.global::<Sys>().set_nav_buttons(true);
        ctx.advance(300);
        ctx.shot("chrome-home-buttons");
        open("settings");
        ctx.advance(900);
        ctx.shot("chrome-app-buttons");
        // the keyboard over an app (as for an outside app's field), with
        // two copied texts in the clipboard
        ui.global::<cheip_shell::Kbd>().set_clips(slint::ModelRc::new(slint::VecModel::from(vec![slint::SharedString::from("cheipstudio.org"), slint::SharedString::from("See you at 8")])));
        shell.set_wl_app(true);
        shell.set_wl_kb(true);
        ctx.advance(500);
        ctx.shot("chrome-keyboard");
        shell.set_wl_kb(false);
        shell.set_wl_app(false);
        ctx.advance(300);
        shell.invoke_close_app();
        ctx.advance(700);
        shell.set_screen(ScreenId::Switcher);
        ctx.advance(900);
        ctx.shot("chrome-switcher");
        shell.set_screen(ScreenId::Home);
        return;
    }
    // CHEIP_ALLAPPS: every system app's first screen (with CHEIP_W/CHEIP_H for
    // landscape and tablet layouts)
    if let Ok(list) = std::env::var("CHEIP_ALLAPPS") {
        if let Ok(mut o) = cheip_shell::controller::OPTIONAL_ON.lock() {
            o.extend(["2048", "tower", "weather", "music", "radio"].map(String::from));
        }
        cheip_shell::ctl_audio::preview(&ui);
        let all = ["settings", "files", "store", "weather", "phone", "messages", "browser", "clock", "calendar", "notes", "calculator", "camera", "music", "radio", "detox", "2048", "tower"];
        for a in all.iter().filter(|a| list.is_empty() || list == "1" || list.split(',').any(|x| x == **a)) {
            open(a);
            ctx.advance(900);
            ctx.shot(&format!("all-{a}"));
            shell.invoke_close_app();
            ctx.advance(700);
        }
        return;
    }
    // CHEIP_APPS: the built-in apps' newer screens (notes checklists, files
    // selection, phone, messages, storage), quickly, for a layout check
    if std::env::var("CHEIP_APPS").is_ok() {
        use slint::platform::PointerEventButton as B;
        let press = |x: f32, y: f32| window.dispatch_event(WindowEvent::PointerPressed { position: slint::LogicalPosition::new(x, y), button: B::Left });
        let release = |x: f32, y: f32| window.dispatch_event(WindowEvent::PointerReleased { position: slint::LogicalPosition::new(x, y), button: B::Left });
        let only = std::env::var("CHEIP_APPS").unwrap_or_default();
        let want = |a: &str| only.is_empty() || only == "1" || only.split(',').any(|x| x == a);
        if want("notes") {
            open("notes");
            ctx.advance(800);
            ctx.shot("apps-notes");
            press(90.0, 200.0); release(90.0, 200.0);
            ctx.advance(800);
            ctx.shot("apps-notes-checklist");
            shell.invoke_close_app();
            ctx.advance(600);
        }
        if want("files") {
            open("files");
            ctx.advance(800);
            ui.global::<cheip_shell::Files>().invoke_open_storage();
            ctx.advance(500);
            ctx.shot("apps-files-folder");
            press(120.0, 125.0);
            ctx.advance(700);
            release(120.0, 125.0);
            ctx.advance(300);
            press(120.0, 189.0); release(120.0, 189.0);
            ctx.advance(400);
            ctx.shot("apps-files-select");
            ui.global::<cheip_shell::Files>().set_busy(true);
            ui.global::<cheip_shell::Files>().set_busy_label("Copying 2 items".into());
            ctx.advance(300);
            ctx.shot("apps-files-busy");
            ui.global::<cheip_shell::Files>().set_busy(false);
            ui.global::<cheip_shell::Files>().invoke_clip("move".into());
            ui.global::<cheip_shell::Files>().set_status("2 items copied".into());
            ctx.advance(400);
            ctx.shot("apps-files-paste");
            ui.global::<cheip_shell::Files>().invoke_cancel_clip();
            shell.invoke_close_app();
            ctx.advance(600);
        }
        if want("phone") {
            use cheip_shell::Phone;
            open("phone");
            ctx.advance(800);
            ui.global::<Phone>().set_tab(0);
            ui.global::<Phone>().set_dial("448".into());
            ui.global::<Phone>().invoke_dial_search("448".into());
            ctx.advance(300);
            ctx.shot("apps-phone-keypad");
            ui.global::<Phone>().set_dial("".into());
            ui.global::<Phone>().set_tab(1);
            ctx.advance(300);
            ctx.shot("apps-phone-recents");
            press(150.0, 170.0); release(150.0, 170.0);
            ctx.advance(600);
            ctx.shot("apps-phone-sheet");
            ui.global::<Phone>().set_tab(2);
            ctx.advance(600);
            ctx.shot("apps-phone-contacts");
            ui.global::<Phone>().invoke_call("+393331234567".into());
            ctx.advance(700);
            ui.global::<Phone>().set_call_muted(true);
            ctx.advance(300);
            ctx.shot("apps-phone-call");
            ui.global::<Phone>().invoke_hangup();
            ctx.advance(600);
            shell.invoke_close_app();
            ctx.advance(600);
        }
        if want("messages") {
            open("messages");
            ctx.advance(800);
            ctx.shot("apps-messages");
            press(150.0, 136.0); release(150.0, 136.0);
            ctx.advance(800);
            ctx.shot("apps-messages-thread");
            shell.invoke_close_app();
            ctx.advance(600);
        }
        if want("storage") {
            open("settings");
            ctx.advance(800);
            ui.global::<cheip_shell::Settings>().set_page("storage".into());
            ui.global::<cheip_shell::Settings>().invoke_storage_scan();
            ctx.advance(800);
            ctx.shot("apps-storage");
        }
        return;
    }
    if std::env::var("CHEIP_SETUP").is_ok() {
        let g = ui.global::<cheip_shell::Setup>();
        g.set_show(true);
        for step in [0, 5, 1, 2] {
            g.set_step(step);
            ctx.advance(500);
            ctx.shot(&format!("setup-{step}"));
        }
        g.set_step(5);
        ctx.advance(300);
        cheip_shell::ctl_clock::open_zone_picker(&ui);
        ctx.advance(700);
        ctx.shot("setup-zone-list");
        ui.global::<cheip_shell::Clock>().set_city_picking(false);
        g.set_show(false);
        shell.invoke_unlock();
        ctx.advance(500);
        ui.global::<cheip_shell::Settings>().invoke_open_page("datetime".into());
        open("settings");
        ctx.advance(900);
        ctx.shot("settings-datetime");
        return;
    }
    ctx.advance(600);
    // CHEIP_SITE: the website gallery. Only what the Lumia runs today: no Wi-Fi or cell icons
    // CHEIP_OPENTEST: open one app, close it, open another: the second must grow from its own icon
    if std::env::var("CHEIP_OPENTEST").is_ok() {
        shell.invoke_unlock();
        ctx.advance(900);
        shell.invoke_open_app("clock".into(), 260.0, 120.0, 56.0);
        ctx.advance(600);
        shell.invoke_close_app();
        ctx.advance(600);
        shell.invoke_open_app("files".into(), 30.0, 120.0, 56.0);
        ctx.shot("open-0");
        for ms in [16u64, 60, 100, 150] {
            ctx.advance(ms);
            ctx.shot(&format!("open-{ms}"));
        }
        return;
    }
    // CHEIP_NIGHT: the screens changed in 0.4.75
    if std::env::var("CHEIP_NIGHT").is_ok() {
        shell.invoke_unlock();
        ctx.advance(900);
        ctx.shot("home");
        let clk = ui.global::<cheip_shell::Clock>();
        clk.set_timer_state(1);
        clk.set_timer_label("4:32".into());
        clk.set_next_alarm("Mon 07:00".into());
        shell.set_controls_open(true);
        ctx.advance(900);
        ctx.shot("controls");
        shell.set_controls_open(false);
        clk.set_timer_state(0);
        ctx.advance(600);
        shell.invoke_open_app("calendar".into(), 100.0, 300.0, 56.0);
        ctx.advance(900);
        ctx.shot("calendar");
        shell.invoke_close_app();
        ctx.advance(600);
        clk.set_tab(1);
        shell.invoke_open_app("clock".into(), 100.0, 300.0, 56.0);
        ctx.advance(900);
        ctx.shot("worldclock");
        clk.invoke_city_add();
        ctx.advance(600);
        ctx.shot("citypicker");
        clk.set_city_picking(false);
        shell.invoke_close_app();
        ctx.advance(600);
        let g = ui.global::<cheip_shell::Setup>();
        g.set_show(true);
        for step in 1..3 {
            g.set_step(step);
            ctx.advance(600);
            ctx.shot(&format!("setup-{step}"));
        }
        return;
    }
    // CHEIP_SWTEST: the app switcher and a password field
    if std::env::var("CHEIP_SWTEST").is_ok() {
        shell.invoke_unlock();
        ctx.advance(900);
        for (a, mb) in [("files", 38), ("notes", 21), ("calculator", 9)] {
            cheip_shell::ctl_mem::seed(a, mb);
        }
        for a in ["clock", "files", "settings", "calculator", "notes"] {
            shell.invoke_open_app(a.into(), 100.0, 300.0, 56.0);
            ctx.advance(600);
            shell.invoke_close_app();
            ctx.advance(500);
        }
        cheip_shell::ctl_mem::mark_killed("files");
        ui.global::<cheip_shell::Sys>().set_mem_used(782);
        ui.global::<cheip_shell::Sys>().set_mem_total(1024);
        shell.set_screen(ScreenId::Switcher);
        ctx.advance(900);
        ctx.shot("switcher");
        shell.invoke_close_recent("notes".into());
        ctx.advance(300);
        ctx.shot("switcher-freed");
        shell.set_screen(ScreenId::Home);
        ctx.advance(900);
        // a folder: the second app dropped on the first
        shell.invoke_merge_apps(1, 0);
        ctx.advance(600);
        shell.invoke_merge_apps(1, 0);
        ctx.advance(600);
        ctx.shot("home-folder");
        let first = shell.get_apps().row_data(0).map(|a| a.id).unwrap_or_default();
        shell.invoke_open_folder(first);
        ctx.advance(800);
        ctx.shot("folder-open");
        shell.set_folder_open(false);
        ctx.advance(400);
        // the big widget
        ui.global::<cheip_shell::Sys>().set_w_hero(true);
        ctx.advance(700);
        ctx.shot("home-hero");
        shell.set_edit_mode(true);
        ctx.advance(300);
        ui.global::<cheip_shell::Sys>().set_hero_sheet(true);
        ctx.advance(600);
        ctx.shot("hero-sheet");
        ui.global::<cheip_shell::Sys>().set_hero_sheet(false);
        shell.set_edit_mode(false);
        ctx.advance(400);
        // two volume bars while music plays
        ui.global::<cheip_shell::Sys>().set_media_active(true);
        ui.global::<cheip_shell::Sys>().set_media_volume(0.7);
        shell.set_volume_hud(true);
        ctx.advance(600);
        ctx.shot("volume-two");
        shell.set_volume_hud(false);
        cheip_shell::controller::toast(&ui, "File transfer on: the computer sees the phone");
        ctx.advance(600);
        ctx.shot("snackbar");
        ctx.advance(3000);
        // Battery page
        shell.invoke_open_app("settings".into(), 100.0, 300.0, 56.0);
        ctx.advance(900);
        ui.global::<cheip_shell::Settings>().invoke_open_page("battery".into());
        ctx.advance(300);
        cheip_shell::ctl_battery::demo(&ui);
        ctx.advance(600);
        ctx.shot("battery");
        ui.global::<cheip_shell::Sys>().set_standby_sheet(true);
        ctx.advance(600);
        ctx.shot("battery-standby");
        ui.global::<cheip_shell::Sys>().set_standby_sheet(false);
        shell.invoke_close_app();
        ctx.advance(600);
        // Detox on the lock screen
        ui.global::<DetoxG>().set_active(true);
        shell.set_screen(ScreenId::Lock);
        ctx.advance(900);
        ctx.shot("lock-detox");
        return;
    }
    if std::env::var("CHEIP_SITE").is_ok() {
        let sys = ui.global::<cheip_shell::Sys>();
        sys.set_has_wifi(false);
        sys.set_has_cell(false);
        sys.set_wifi_on(false);
        let style = ui.global::<Style>();
        style.invoke_set_icon_pack(0);
        style.invoke_set_icon_shape(2);
        style.invoke_set_wallpaper(1);
        ctx.advance(800);
        ctx.shot("lock");
        shell.invoke_unlock();
        ctx.advance(900);
        for w in 0..5 {
            style.invoke_set_wallpaper(w);
            ctx.advance(900);
            ctx.shot(&format!("wp{w}"));
        }
        for (pack, wp) in [(1, 4), (2, 2), (3, 0), (3, 3)] {
            style.invoke_set_wallpaper(wp);
            style.invoke_set_icon_pack(pack);
            ctx.advance(900);
            ctx.shot(&format!("pack{pack}-wp{wp}"));
        }
        style.invoke_set_icon_pack(0);
        for shape in [0, 1, 3, 4] {
            style.invoke_set_icon_shape(shape);
            ctx.advance(700);
            ctx.shot(&format!("shape{shape}"));
        }
        style.invoke_set_icon_shape(2);
        style.invoke_set_wallpaper(1);
        ctx.advance(800);
        shell.set_controls_open(true);
        ctx.advance(900);
        ctx.shot("controls");
        shell.set_controls_open(false);
        ctx.advance(700);
        open("settings");
        ctx.advance(800);
        ctx.shot("settings");
        set.invoke_open_page("style".into());
        ctx.advance(700);
        ctx.shot("style");
        set.invoke_open_page("".into());
        shell.invoke_close_app();
        ctx.advance(600);
        cheip_shell::ctl_files::index(&ui, &st, false);
        open("files");
        ctx.advance(800);
        let files = ui.global::<Files>();
        files.invoke_open_category("downloads".into());
        ctx.advance(300);
        let i = st.borrow().fx.list.iter().position(|e| e.name.ends_with(".apk")).unwrap_or(0) as i32;
        files.invoke_open(i);
        ctx.advance(900);
        ctx.shot("apk-sheet");
        files.set_apk_shown(false);
        files.invoke_open_category("images".into());
        {
            let list = st.borrow().fx.list.clone();
            let res = cheip_shell::ctl_files::build_meta(&list);
            let mut s = st.borrow_mut();
            cheip_shell::ctl_files::apply_meta(&ui, &mut s, res);
        }
        ctx.advance(400);
        ctx.shot("gallery");
        shell.invoke_close_app();
        ctx.advance(600);
        for (app, name) in [("clock", "clock"), ("calendar", "calendar"), ("calculator", "calculator"), ("notes", "notes")] {
            open(app);
            ctx.advance(900);
            ctx.shot(name);
            shell.invoke_close_app();
            ctx.advance(600);
        }
        style.invoke_set_theme(1);
        style.invoke_set_wallpaper(0);
        ctx.advance(900);
        ctx.shot("light-home");
        open("settings");
        ctx.advance(800);
        ctx.shot("light-settings");
        return;
    }
    if std::env::var("CHEIP_M3").is_ok() {
        let style = ui.global::<Style>();
        let clock = ui.global::<Clock>();
        style.invoke_set_wallpaper(1);
        ctx.advance(800);
        ctx.shot("m3-lock");
        if std::env::var("CHEIP_APK").is_ok() {
            shell.invoke_unlock();
            cheip_shell::ctl_files::index(&ui, &st, false);
            open("files");
            ctx.advance(800);
            let files = ui.global::<Files>();
            files.invoke_open_category("downloads".into());
            ctx.advance(300);
            ctx.shot("apk-downloads");
            let i = st.borrow().fx.list.iter().position(|e| e.name.ends_with(".apk")).unwrap_or(0) as i32;
            files.invoke_open(i);
            ctx.advance(900);
            ctx.shot("apk-sheet");
            files.invoke_apk_install();
            ctx.advance(400);
            ctx.shot("apk-installing");
            ctx.advance(1000);
            ctx.advance(800);
            ctx.shot("apk-done");
            files.set_apk_shown(false);
            shell.invoke_close_app();
            ctx.advance(800);
            ctx.shot("apk-home");
            return;
        }
        shell.invoke_unlock();
        ctx.advance(900);
        ctx.shot("m3-home");
        shell.set_controls_open(true);
        ctx.advance(900);
        ctx.shot("m3-controls");
        shell.set_controls_open(false);
        ctx.advance(700);
        open("settings");
        ctx.advance(800);
        ctx.shot("m3-settings");
        // Settings search: results from every page
        set.set_query("bright".into());
        set.invoke_search("bright".into());
        ctx.advance(500);
        ctx.shot("m3-settings-search");
        set.set_query("".into());
        set.invoke_search("".into());
        ctx.advance(300);
        set.invoke_open_page("style".into());
        ctx.advance(700);
        ctx.shot("m3-style");
        set.invoke_open_page("display".into());
        ctx.advance(700);
        ctx.shot("m3-display");
        set.invoke_open_page("".into());
        shell.invoke_close_app();
        ctx.advance(600);
        open("clock");
        ctx.advance(800);
        ctx.shot("m3-alarms");
        clock.set_city_mode(0);
        clock.invoke_city_choose("Tokyo".into());
        clock.invoke_city_choose("New York".into());
        clock.set_tab(1);
        ctx.advance(500);
        ctx.shot("m3-worldclock");
        clock.set_tab(2);
        clock.set_timer_input("500".into());
        ctx.advance(500);
        ctx.shot("m3-timer-input");
        clock.invoke_timer_start();
        ctx.advance(400);
        std::thread::sleep(std::time::Duration::from_millis(1300));
        ctx.advance(200);
        ctx.shot("m3-timer");
        clock.invoke_timer_reset();
        clock.set_tab(3);
        clock.invoke_sw_toggle();
        std::thread::sleep(std::time::Duration::from_millis(700));
        clock.invoke_sw_lap();
        std::thread::sleep(std::time::Duration::from_millis(900));
        ctx.advance(300);
        ctx.shot("m3-stopwatch");
        clock.invoke_sw_toggle();
        clock.set_ring_kind("alarm".into());
        clock.set_ring_label("Work".into());
        clock.set_ring_time("07:00".into());
        clock.set_ringing(true);
        ctx.advance(800);
        ctx.shot("m3-ringing");
        clock.set_ringing(false);
        shell.invoke_close_app();
        ctx.advance(700);
        // Tema chiaro e altro sfondo
        style.invoke_set_theme(1);
        style.invoke_set_wallpaper(0);
        ctx.advance(800);
        ctx.shot("m3-home-light");
        shell.set_controls_open(true);
        ctx.advance(900);
        ctx.shot("m3-controls-light");
        shell.set_controls_open(false);
        ctx.advance(700);
        open("settings");
        ctx.advance(800);
        ctx.shot("m3-settings-light");
        set.invoke_open_page("".into());
        shell.invoke_close_app();
        ctx.advance(600);
        open("clock");
        clock.set_tab(0);
        ctx.advance(800);
        ctx.shot("m3-alarms-light");
        shell.invoke_close_app();
        ctx.advance(600);
        style.invoke_set_icon_pack(1);
        style.invoke_set_icon_shape(1);
        style.invoke_set_wallpaper(2);
        ctx.advance(800);
        ctx.shot("m3-home-colorful");
        style.invoke_set_theme(0);
        style.invoke_set_icon_pack(0);
        style.invoke_set_icon_shape(3);
        style.invoke_set_wallpaper(3);
        ctx.advance(800);
        ctx.shot("m3-home-bloom");
        return;
    }
    ctx.shot("blocco");

    shell.invoke_unlock();
    ctx.advance(800);
    ctx.shot("home");
    if std::env::var("CHEIP_BATTERY").is_ok() {
        let sys = ui.global::<Sys>();
        for (n, lv, ch, eco) in [("78", 78, false, false), ("100", 100, false, false), ("54c", 54, true, false), ("12", 12, false, false), ("40s", 40, false, true), ("5c", 5, true, false)] {
            sys.set_battery(lv); sys.set_charging(ch); sys.set_eco_on(eco);
            ctx.advance(900);
            ctx.shot(&format!("bat-{n}"));
        }
        return;
    }

    shell.set_searching(true);
    ctx.advance(300);
    ctx.shot("ricerca");
    shell.set_searching(false);

    shell.invoke_open_app("phone".into(), 152.0, 530.0, 48.0);
    ctx.advance(80);
    ctx.shot("apertura-app");
    ctx.advance(700);
    ui.global::<Phone>().set_dial("3331234".into());
    ctx.advance(400);
    ctx.shot("telefono");
    ui.global::<Phone>().set_dial("".into());
    ui.global::<Phone>().set_tab(1);
    ctx.advance(200);
    ctx.shot("telefono-recenti");
    ui.global::<Phone>().invoke_call("+393331234567".into());
    ctx.advance(700);
    ctx.shot("chiamata");
    ui.global::<Phone>().set_call_pad(true);
    ui.global::<Phone>().set_call_tones("1#".into());
    ctx.advance(500);
    ctx.shot("chiamata-tastierino");
    ui.global::<Phone>().set_call_pad(false);
    ui.global::<Phone>().invoke_hangup();
    ctx.advance(700);

    shell.invoke_close_app();
    ctx.advance(600);
    open("messages");
    ctx.advance(700);
    ctx.shot("messaggi");
    ui.global::<Msg>().invoke_open_thread("+393331234567".into());
    ctx.advance(300);
    ctx.shot("conversazione");
    ui.global::<Msg>().invoke_close_thread();

    // Cheip Web: the native bar, address field, tabs and menu (the page
    // itself is WebKit's, its screenshots come from the browser test in CI)
    shell.invoke_close_app();
    ctx.advance(600);
    {
        let w = ui.global::<WebG>();
        w.set_url("https://en.wikipedia.org/wiki/Nokia_Lumia_735".into());
        w.set_host("en.wikipedia.org".into());
        w.set_title("Nokia Lumia 735".into());
        w.set_loading(true);
        w.set_progress(0.6);
        w.set_can_back(true);
        let t = |a: &str, h: &str| WebTab { title: a.into(), host: h.into(), url: format!("https://{h}/").into() };
        w.set_tabs(slint::ModelRc::new(slint::VecModel::from(vec![t("Nokia Lumia 735", "en.wikipedia.org"), t("Cheip OS", "cheipstudio-cmyk.github.io"), t("Weather in Sesto Calende", "html.duckduckgo.com")])));
        w.set_cur(0);
        w.set_suggestions(slint::ModelRc::new(slint::VecModel::from(vec![
            WebTab { title: "lumia".into(), host: "Search".into(), url: "".into() },
            t("Nokia Lumia 735", "en.wikipedia.org"),
            t("Lumia 735 specs", "gsmarena.com"),
        ])));
    }
    open("browser");
    ctx.advance(900);
    ctx.shot("browser");
    ui.global::<WebG>().set_menu_open(true);
    ctx.advance(600);
    ctx.shot("browser-menu");
    ui.global::<WebG>().set_menu_open(false);
    ui.global::<WebG>().set_tabs_open(true);
    ctx.advance(600);
    ctx.shot("browser-tabs");
    ui.global::<WebG>().set_tabs_open(false);
    ui.global::<WebG>().set_editing(true);
    ctx.advance(800);
    ctx.shot("browser-address");
    ui.global::<WebG>().set_editing(false);
    // games and weather (added from the Store)
    if let Ok(mut o) = cheip_shell::controller::OPTIONAL_ON.lock() {
        o.extend(["2048".to_string(), "tower".to_string(), "weather".to_string()]);
    }
    if let Ok(mut o) = cheip_shell::controller::OPTIONAL_ON.lock() {
        o.extend(["music".to_string(), "radio".to_string()]);
    }
    cheip_shell::ctl_audio::preview(&ui);
    for app in ["music", "radio"] {
        shell.invoke_close_app();
        ctx.advance(500);
        open(app);
        ctx.advance(900);
        ctx.shot(app);
    }
    ui.global::<Audio>().set_full(true);
    ctx.advance(600);
    ctx.shot("now-playing");
    ui.global::<Audio>().set_full(false);
    cheip_shell::ctl_weather::preview(&ui);
    shell.invoke_close_app();
    ctx.advance(500);
    open("weather");
    ctx.advance(300);
    ui.global::<Weather>().set_adding(false);
    ui.global::<Weather>().set_loading(false);
    cheip_shell::ctl_weather::preview(&ui);
    ctx.advance(900);
    ctx.shot("weather");
    // 2048: a few moves, then the frame in the middle of a slide
    shell.invoke_close_app();
    ctx.advance(500);
    for d in [0, 2, 1, 3, 0, 2, 0, 2, 1, 2] {
        ui.global::<Games>().invoke_tw_swipe(d);
        ctx.advance(300);
    }
    open("2048");
    ctx.advance(900);
    ctx.shot("2048");
    ui.global::<Games>().invoke_tw_swipe(3);
    ctx.advance(60);
    ctx.shot("2048-move");
    ctx.advance(600);
    // Tower: start screen, a tower in progress, the end
    shell.invoke_close_app();
    ctx.advance(500);
    open("tower");
    ctx.advance(900);
    ctx.shot("tower-start");
    cheip_shell::ctl_games::preview_tower(&ui, 11);
    ctx.advance(900);
    ctx.shot("tower");
    ui.global::<Games>().invoke_tower_tap();
    ctx.advance(250);
    ctx.shot("tower-cut");
    ctx.advance(900);
    shell.invoke_close_app();
    ctx.advance(600);
    cheip_shell::ctl_files::index(&ui, &st, false);
    open("files");
    ctx.advance(700);
    ctx.shot("files");
    let files = ui.global::<Files>();
    let meta = |cat: &str| {
        files.invoke_open_category(cat.into());
        let list = st.borrow().fx.list.clone();
        let res = cheip_shell::ctl_files::build_meta(&list);
        let mut s = st.borrow_mut();
        cheip_shell::ctl_files::apply_meta(&ui, &mut s, res);
    };
    meta("images");
    ctx.advance(300);
    ctx.shot("gallery");
    files.invoke_open(3);
    ctx.advance(300);
    ctx.shot("photo");
    files.invoke_close_viewer();
    meta("videos");
    ctx.advance(300);
    ctx.shot("videos");
    files.invoke_open(0);
    ctx.advance(1200);
    files.set_pos_label("1:12".into());
    files.set_dur_label("3:23".into());
    files.set_progress(0.35);
    ctx.shot("video-player");
    files.invoke_close_viewer();
    meta("audio");
    files.invoke_open(0);
    ctx.advance(1500);
    std::thread::sleep(std::time::Duration::from_millis(1200));
    ctx.advance(600);
    files.set_pos_label("1:12".into());
    files.set_dur_label("3:07".into());
    files.set_progress(0.38);
    ctx.shot("music-player");
    files.set_audio_full(false);
    ctx.advance(300);
    ctx.shot("music");
    files.invoke_stop_audio();
    meta("documents");
    ctx.advance(300);
    ctx.shot("documents");
    let pdf_idx = st.borrow().fx.list.iter().position(|e| e.name.ends_with(".pdf")).unwrap_or(0) as i32;
    files.invoke_open(pdf_idx);
    ctx.advance(300);
    ctx.shot("pdf");
    files.invoke_close_viewer();
    let doc_idx = st.borrow().fx.list.iter().position(|e| e.name.ends_with(".docx")).unwrap_or(0) as i32;
    files.invoke_open(doc_idx);
    ctx.advance(300);
    ctx.shot("docx");
    files.invoke_close_viewer();
    files.invoke_open_home();

    shell.invoke_close_app();
    ctx.advance(600);
    open("settings");
    ctx.advance(700);
    ctx.shot("impostazioni");
    set.set_page("wifi".into());
    ctx.advance(300);
    ctx.shot("wifi");
    set.set_page("".into());

    shell.invoke_close_app();
    ctx.advance(600);
    {
        let sys = ui.global::<cheip_shell::Sys>();
        let secs: Vec<cheip_shell::LogSection> = [
            ("Battery & charging", "64% plugged in\npower [bif:Charging,dcin:on0,usbin:on1] vbat 3912mV\nsmbb-bif: max 1000000 status Charging health Good"),
            ("Performance", "cpu 0-3 787/787 MHz performance\nload 0.42 0.30 0.21\nlongest UI stall 34 ms"),
            ("Wi-Fi", "net [lo,usb0,wlan0]\ncopied wcnss.mbn"),
            ("USB", "usb udc[ci_hdrc.0=configured]"),
        ].iter().map(|(t, b)| cheip_shell::LogSection { title: (*t).into(), body: (*b).into() }).collect();
        sys.set_log_sections(slint::ModelRc::new(slint::VecModel::from(secs)));
    }
    open("log");
    ctx.advance(700);
    ctx.shot("log");
    shell.invoke_close_app();
    ctx.advance(600);
    open("calendar");
    ctx.advance(700);
    ctx.shot("calendario");
    shell.invoke_close_app();
    ctx.advance(600);
    open("notes");
    ctx.advance(700);
    ctx.shot("note");
    shell.invoke_close_app();
    ctx.advance(600);
    open("calculator");
    ctx.advance(300);
    for k in ["1", "2", "8", "×", "3", "+", "4", "5"] { ui.global::<cheip_shell::Calc>().invoke_key(k.into()); }
    ctx.advance(400);
    ctx.shot("calcolatrice");

    shell.invoke_close_app();
    ctx.advance(600);
    shell.set_controls_open(true);
    ctx.advance(700);
    ctx.shot("controlli");
    shell.set_controls_open(false);
    ctx.advance(700);
    shell.set_screen(ScreenId::Switcher);
    ctx.advance(700);
    ctx.shot("app-aperte");
    {
        use slint::platform::PointerEventButton as B;
        let at = |x: f32, y: f32| slint::LogicalPosition::new(x, y);
        // a card half thrown to the right
        window.dispatch_event(WindowEvent::PointerPressed { position: at(180.0, 330.0), button: B::Left });
        for dx in [12.0, 40.0, 80.0, 110.0] {
            window.dispatch_event(WindowEvent::PointerMoved { position: at(180.0 + dx, 332.0) });
            ctx.advance(16);
        }
        ctx.advance(100);
        ctx.shot("app-swipe");
        window.dispatch_event(WindowEvent::PointerReleased { position: at(290.0, 332.0), button: B::Left });
        ctx.advance(600);
        // scrolling back through the stack
        window.dispatch_event(WindowEvent::PointerPressed { position: at(180.0, 300.0), button: B::Left });
        for dy in [12.0, 50.0, 100.0, 150.0] {
            window.dispatch_event(WindowEvent::PointerMoved { position: at(181.0, 300.0 + dy) });
            ctx.advance(16);
        }
        ctx.advance(100);
        ctx.shot("app-scroll");
        window.dispatch_event(WindowEvent::PointerReleased { position: at(181.0, 450.0), button: B::Left });
        ctx.advance(800);
        ctx.shot("app-scrolled");
    }

    // Tavola riassuntiva
    let (tw, th) = (w_px() / 2, h_px() / 2);
    let cols = 7u32;
    let rows = (ctx.frames.len() as u32).div_ceil(cols);
    let gap = 24u32;
    let mut sheet = image::RgbImage::from_pixel(cols * tw + (cols + 1) * gap, rows * th + (rows + 1) * gap, image::Rgb([24, 24, 24]));
    for (i, f) in ctx.frames.iter().enumerate() {
        let small = image::imageops::resize(f, tw, th, image::imageops::FilterType::Triangle);
        let (c, r) = (i as u32 % cols, i as u32 / cols);
        image::imageops::overlay(&mut sheet, &small, (gap + c * (tw + gap)) as i64, (gap + r * (th + gap)) as i64);
    }
    sheet.save(format!("{out}/00-panoramica.png")).unwrap();
    println!("{out}/00-panoramica.png");
}
