//! Call audio. The modem hands the call to the ADSP; q6voice routes it to
//! the codec and takes the mic back from it. The voice front end only runs
//! while its PCM is open, so it is held open for the length of the call.
//! Two kinds of card:
//! - "CS-Voice" (SLIMbus codec): cheip-voice holds the PCM, SLIMBUS_0 routes.
//! - "VoiceMMode1" (sdm660/sdm670 internal codec, realme XT, as on the
//!   Pixel 3a): LPI MI2S routes (earpiece on EAR, handset mic AMIC1 -> ADC1,
//!   loudspeaker on TERT_MI2S), the shell holds the PCM itself (no Python
//!   on that phone).

use std::process::{Child, Command};
use std::sync::Mutex;

static HOLDER: Mutex<Option<Child>> = Mutex::new(None);

const COMMON: &[(&str, &str)] = &[
    // DSP: voice to the codec port, codec port to voice
    ("SLIMBUS_0_RX Voice Mixer CS-Voice", "1"),
    ("CS-Voice Capture Mixer SLIMBUS_0_TX", "1"),
    // Codec: the SLIMbus channels of AIF1, both ways
    ("SLIM RX1 MUX", "AIF1_PB"),
    ("SLIM RX2 MUX", "AIF1_PB"),
    ("AIF1_CAP Mixer SLIM TX1", "1"),
    ("AIF1_CAP Mixer SLIM TX2", "1"),
    ("SLIM TX1 MUX", "DEC1"),
    ("SLIM TX2 MUX", "DEC2"),
    ("RX1 Digital Volume", "84"),
    ("RX2 Digital Volume", "84"),
    ("DEC1 Volume", "84"),
    ("DEC2 Volume", "84"),
    ("ADC1 Volume", "6"),
];

const MIC_ON: &[(&str, &str)] = &[("DEC1 MUX", "ADC1"), ("DEC2 MUX", "ADC1")];
const MIC_OFF: &[(&str, &str)] = &[("DEC1 MUX", "ZERO"), ("DEC2 MUX", "ZERO")];

const EARPIECE_ON: &[(&str, &str)] = &[
    ("RX1 MIX1 INP1", "RX1"),
    ("RX1 MIX1 INP2", "RX2"),
    ("CLASS_H_DSM MUX", "RX_HPHL"),
    ("DAC1 Switch", "1"),
];
const EARPIECE_OFF: &[(&str, &str)] = &[("DAC1 Switch", "0"), ("RX1 MIX1 INP1", "ZERO"), ("RX1 MIX1 INP2", "ZERO")];

const SPEAKER_ON: &[(&str, &str)] = &[
    ("RX3 MIX1 INP1", "RX1"),
    ("RX3 MIX1 INP2", "RX2"),
    ("RX3 Digital Volume", "78"),
    ("CLASS_H_DSM MUX", "RX_SPKR"),
    ("SPK DRV Volume", "7"),
    ("SPK DAC Switch", "1"),
];
const SPEAKER_OFF: &[(&str, &str)] = &[("SPK DAC Switch", "0"), ("RX3 MIX1 INP1", "ZERO"), ("RX3 MIX1 INP2", "ZERO")];

const STOP: &[(&str, &str)] = &[
    ("SLIMBUS_0_RX Voice Mixer CS-Voice", "0"),
    ("CS-Voice Capture Mixer SLIMBUS_0_TX", "0"),
];

// Internal codec (VoiceMMode1). Topologies: the ADSP's built-in ones,
// VSS_IVOCPROC_TOPOLOGY_ID_RX_DEFAULT (0x10F77) and TX_SM_ECNS (0x10F71).
// The Pixel 3a's ids (0x10010F87, 0x1000FFFB) are custom ones from its ACDB
// calibration file: on the realme XT (no ACDB loaded) the ADSP refused the
// session (CVP enable error 8), with these it starts.
const MM1_COMMON: &[(&str, &str)] = &[
    ("VoiceMMode1 RX Topology", "69495"),
    ("VoiceMMode1 TX Topology", "69489"),
    ("VoiceMMode1 Capture Mixer LPI_MI2S_TX_3", "1"),
    ("Digital CIC1 MUX", "AMIC"),
    ("Analog ADC1 Volume", "8"),
    ("Digital RX1 Digital Volume", "84"),
];
const MM1_MIC_ON: &[(&str, &str)] = &[("Digital DEC1 MUX", "ADC1")];
const MM1_MIC_OFF: &[(&str, &str)] = &[("Digital DEC1 MUX", "ZERO")];
const MM1_EARPIECE_ON: &[(&str, &str)] = &[
    ("LPI_MI2S_RX_0 Voice Mixer VoiceMMode1", "1"),
    ("Digital RX1 MIX1 INP1", "RX1"),
    ("Analog EAR_S", "Switch"),
];
const MM1_EARPIECE_OFF: &[(&str, &str)] = &[
    ("Analog EAR_S", "ZERO"),
    ("Digital RX1 MIX1 INP1", "ZERO"),
    ("LPI_MI2S_RX_0 Voice Mixer VoiceMMode1", "0"),
];
const MM1_SPEAKER_ON: &[(&str, &str)] = &[("TERT_MI2S_RX Voice Mixer VoiceMMode1", "1")];
const MM1_SPEAKER_OFF: &[(&str, &str)] = &[("TERT_MI2S_RX Voice Mixer VoiceMMode1", "0")];
const MM1_STOP: &[(&str, &str)] = &[("VoiceMMode1 Capture Mixer LPI_MI2S_TX_3", "0")];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    CsVoice,
    VoiceMMode1,
}

struct Routes {
    common: &'static [(&'static str, &'static str)],
    mic_on: &'static [(&'static str, &'static str)],
    mic_off: &'static [(&'static str, &'static str)],
    ear_on: &'static [(&'static str, &'static str)],
    ear_off: &'static [(&'static str, &'static str)],
    spk_on: &'static [(&'static str, &'static str)],
    spk_off: &'static [(&'static str, &'static str)],
    stop: &'static [(&'static str, &'static str)],
}

fn routes(k: Kind) -> Routes {
    match k {
        Kind::CsVoice => Routes {
            common: COMMON,
            mic_on: MIC_ON,
            mic_off: MIC_OFF,
            ear_on: EARPIECE_ON,
            ear_off: EARPIECE_OFF,
            spk_on: SPEAKER_ON,
            spk_off: SPEAKER_OFF,
            stop: STOP,
        },
        Kind::VoiceMMode1 => Routes {
            common: MM1_COMMON,
            mic_on: MM1_MIC_ON,
            mic_off: MM1_MIC_OFF,
            ear_on: MM1_EARPIECE_ON,
            ear_off: MM1_EARPIECE_OFF,
            spk_on: MM1_SPEAKER_ON,
            spk_off: MM1_SPEAKER_OFF,
            stop: MM1_STOP,
        },
    }
}

/// Card, device and kind of the voice front end, from /proc/asound/pcm
/// ("00-04: CS-Voice (*) :  : playback 1 : capture 1", or "VoiceMMode1")
pub fn voice_pcm(list: &str) -> Option<(u32, u32, Kind)> {
    let (line, kind) = list.lines().find_map(|l| {
        if l.contains("CS-Voice") {
            Some((l, Kind::CsVoice))
        } else if l.contains("VoiceMMode1") {
            Some((l, Kind::VoiceMMode1))
        } else {
            None
        }
    })?;
    let (c, d) = line.split(':').next()?.trim().split_once('-')?;
    Some((c.parse().ok()?, d.parse().ok()?, kind))
}

fn cset(card: u32, list: &[(&str, &str)]) {
    // one amixer for the whole list (stdin batch), so a route change is quick
    let mut script = String::new();
    for (name, val) in list {
        script.push_str(&format!("cset name='{name}' {val}\n"));
    }
    if let Ok(mut child) = Command::new("amixer")
        .args(["-q", "-c", &card.to_string(), "-s"])
        .stdin(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        if let Some(mut stdin) = child.stdin.take() {
            use std::io::Write;
            let _ = stdin.write_all(script.as_bytes());
        }
        let _ = child.wait();
    }
}

fn pcm() -> Option<(u32, u32, Kind)> {
    voice_pcm(&std::fs::read_to_string("/proc/asound/pcm").ok()?)
}

/// The VoiceMMode1 PCM held open in this process (playback and capture),
/// through libasound loaded at run time: opening it starts the voice
/// session, hw_params prepares the LPI MI2S back ends. No samples move.
#[cfg(feature = "native")]
mod hold {
    use std::ffi::{c_char, c_int, c_uint, c_void, CString};
    use std::sync::Mutex;

    type Open = unsafe extern "C" fn(*mut *mut c_void, *const c_char, c_int, c_int) -> c_int;
    type SetParams = unsafe extern "C" fn(*mut c_void, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int;
    type Close = unsafe extern "C" fn(*mut c_void) -> c_int;

    static HELD: Mutex<Vec<usize>> = Mutex::new(Vec::new());

    fn sym(name: &std::ffi::CStr) -> usize {
        unsafe {
            let h = libc::dlopen(c"libasound.so.2".as_ptr(), libc::RTLD_NOW | libc::RTLD_GLOBAL);
            if h.is_null() {
                return 0;
            }
            libc::dlsym(h, name.as_ptr()) as usize
        }
    }

    pub fn is_held() -> bool {
        !HELD.lock().unwrap().is_empty()
    }

    pub fn open(card: u32, dev: u32) -> bool {
        let (o, p) = (sym(c"snd_pcm_open"), sym(c"snd_pcm_set_params"));
        if o == 0 || p == 0 {
            eprintln!("voice: libasound not found");
            return false;
        }
        let (open, set): (Open, SetParams) = unsafe { (std::mem::transmute(o), std::mem::transmute(p)) };
        let name = CString::new(format!("hw:{card},{dev}")).unwrap();
        let mut held = HELD.lock().unwrap();
        for stream in [0, 1] {
            // playback (downlink), capture (uplink); S16_LE, interleaved, mono 8 kHz
            let mut h: *mut c_void = std::ptr::null_mut();
            let mut err = -1;
            for _ in 0..10 {
                err = unsafe { open(&mut h, name.as_ptr(), stream, 0) };
                if err == 0 {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(300));
            }
            if err != 0 {
                eprintln!("voice: open {name:?} stream {stream}: {err}");
                continue;
            }
            let err = unsafe { set(h, 2, 3, 1, 8000, 0, 500_000) };
            if err != 0 {
                eprintln!("voice: params stream {stream}: {err}");
            }
            held.push(h as usize);
        }
        !held.is_empty()
    }

    pub fn close() {
        let c = sym(c"snd_pcm_close");
        let mut held = HELD.lock().unwrap();
        if c != 0 {
            let close: Close = unsafe { std::mem::transmute(c) };
            for h in held.iter() {
                unsafe { close(*h as *mut c_void) };
            }
        }
        held.clear();
    }
}

#[cfg(not(feature = "native"))]
mod hold {
    pub fn is_held() -> bool {
        false
    }
    pub fn open(_: u32, _: u32) -> bool {
        false
    }
    pub fn close() {}
}

/// Call audio on, through the earpiece or the loudspeaker. Safe to call again.
pub fn start(speaker: bool) {
    let Some((card, dev, kind)) = pcm() else { return };
    let r = routes(kind);
    let running = match kind {
        Kind::CsVoice => {
            let mut h = HOLDER.lock().unwrap();
            h.as_mut().map(|c| matches!(c.try_wait(), Ok(None))).unwrap_or(false)
        }
        Kind::VoiceMMode1 => hold::is_held(),
    };
    if running {
        route(speaker);
        return;
    }
    cset(card, r.common);
    cset(card, r.mic_on);
    cset(card, if speaker { r.ear_off } else { r.spk_off });
    cset(card, if speaker { r.spk_on } else { r.ear_on });
    match kind {
        Kind::CsVoice => {
            *HOLDER.lock().unwrap() = Command::new("/usr/libexec/cheip-voice").arg(format!("hw:{card},{dev}")).spawn().ok();
        }
        Kind::VoiceMMode1 => {
            hold::open(card, dev);
        }
    }
}

/// Earpiece or loudspeaker during the call
pub fn route(speaker: bool) {
    let Some((card, dev, kind)) = pcm() else { return };
    let r = routes(kind);
    // VoiceMMode1: q6voice hands the AFE ports to the DSP only when the voice
    // session is created (both PCM directions open); a mixer change later only
    // moves the kernel's copy, the DSP keeps the old port and the call goes
    // silent both ways. So close the session, change the route, open it again.
    let reopen = kind == Kind::VoiceMMode1 && hold::is_held();
    if reopen {
        hold::close();
    }
    if speaker {
        cset(card, r.ear_off);
        cset(card, r.spk_on);
    } else {
        cset(card, r.spk_off);
        cset(card, r.ear_on);
    }
    if reopen {
        hold::open(card, dev);
    }
}

pub fn mute(on: bool) {
    let Some((card, _, kind)) = pcm() else { return };
    let r = routes(kind);
    cset(card, if on { r.mic_off } else { r.mic_on });
}

pub fn stop() {
    if let Some(mut c) = HOLDER.lock().unwrap().take() {
        let _ = c.kill();
        let _ = c.wait();
    }
    hold::close();
    let Some((card, _, kind)) = pcm() else { return };
    let r = routes(kind);
    cset(card, r.stop);
    cset(card, r.ear_off);
    cset(card, r.spk_off);
    cset(card, r.mic_off);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_voice_pcm() {
        let l = "00-00: MultiMedia1 (*) :  : playback 1\n00-01: MultiMedia2 (*) :  : capture 1\n00-04: CS-Voice (*) :  : playback 1 : capture 1\n";
        assert_eq!(voice_pcm(l), Some((0, 4, Kind::CsVoice)));
        assert_eq!(voice_pcm("00-00: MultiMedia1 (*) :  : playback 1\n"), None);
        let r = "00-03: MultiMedia4 (*) :  : playback 1 : capture 1\n00-04: VoiceMMode1 (*) :  : playback 1 : capture 1\n";
        assert_eq!(voice_pcm(r), Some((0, 4, Kind::VoiceMMode1)));
    }
}
