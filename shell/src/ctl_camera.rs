//! The Camera app: libcamera through GStreamer (libcamerasrc).
//!
//! One pipeline while the app is open and the screen is on: a small RGBA
//! branch feeds the live picture, a second branch behind a closed valve
//! encodes a full-size JPEG when the shutter opens it (~/Pictures/Camera).
//! Recording swaps in a pipeline that also encodes H.264 + AAC into a
//! fragmented MP4 (~/Movies/Camera): fragmented, so a recording cut short
//! (app closed, screen locked) still plays. The camera is released as soon
//! as the app leaves the screen.
//!
//! Two lenses: the ultra-wide (Hynix Hi-846, "0.5x") and the main 64 MP
//! camera (Samsung S5KGW1, "1x"). Zoom past a lens' own field is a centred
//! crop before everything else (videocrop), so photos and videos follow it.
//! Night mode raises the exposure and averages several frames into one
//! photo: less noise, brighter shadows. The self-timer counts down before
//! the shutter, and the gallery shows every photo and video taken.
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gst::prelude::*;
use gstreamer as gst;
use gstreamer_app as gst_app;
use slint::{ComponentHandle, Image, Model, Rgba8Pixel, SharedPixelBuffer, VecModel};

use crate::controller::ui_handle;
use crate::{AppWindow, Cam, CamShot, Shell};

/// Preview width in pixels (the picture box is about 344 points, 2x scale)
const VIEW_W: i32 = 720;
/// frames averaged into one night photo
const NIGHT_FRAMES: u32 = 8;
/// the most digital zoom over a lens
const ZOOM_MAX: f32 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Lens {
    Wide,
    Main,
}

struct Live {
    pipe: gst::Pipeline,
    valve: gst::Element,
    crop: gst::Element,
    want: Arc<AtomicBool>,
    lens: Option<Lens>,
    night: bool,
    /// recording since
    rec: Option<Instant>,
    /// end of stream sent: the MP4 is being closed
    closing: Option<Instant>,
    /// the end of stream reached the file: the MP4 is complete
    written: Arc<AtomicBool>,
}

/// Frames summed for a night photo
#[derive(Default)]
struct Stack {
    w: u32,
    h: u32,
    n: u32,
    sum: Vec<u16>,
}

thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
    /// it failed: no new try until the app is opened again
    static FAILED: Cell<bool> = const { Cell::new(false) };
    /// the flash LED is lit by the camera (for a photo, or while recording)
    static LIT: Cell<bool> = const { Cell::new(false) };
    /// the lenses libcamera can open: (which, libcamera camera id)
    static LENSES: RefCell<Vec<(Lens, String)>> = const { RefCell::new(Vec::new()) };
    /// the self-timer's ticking
    static COUNTDOWN: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
    /// the gallery: photos and videos, newest first
    static SHOTS: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    /// the gallery's video player
    static PLAYER: RefCell<Option<crate::player::Player>> = const { RefCell::new(None) };
}

fn light(on: bool) {
    if LIT.with(|l| l.replace(on)) != on {
        crate::system::set_torch(on);
    }
}

/// Open the photo valve: the next frame (or the next few, at night) is saved
fn open_shutter() {
    LIVE.with(|l| {
        if let Some(live) = l.borrow().as_ref() {
            live.want.store(true, Ordering::SeqCst);
            live.valve.set_property("drop", false);
        }
    });
}

/// A camera libcamera can drive, and the GStreamer element for it
pub fn available() -> bool {
    crate::media::gst_ready()
        && gst::ElementFactory::find("libcamerasrc").is_some()
        && std::path::Path::new("/dev/media0").exists()
}

/// The sensors with a bound driver, by their device tree node: libcamera
/// names a camera by that node's path ("/base/soc@0/cci@.../camera@10")
fn find_lenses() -> Vec<(Lens, String)> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir("/sys/bus/i2c/devices") else { return out };
    for e in rd.flatten() {
        let dev = e.path();
        if !dev.join("driver").exists() {
            continue;
        }
        let Ok(node) = std::fs::canonicalize(dev.join("of_node")) else { continue };
        let compat = std::fs::read(node.join("compatible")).unwrap_or_default();
        let compat = String::from_utf8_lossy(&compat);
        let lens = if compat.contains("samsung,s5kgw1") {
            Lens::Main
        } else if compat.contains("hynix,hi846") {
            Lens::Wide
        } else {
            continue;
        };
        let path = node.to_string_lossy().to_string();
        if let Some(id) = path.strip_prefix("/sys/firmware/devicetree") {
            out.push((lens, id.to_string()));
        }
    }
    out.sort_by_key(|(l, _)| *l == Lens::Wide);
    out
}

fn has(l: Lens) -> bool {
    LENSES.with(|v| v.borrow().iter().any(|(x, _)| *x == l))
}

fn lens_id(l: Lens) -> Option<String> {
    LENSES.with(|v| v.borrow().iter().find(|(x, _)| *x == l).map(|(_, id)| id.clone()))
}

/// The zoom the user sees, as (lens, crop over that lens): 0.5x is the
/// ultra-wide's whole field, 1x the main camera's; with one lens only,
/// 1x is that lens
fn split_zoom(z: f32) -> (Option<Lens>, f32) {
    let (wide, main) = (has(Lens::Wide), has(Lens::Main));
    if wide && main {
        if z < 1.0 {
            (Some(Lens::Wide), (z / 0.5).max(1.0))
        } else {
            (Some(Lens::Main), z)
        }
    } else if main {
        (Some(Lens::Main), z.max(1.0))
    } else if wide {
        (Some(Lens::Wide), z.max(1.0))
    } else {
        (None, z.max(1.0))
    }
}

fn zoom_min() -> f32 {
    if has(Lens::Wide) && has(Lens::Main) {
        0.5
    } else {
        1.0
    }
}

fn dir(sub: &str) -> Option<PathBuf> {
    let d = crate::files::home().join(sub).join("Camera");
    std::fs::create_dir_all(&d).ok()?;
    Some(d)
}

fn stamp() -> String {
    chrono::Local::now().format("%Y%m%d_%H%M%S").to_string()
}

fn with_cam(f: impl FnOnce(&Cam) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(ui) = ui_handle() {
            f(&ui.global::<Cam>());
        }
    });
}

/// A photo is on disk: the last-photo square and the gallery list
fn saved_photo(path: PathBuf) {
    with_cam(move |c| {
        if !c.get_recording() {
            light(false);
        }
        c.set_busy(false);
        c.set_last(c.get_preview());
        c.set_has_last(true);
        SHOTS.with(|s| s.borrow_mut().insert(0, path));
    });
}

/// Average the night frames, lift them and write the JPEG
fn finish_night(st: Stack, quality: u8) -> Option<PathBuf> {
    if st.n == 0 || st.sum.is_empty() {
        return None;
    }
    let n = st.n;
    let mut rgb: Vec<u8> = st.sum.iter().map(|&v| (v as u32 / n) as u8).collect();
    // brightness: the 99th percentile of the light goes near white, at most
    // three times brighter; a soft curve opens the shadows a little more
    let mut hist = [0u32; 256];
    for p in rgb.chunks_exact(3) {
        hist[((p[0] as u32 * 3 + p[1] as u32 * 6 + p[2] as u32) / 10) as usize] += 1;
    }
    let total: u32 = hist.iter().sum();
    let (mut acc, mut top) = (0u32, 255usize);
    for (i, c) in hist.iter().enumerate() {
        acc += c;
        if acc >= total / 100 * 99 {
            top = i.max(1);
            break;
        }
    }
    let gain = (240.0 / top as f32).clamp(1.0, 3.0);
    let lut: Vec<u8> = (0..256)
        .map(|i| {
            let v = (i as f32 * gain / 255.0).min(1.0);
            (v.powf(0.85) * 255.0).round() as u8
        })
        .collect();
    for v in rgb.iter_mut() {
        *v = lut[*v as usize];
    }
    let path = dir("Pictures")?.join(format!("IMG_{}_NIGHT.jpg", stamp()));
    let file = std::fs::File::create(&path).ok()?;
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(file), quality);
    enc.encode(&rgb, st.w, st.h, image::ExtendedColorType::Rgb8).ok()?;
    Some(path)
}

struct Opts<'a> {
    video: Option<&'a PathBuf>,
    quality: i32,
    lens: Option<Lens>,
    night: bool,
}

/// The pipeline; with `video` it also records into that file
fn start(o: &Opts) -> Result<Live, String> {
    // The ultra-wide's full mode is 1632x1224; the software ISP crops a 4 px
    // border, so 1624x1224 is the largest picture it gives. The main camera
    // takes the largest the still-capture role offers (16 MP binned).
    // async=false on the app sinks: the photo sink sees no frame until the
    // shutter opens its valve, and a live pipeline waiting for it to preroll
    // never started at all
    // The sensors sit a quarter turn round in the phone: every branch turns
    // its pictures clockwise, after shrinking them (cheap), so photos and
    // videos come out upright with the phone held normally. The colour
    // settings lift libcamera's plain software processing a little; night
    // mode exposes a stop brighter
    let ev = if o.night { "1.0" } else { "-0.3" };
    let name = o.lens.and_then(lens_id).map(|id| format!("camera-name=\"{id}\" ")).unwrap_or_default();
    let (role, caps) = match o.lens {
        // its largest picture (16 MP), or the 3 MP mode if the sensor offers only that
        Some(Lens::Main) => ("src::stream-role=still-capture ", "video/x-raw,width=4600,height=3456;video/x-raw,width=2296,height=1296"),
        _ => ("", "video/x-raw,width=1624,height=1224"),
    };
    let shot = if o.night {
        "videoconvert ! videoflip method=clockwise ! video/x-raw,format=RGBA \
            ! appsink name=raw max-buffers=2 drop=false sync=false async=false"
            .to_string()
    } else {
        format!(
            "videoconvert ! videoflip method=clockwise ! jpegenc quality={} \
                ! appsink name=jpeg max-buffers=1 drop=true sync=false async=false",
            o.quality
        )
    };
    let mut desc = format!(
        "libcamerasrc {name}{role}contrast=1.15 saturation=1.25 sharpness=1.0 exposure-value={ev} \
            ! {caps} ! videocrop name=zoom ! tee name=t \
         t. ! queue leaky=downstream max-size-buffers=1 ! videoconvert ! videoscale \
            ! video/x-raw,format=RGBA,width={VIEW_W},pixel-aspect-ratio=1/1 \
            ! videoflip method=clockwise \
            ! appsink name=view max-buffers=1 drop=true sync=false async=false \
         t. ! queue leaky=downstream max-size-buffers=1 ! valve name=shot drop=true drop-mode=forward-sticky-events \
            ! {shot}"
    );
    if let Some(path) = o.video {
        // 960x720 H.264 in software: about a quarter of the CPU. The
        // microphone must not be the pipeline clock: with PipeWire's clock
        // the camera's timestamps came out squeezed (10 s played as 1 s)
        desc.push_str(&format!(
            " t. ! queue max-size-time=2000000000 max-size-buffers=0 max-size-bytes=0 \
                ! videoconvert ! videoscale ! video/x-raw,format=I420,width=960,height=720 \
                ! videoflip method=clockwise \
                ! x264enc speed-preset=ultrafast tune=zerolatency bitrate=4000 key-int-max=60 \
                ! h264parse ! queue ! mp4mux name=mux fragment-duration=1000 \
                ! filesink name=file location=\"{}\" \
             pipewiresrc provide-clock=false do-timestamp=true ! audioconvert ! audioresample \
                ! audio/x-raw,rate=48000,channels=1 ! queue ! voaacenc bitrate=96000 ! aacparse ! mux.",
            path.display()
        ));
    }
    let pipe = gst::parse::launch(&desc)
        .map_err(|e| e.to_string())?
        .downcast::<gst::Pipeline>()
        .map_err(|_| "not a pipeline".to_string())?;
    let view = pipe.by_name("view").and_then(|e| e.downcast::<gst_app::AppSink>().ok()).ok_or("no view sink")?;
    let valve = pipe.by_name("shot").ok_or("no valve")?;
    let crop = pipe.by_name("zoom").ok_or("no crop")?;
    let want = Arc::new(AtomicBool::new(false));

    view.set_callbacks(
        gst_app::AppSinkCallbacks::builder()
            .new_sample(|s| {
                let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                if let Some((w, h, data)) = crate::media::sample_rgba(&sample) {
                    with_cam(move |c| {
                        c.set_preview(Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&data, w, h)));
                        c.set_live(true);
                    });
                }
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );

    if let Some(jpeg) = pipe.by_name("jpeg").and_then(|e| e.downcast::<gst_app::AppSink>().ok()) {
        let (w2, v2) = (want.clone(), valve.clone());
        jpeg.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_sample(move |s| {
                    let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    // one picture per press: close the valve again first
                    if !w2.swap(false, Ordering::SeqCst) {
                        return Ok(gst::FlowSuccess::Ok);
                    }
                    v2.set_property("drop", true);
                    let bytes = sample.buffer().and_then(|b| b.map_readable().ok().map(|m| m.to_vec()));
                    let saved = bytes.and_then(|b| {
                        let path = dir("Pictures")?.join(format!("IMG_{}.jpg", stamp()));
                        std::fs::write(&path, b).ok().map(|_| path)
                    });
                    match saved {
                        Some(p) => saved_photo(p),
                        None => {
                            eprintln!("camera: photo not saved");
                            with_cam(|c| c.set_busy(false));
                        }
                    }
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
    }

    if let Some(raw) = pipe.by_name("raw").and_then(|e| e.downcast::<gst_app::AppSink>().ok()) {
        let (w2, v2) = (want.clone(), valve.clone());
        let stack = Arc::new(Mutex::new(Stack::default()));
        let quality = o.quality.clamp(50, 100) as u8;
        raw.set_callbacks(
            gst_app::AppSinkCallbacks::builder()
                .new_sample(move |s| {
                    let sample = s.pull_sample().map_err(|_| gst::FlowError::Eos)?;
                    if !w2.load(Ordering::SeqCst) {
                        return Ok(gst::FlowSuccess::Ok);
                    }
                    let Some((w, h, data)) = crate::media::sample_rgba(&sample) else {
                        return Ok(gst::FlowSuccess::Ok);
                    };
                    let mut st = stack.lock().unwrap_or_else(|e| e.into_inner());
                    if st.n == 0 || st.w != w || st.h != h {
                        *st = Stack { w, h, n: 0, sum: vec![0; (w * h * 3) as usize] };
                    }
                    for (acc, px) in st.sum.chunks_exact_mut(3).zip(data.chunks_exact(4)) {
                        acc[0] += px[0] as u16;
                        acc[1] += px[1] as u16;
                        acc[2] += px[2] as u16;
                    }
                    st.n += 1;
                    let n = st.n;
                    with_cam(move |c| c.set_night_progress(n as f32 / NIGHT_FRAMES as f32));
                    if n >= NIGHT_FRAMES {
                        w2.store(false, Ordering::SeqCst);
                        v2.set_property("drop", true);
                        let done = std::mem::take(&mut *st);
                        // the averaging and the JPEG take a moment: not on
                        // the camera's thread
                        std::thread::spawn(move || match finish_night(done, quality) {
                            Some(p) => saved_photo(p),
                            None => {
                                eprintln!("camera: night photo not saved");
                                with_cam(|c| c.set_busy(false));
                            }
                        });
                    }
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
    }

    // the end of stream never comes back as a pipeline message (the preview
    // branch keeps it), so the file writer's own input says when it is done
    let written = Arc::new(AtomicBool::new(false));
    if let Some(pad) = pipe.by_name("file").and_then(|f| f.static_pad("sink")) {
        let w = written.clone();
        pad.add_probe(gst::PadProbeType::EVENT_DOWNSTREAM, move |_, info| {
            if let Some(gst::PadProbeData::Event(ev)) = &info.data {
                if ev.type_() == gst::EventType::Eos {
                    w.store(true, Ordering::SeqCst);
                }
            }
            gst::PadProbeReturn::Ok
        });
    }
    pipe.set_state(gst::State::Playing).map_err(|e| e.to_string())?;
    Ok(Live {
        pipe,
        valve,
        crop,
        want,
        lens: o.lens,
        night: o.night,
        rec: o.video.map(|_| Instant::now()),
        closing: None,
        written,
    })
}

/// The digital zoom: a centred crop of the lens' picture
fn apply_crop(live: &Live, factor: f32) {
    let size = live.crop.static_pad("sink").and_then(|p| p.current_caps()).and_then(|c| {
        let s = c.structure(0)?;
        Some((s.get::<i32>("width").ok()?, s.get::<i32>("height").ok()?))
    });
    let (l, t) = match size {
        Some((w, h)) if factor > 1.01 => {
            let f = factor.min(ZOOM_MAX);
            (((w as f32 - w as f32 / f) / 2.0) as i32 & !1, ((h as f32 - h as f32 / f) / 2.0) as i32 & !1)
        }
        _ => (0, 0),
    };
    live.crop.set_property("left", l);
    live.crop.set_property("right", l);
    live.crop.set_property("top", t);
    live.crop.set_property("bottom", t);
}

fn stop() {
    light(false);
    LIVE.with(|l| {
        if let Some(live) = l.borrow_mut().take() {
            let _ = live.pipe.set_state(gst::State::Null);
        }
    });
    if let Some(ui) = ui_handle() {
        let c = ui.global::<Cam>();
        c.set_live(false);
        c.set_busy(false);
        c.set_recording(false);
        c.set_rec_time("".into());
    }
}

fn fail(ui: &AppWindow, e: &str) {
    eprintln!("camera: {e}");
    FAILED.with(|f| f.set(true));
    stop();
    ui.global::<Cam>().set_message("The camera could not start".into());
}

/// The resolution line over the picture
fn info(lens: Option<Lens>, night: bool) -> String {
    let base = match lens {
        Some(Lens::Main) => "16 MP · 4:3",
        _ => "2 MP · 4:3",
    };
    if night {
        format!("{base} · Night")
    } else {
        base.to_string()
    }
}

fn launch(ui: &AppWindow, video: Option<&PathBuf>) {
    let c = ui.global::<Cam>();
    // Settings > Photo quality: High (the default) or Standard (smaller files)
    let quality = if c.get_quality() == 1 { 80 } else { 92 };
    let (lens, factor) = split_zoom(c.get_zoom());
    let night = c.get_mode() == 2 && video.is_none();
    let mut res = start(&Opts { video, quality, lens, night });
    if res.is_err() && lens.is_some() {
        // the camera by name failed (a lens whose driver gave up): the
        // first camera libcamera has
        if let Err(e) = &res {
            eprintln!("camera: {lens:?} lens: {e}, trying the default camera");
        }
        res = start(&Opts { video, quality, lens: None, night });
    }
    match res {
        Ok(live) => {
            c.set_message("".into());
            c.set_recording(live.rec.is_some());
            c.set_info(info(live.lens, night).into());
            // the crop needs the negotiated size: a moment after the start
            let w = ui.as_weak();
            slint::Timer::single_shot(Duration::from_millis(600), move || {
                if w.upgrade().is_some() {
                    LIVE.with(|l| {
                        if let Some(live) = l.borrow().as_ref() {
                            apply_crop(live, factor);
                        }
                    });
                }
            });
            LIVE.with(|l| *l.borrow_mut() = Some(live));
        }
        Err(e) => fail(ui, &e),
    }
}

/// Start or end a recording (the shutter in Video mode)
fn record(ui: &AppWindow, on: bool) {
    let recording = LIVE.with(|l| l.borrow().as_ref().is_some_and(|x| x.rec.is_some() && x.closing.is_none()));
    if on && !recording {
        let Some(path) = dir("Movies").map(|d| d.join(format!("VID_{}.mp4", stamp()))) else {
            ui.global::<Cam>().set_message("No room for the video".into());
            return;
        };
        // the photo pipeline makes room: one stream from the camera at a time
        LIVE.with(|l| {
            if let Some(live) = l.borrow_mut().take() {
                let _ = live.pipe.set_state(gst::State::Null);
            }
        });
        ui.global::<Cam>().set_last(ui.global::<Cam>().get_preview());
        if ui.global::<Cam>().get_flash() {
            light(true);
        }
        SHOTS.with(|s| s.borrow_mut().insert(0, path.clone()));
        launch(ui, Some(&path));
    } else if !on && recording {
        // end of stream: the muxer writes the last fragment, then sync()
        // brings the photo pipeline back
        LIVE.with(|l| {
            if let Some(live) = l.borrow_mut().as_mut() {
                live.pipe.send_event(gst::event::Eos::new());
                live.closing = Some(Instant::now());
            }
        });
        ui.global::<Cam>().set_recording(false);
        ui.global::<Cam>().set_has_last(true);
        light(false);
    }
}

/// Take the photo now (the shutter, or the end of the self-timer)
fn shoot_now(ui: &AppWindow) {
    if LIVE.with(|l| l.borrow().is_none()) {
        return;
    }
    let c = ui.global::<Cam>();
    c.set_busy(true);
    c.set_night_progress(0.0);
    if c.get_flash() && !c.get_recording() {
        // the light first, then a moment for the exposure to follow it
        light(true);
        slint::Timer::single_shot(Duration::from_millis(700), open_shutter);
    } else {
        open_shutter();
    }
}

fn cancel_countdown(c: &Cam) {
    COUNTDOWN.with(|t| t.borrow_mut().take());
    c.set_countdown(0);
}

/// The shutter in Photo and Night mode: at once, or after the self-timer
fn shoot(ui: &AppWindow) {
    let c = ui.global::<Cam>();
    if c.get_countdown() > 0 {
        // a second press stops the count
        cancel_countdown(&c);
        return;
    }
    let secs = c.get_timer();
    if secs <= 0 {
        shoot_now(ui);
        return;
    }
    c.set_countdown(secs);
    let t = slint::Timer::default();
    let w = ui.as_weak();
    t.start(slint::TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(ui) = w.upgrade() else { return };
        let c = ui.global::<Cam>();
        let left = c.get_countdown() - 1;
        if left <= 0 {
            cancel_countdown(&c);
            shoot_now(&ui);
        } else {
            c.set_countdown(left);
        }
    });
    COUNTDOWN.with(|x| *x.borrow_mut() = Some(t));
}

/// A new zoom from the buttons or a pinch
fn set_zoom(ui: &AppWindow, z: f32) {
    let c = ui.global::<Cam>();
    let z = z.clamp(zoom_min(), ZOOM_MAX);
    let (lens, factor) = split_zoom(z);
    let (cur, recording) = LIVE.with(|l| {
        let l = l.borrow();
        (l.as_ref().map(|x| x.lens), l.as_ref().is_some_and(|x| x.rec.is_some()))
    });
    // no lens change while recording: that zoom stays within the lens
    if recording && cur.is_some_and(|cl| cl != lens) {
        return;
    }
    c.set_zoom(z);
    match cur {
        // the other lens: sync() starts a new pipeline
        Some(cl) if cl.is_some() && cl != lens => {}
        Some(_) => LIVE.with(|l| {
            if let Some(live) = l.borrow().as_ref() {
                apply_crop(live, factor);
            }
        }),
        None => {}
    }
}

// ---------- gallery ----------

fn list_shots() -> Vec<PathBuf> {
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for (sub, ext) in [("Pictures", "jpg"), ("Movies", "mp4")] {
        let d = crate::files::home().join(sub).join("Camera");
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext)) {
                let t = e.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                v.push((t, p));
            }
        }
    }
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|(_, p)| p).collect()
}

fn is_video(p: &Path) -> bool {
    p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mp4"))
}

/// Open the gallery: the list at once, the thumbnails as they are made
fn open_gallery(ui: &AppWindow) {
    let shots = list_shots();
    SHOTS.with(|s| *s.borrow_mut() = shots.clone());
    let c = ui.global::<Cam>();
    let model: Vec<CamShot> = shots
        .iter()
        .map(|p| CamShot { thumb: Image::default(), video: is_video(p), ready: false })
        .collect();
    c.set_shots(std::rc::Rc::new(VecModel::from(model)).into());
    c.set_gallery(true);
    // thumbnails in the background (in the Files app's cache)
    std::thread::spawn(move || {
        for (i, p) in shots.into_iter().enumerate() {
            let dst = crate::media::thumb_path(&p);
            let ok = dst.exists()
                || if is_video(&p) { crate::media::video_thumb(&p, &dst, 320).is_some() } else { crate::media::image_thumb(&p, &dst, 240) };
            if !ok {
                continue;
            }
            with_cam(move |c| {
                if !c.get_gallery() {
                    return;
                }
                if let Ok(img) = Image::load_from_path(&dst) {
                    let m = c.get_shots();
                    if let Some(mut row) = m.row_data(i) {
                        row.thumb = img;
                        row.ready = true;
                        m.set_row_data(i, row);
                    }
                }
            });
        }
    });
}

fn stop_player() {
    PLAYER.with(|p| {
        if let Some(mut pl) = p.borrow_mut().take() {
            pl.stop();
        }
    });
}

/// Show one photo or video full screen
fn view(ui: &AppWindow, i: i32) {
    stop_player();
    let Some(path) = SHOTS.with(|s| s.borrow().get(i.max(0) as usize).cloned()) else {
        ui.global::<Cam>().set_viewing(false);
        return;
    };
    let c = ui.global::<Cam>();
    c.set_view_index(i);
    c.set_view_video(is_video(&path));
    c.set_view_playing(false);
    c.set_view_name(path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default().into());
    c.set_viewing(true);
    // the thumbnail at once, the full picture when it is decoded
    if let Some(row) = c.get_shots().row_data(i as usize) {
        c.set_view_image(row.thumb);
    }
    if !is_video(&path) {
        std::thread::spawn(move || {
            let Ok(img) = image::open(&path) else { return };
            let img = img.thumbnail(1600, 1600).to_rgba8();
            let (w, h) = img.dimensions();
            let buf = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(img.as_raw(), w, h);
            with_cam(move |c| {
                if c.get_viewing() && c.get_view_index() == i {
                    c.set_view_image(Image::from_rgba8(buf));
                }
            });
        });
    }
}

/// Play or pause the video on view
fn toggle_play(ui: &AppWindow) {
    let c = ui.global::<Cam>();
    let Some(path) = SHOTS.with(|s| s.borrow().get(c.get_view_index().max(0) as usize).cloned()) else { return };
    let playing = PLAYER.with(|p| {
        let mut p = p.borrow_mut();
        if let Some(pl) = p.as_mut() {
            let now = !pl.is_playing();
            pl.set_playing(now);
            return Some(now);
        }
        let pl = crate::player::Player::new(720, |w, h, data| {
            with_cam(move |c| {
                if c.get_viewing() && c.get_view_video() {
                    c.set_view_image(Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&data, w, h)));
                }
            });
        });
        match pl {
            Ok(mut pl) => {
                if pl.load(&path).is_err() {
                    return None;
                }
                pl.set_playing(true);
                *p = Some(pl);
                Some(true)
            }
            Err(e) => {
                eprintln!("camera: player: {e}");
                None
            }
        }
    });
    c.set_view_playing(playing.unwrap_or(false));
}

/// Delete the photo or video on view (the page asked first)
fn delete_viewed(ui: &AppWindow) {
    stop_player();
    let c = ui.global::<Cam>();
    let i = c.get_view_index().max(0) as usize;
    let Some(path) = SHOTS.with(|s| s.borrow().get(i).cloned()) else { return };
    if std::fs::remove_file(&path).is_err() {
        crate::controller::toast(ui, "Could not delete it");
        return;
    }
    let _ = std::fs::remove_file(crate::media::thumb_path(&path));
    SHOTS.with(|s| {
        let mut s = s.borrow_mut();
        if i < s.len() {
            s.remove(i);
        }
    });
    let m = c.get_shots();
    if let Some(vm) = m.as_any().downcast_ref::<VecModel<CamShot>>() {
        if i < vm.row_count() {
            vm.remove(i);
        }
    }
    let left = SHOTS.with(|s| s.borrow().len());
    if left == 0 {
        c.set_viewing(false);
        c.set_has_last(false);
        return;
    }
    if i == 0 {
        if let Some(row) = c.get_shots().row_data(0) {
            c.set_last(row.thumb);
        }
    }
    view(ui, i.min(left - 1) as i32);
}

/// Camera on while the Camera app is open, the screen is on and the
/// gallery is closed
fn sync(ui: &AppWindow) {
    let g = ui.global::<Shell>();
    let c = ui.global::<Cam>();
    let open = g.get_app_open() && g.get_app_id().as_str() == "camera" && !g.get_screen_off();
    if !open && c.get_gallery() {
        stop_player();
        c.set_viewing(false);
        c.set_gallery(false);
    }
    // the video in the gallery: the end, or an error
    let ended = PLAYER.with(|p| p.borrow().as_ref().is_some_and(|pl| !matches!(pl.poll(), crate::player::Event::None)));
    if ended {
        stop_player();
        c.set_view_playing(false);
    }
    let want = open && !c.get_gallery();
    let running = LIVE.with(|l| l.borrow().is_some());
    if !want {
        if !open {
            FAILED.with(|f| f.set(false));
        }
        if c.get_countdown() > 0 {
            cancel_countdown(&c);
        }
        if running {
            stop();
        }
        return;
    }
    if !running {
        if !FAILED.with(|f| f.get()) {
            launch(ui, None);
        }
        return;
    }
    // Night mode on or off, or a lens change: a new pipeline (not while
    // recording, nor while a photo is being taken)
    let (lens, _) = split_zoom(c.get_zoom());
    let night = c.get_mode() == 2;
    let stale = LIVE.with(|l| {
        l.borrow()
            .as_ref()
            .is_some_and(|x| x.rec.is_none() && x.closing.is_none() && (x.night != night || (x.lens.is_some() && x.lens != lens)))
    });
    if stale && !c.get_busy() && c.get_countdown() == 0 {
        stop();
        launch(ui, None);
        return;
    }
    // errors, the end of a recording, the recording clock. The bus is
    // polled: the shell's event loop is not GLib's
    let (err, closed, rec) = LIVE.with(|l| {
        let l = l.borrow();
        let Some(live) = l.as_ref() else { return (None, false, None) };
        let mut err = None;
        let mut eos = false;
        if let Some(bus) = live.pipe.bus() {
            while let Some(msg) = bus.pop() {
                match msg.view() {
                    gst::MessageView::Error(e) => err = Some(format!("{} ({:?})", e.error(), e.debug())),
                    gst::MessageView::Eos(_) => eos = true,
                    _ => {}
                }
            }
        }
        // a muxer that does not answer in 4 s: the fragments are on disk anyway
        let done = eos || live.written.load(Ordering::SeqCst);
        let closed = live.closing.is_some_and(|t| done || t.elapsed() > Duration::from_secs(4));
        (err, closed, live.rec.filter(|_| live.closing.is_none()))
    });
    if let Some(e) = err {
        fail(ui, &e);
    } else if closed {
        stop();
        launch(ui, None);
    } else if let Some(t) = rec {
        let s = t.elapsed().as_secs();
        c.set_rec_time(format!("{:02}:{:02}", s / 60, s % 60).into());
    }
}

pub fn wire(ui: &AppWindow) {
    let ok = available();
    ui.global::<Cam>().set_available(ok);
    if !ok {
        return;
    }
    let lenses = find_lenses();
    eprintln!("camera: lenses {:?}", lenses);
    LENSES.with(|l| *l.borrow_mut() = lenses);
    let c = ui.global::<Cam>();
    c.set_has_wide(has(Lens::Wide) && has(Lens::Main));
    c.set_zoom(1.0);
    // the settings page's choices, kept from last time
    if let Some(st) = crate::controller::shared() {
        if let Ok(s) = st.try_borrow() {
            let p = &s.store.data.prefs;
            c.set_grid(p.get("cam_grid").is_none_or(|v| v != "0"));
            c.set_quality(p.get("cam_quality").and_then(|v| v.parse().ok()).unwrap_or(0));
        }
    }
    // the last-photo square from what is on disk
    if let Some(p) = list_shots().into_iter().find(|p| !is_video(p)) {
        let dst = crate::media::thumb_path(&p);
        if dst.exists() || crate::media::image_thumb(&p, &dst, 240) {
            if let Ok(img) = Image::load_from_path(&dst) {
                c.set_last(img);
                c.set_has_last(true);
            }
        }
    }
    c.on_shoot(|| {
        if let Some(ui) = ui_handle() {
            shoot(&ui);
        }
    });
    c.on_record(|on| {
        if let Some(ui) = ui_handle() {
            record(&ui, on);
        }
    });
    c.on_zoom_to(|z| {
        if let Some(ui) = ui_handle() {
            set_zoom(&ui, z);
        }
    });
    c.on_open_gallery(|| {
        if let Some(ui) = ui_handle() {
            open_gallery(&ui);
        }
    });
    c.on_close_gallery(|| {
        if let Some(ui) = ui_handle() {
            stop_player();
            let c = ui.global::<Cam>();
            c.set_viewing(false);
            c.set_gallery(false);
        }
    });
    c.on_view(|i| {
        if let Some(ui) = ui_handle() {
            view(&ui, i);
        }
    });
    c.on_close_view(|| {
        if let Some(ui) = ui_handle() {
            stop_player();
            ui.global::<Cam>().set_viewing(false);
        }
    });
    c.on_play(|| {
        if let Some(ui) = ui_handle() {
            toggle_play(&ui);
        }
    });
    c.on_delete_shot(|| {
        if let Some(ui) = ui_handle() {
            delete_viewed(&ui);
        }
    });
    // the app opens and closes in many ways (icon, recents, back, lock):
    // a light check a few times a second follows all of them
    let weak = ui.as_weak();
    let t = Box::leak(Box::new(slint::Timer::default()));
    t.start(slint::TimerMode::Repeated, Duration::from_millis(400), move || {
        if let Some(ui) = weak.upgrade() {
            sync(&ui);
        }
    });
}
