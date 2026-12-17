//! The Camera app: libcamera through GStreamer (libcamerasrc).
//!
//! One pipeline while the app is open and the screen is on: a small RGBA
//! branch feeds the live picture, a second branch behind a closed valve
//! encodes a full-size JPEG when the shutter opens it (~/Pictures/Camera).
//! Recording swaps in a pipeline that also encodes H.264 + AAC into a
//! fragmented MP4 (~/Movies/Camera): fragmented, so a recording cut short
//! (app closed, screen locked) still plays. The camera is released as soon
//! as the app leaves the screen.
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gst::prelude::*;
use gstreamer as gst;
use gstreamer_app as gst_app;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::controller::ui_handle;
use crate::{AppWindow, Cam, Shell};

/// Preview width in pixels (the picture box is about 344 points, 2x scale)
const VIEW_W: i32 = 720;

struct Live {
    pipe: gst::Pipeline,
    valve: gst::Element,
    want: Arc<AtomicBool>,
    /// recording since
    rec: Option<Instant>,
    /// end of stream sent: the MP4 is being closed
    closing: Option<Instant>,
    /// the end of stream reached the file: the MP4 is complete
    written: Arc<AtomicBool>,
}

thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
    /// it failed: no new try until the app is opened again
    static FAILED: Cell<bool> = const { Cell::new(false) };
    /// the flash LED is lit by the camera (for a photo, or while recording)
    static LIT: Cell<bool> = const { Cell::new(false) };
}

fn light(on: bool) {
    if LIT.with(|l| l.replace(on)) != on {
        crate::system::set_torch(on);
    }
}

/// Open the photo valve: the next frame is saved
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

/// The pipeline; with `video` it also records into that file
fn start(video: Option<&PathBuf>, quality: i32) -> Result<Live, String> {
    // The sensor's full mode is 1632x1224; the software ISP crops a 4 px
    // border, so 1624x1224 is the largest picture it gives
    // async=false on the app sinks: the photo sink sees no frame until the
    // shutter opens its valve, and a live pipeline waiting for it to preroll
    // never started at all
    // The sensor sits a quarter turn round in the phone: every branch turns
    // its pictures clockwise, after shrinking them (cheap), so photos and
    // videos come out upright with the phone held normally. The colour
    // settings lift libcamera's plain software processing a little
    let mut desc = format!(
        "libcamerasrc contrast=1.15 saturation=1.25 sharpness=1.0 exposure-value=-0.3 \
            ! video/x-raw,width=1624,height=1224 ! tee name=t \
         t. ! queue leaky=downstream max-size-buffers=1 ! videoconvert ! videoscale \
            ! video/x-raw,format=RGBA,width={VIEW_W},pixel-aspect-ratio=1/1 \
            ! videoflip method=clockwise \
            ! appsink name=view max-buffers=1 drop=true sync=false async=false \
         t. ! queue leaky=downstream max-size-buffers=1 ! valve name=shot drop=true drop-mode=forward-sticky-events \
            ! videoconvert ! videoflip method=clockwise ! jpegenc quality={quality} \
            ! appsink name=jpeg max-buffers=1 drop=true sync=false async=false"
    );
    if let Some(path) = video {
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
    let jpeg = pipe.by_name("jpeg").and_then(|e| e.downcast::<gst_app::AppSink>().ok()).ok_or("no jpeg sink")?;
    let valve = pipe.by_name("shot").ok_or("no valve")?;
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
                if saved.is_none() {
                    eprintln!("camera: photo not saved");
                }
                with_cam(move |c| {
                    if !c.get_recording() {
                        light(false);
                    }
                    c.set_busy(false);
                    if saved.is_some() {
                        // the last-photo square: the live picture of that moment
                        c.set_last(c.get_preview());
                        c.set_has_last(true);
                    }
                });
                Ok(gst::FlowSuccess::Ok)
            })
            .build(),
    );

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
    Ok(Live { pipe, valve, want, rec: video.map(|_| Instant::now()), closing: None, written })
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

fn launch(ui: &AppWindow, video: Option<&PathBuf>) {
    // Settings > Photo quality: High (the default) or Standard (smaller files)
    let quality = if ui.global::<Cam>().get_quality() == 1 { 80 } else { 92 };
    match start(video, quality) {
        Ok(live) => {
            let c = ui.global::<Cam>();
            c.set_message("".into());
            c.set_recording(live.rec.is_some());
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

/// Camera on while the Camera app is open and the screen is on
fn sync(ui: &AppWindow) {
    let g = ui.global::<Shell>();
    let want = g.get_app_open() && g.get_app_id().as_str() == "camera" && !g.get_screen_off();
    let running = LIVE.with(|l| l.borrow().is_some());
    if !want {
        FAILED.with(|f| f.set(false));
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
        ui.global::<Cam>().set_rec_time(format!("{:02}:{:02}", s / 60, s % 60).into());
    }
}

pub fn wire(ui: &AppWindow) {
    let ok = available();
    ui.global::<Cam>().set_available(ok);
    if !ok {
        return;
    }
    let c = ui.global::<Cam>();
    // the settings page's choices, kept from last time
    if let Some(st) = crate::controller::shared() {
        if let Ok(s) = st.try_borrow() {
            let p = &s.store.data.prefs;
            c.set_grid(p.get("cam_grid").is_none_or(|v| v != "0"));
            c.set_quality(p.get("cam_quality").and_then(|v| v.parse().ok()).unwrap_or(0));
        }
    }
    c.on_shoot(|| {
        let Some(ui) = ui_handle() else { return };
        if LIVE.with(|l| l.borrow().is_none()) {
            return;
        }
        let c = ui.global::<Cam>();
        c.set_busy(true);
        if c.get_flash() && !c.get_recording() {
            // the light first, then a moment for the exposure to follow it
            light(true);
            slint::Timer::single_shot(Duration::from_millis(700), open_shutter);
        } else {
            open_shutter();
        }
    });
    c.on_record(|on| {
        if let Some(ui) = ui_handle() {
            record(&ui, on);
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
