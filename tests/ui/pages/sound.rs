//! Sound and recordings.

use crate::{app, asked, machine, plain, press, rect_of, settle, single, texts};
use atmos::metrics::{Metric, Reading, State, Value};
use atmos::{AppState, Hub};
use rune::Runtime;
use serde_json::json;

/// What is heard in a recording is chosen, and no longer said beside each button.
#[test]
fn the_sound_of_recordings_is_chosen() {
    let mut rt = app(machine(Hub::Capture), (1040.0, 1400.0));
    assert!(!texts(&rt).iter().any(|t| t.contains("Includes sound")));
    press(&mut rt, "capture.recording_sound-trigger");
    settle(&mut rt);
    let both = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("Desktop and microphone")).unwrap().rect;
    let (x, y) = (both[0] + both[2] / 2.0, both[1] + both[3] / 2.0);
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    settle(&mut rt);
    let asked = asked(&mut rt);
    assert_eq!((&asked["key"], &asked["value"]), (&json!("capture.recording_sound"), &json!("both")));
}

/// A recording that is to have the microphone says when that won't be heard, in the room of what it says else.
#[test]
fn a_muted_microphone_is_told_before_recording() {
    let row = |sound: &str, muted: bool, volume: f64, width: f32| {
        let mut s = machine(Hub::Capture);
        s.metrics.put(Metric::CaptureRecordingSound, single(State::Ok, Value::Text(sound.into())));
        s.metrics.put(Metric::AudioMicrophoneMuted, single(State::Ok, Value::Flag(muted)));
        s.metrics.put(Metric::AudioMicrophoneVolume, single(State::Ok, Value::Number(volume)));
        let rt = app(s, (width, 1400.0));
        let said = texts(&rt).into_iter().find(|t| t.contains("microphone") && t.contains("Sound page"));
        (said, rect_of(&rt, "/capture.recording_sound")[3])
    };
    let shown = atmos::pages::metrics(Hub::Capture);
    assert!([Metric::AudioMicrophoneMuted, Metric::AudioMicrophoneVolume].iter().all(|m| shown.contains(m)));
    for width in [1040.0, 560.0] {
        let (none, high) = row("desktop", true, 0.0, width);
        assert_eq!(none, None);
        assert_eq!(row("both", false, 50.0, width), (None, high));
        assert_eq!(row("both", true, 50.0, width), (Some("Your microphone is muted on the Sound page.".into()), high));
        let silent = "Your microphone volume is 0% on the Sound page.";
        assert_eq!(row("microphone", false, 0.0, width), (Some(silent.into()), high));
    }
}

/// A machine without a microphone or speakers says so once for each, and what needs them can't be pressed.
#[test]
fn missing_sound_devices_are_told_once() {
    let without = |hub: Hub, width: f32| {
        let mut s = machine(hub);
        let none = |why: &str| Reading { state: State::Unavailable, reason: Some(why.into()), ..Reading::default() };
        let of_microphone = [Metric::AudioInput, Metric::AudioMicrophoneVolume, Metric::AudioMicrophoneMuted];
        for metric in of_microphone.into_iter().chain([Metric::AudioMicrophoneUse]) {
            s.metrics.put(metric, none("no microphone"));
        }
        for metric in [Metric::AudioOutput, Metric::AudioVolume, Metric::AudioMuted] {
            s.metrics.put(metric, none("no speakers or headphones"));
        }
        s.metrics.put(Metric::CaptureRecordingSound, single(State::Ok, Value::Text("both".into())));
        app(s, (width, 1400.0))
    };
    let count = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().filter(|t| *t == what).count();
    for width in [1040.0, 560.0] {
        let mut rt = without(Hub::Sound, width);
        for what in
            ["No microphone", "No speakers or headphones", "Needs a microphone.", "Needs speakers or headphones."]
        {
            assert_eq!(count(&rt, what), 1, "{what}: {:?}", texts(&rt));
        }
        for button in ["audio.test button", "audio.test_microphone button"] {
            press(&mut rt, button);
        }
        assert!(rt.state.metrics.unsent.is_empty());
        assert_eq!(count(&without(Hub::Capture, width), "No microphone is connected."), 1);
        assert_eq!(count(&without(Hub::Home, width), "No speakers or headphones"), 1);
    }
}

/// The desktop has one command to begin and to end a recording, so "Record" would end the one that runs.
#[test]
fn a_recording_is_not_ended_by_another() {
    let recording = |on: bool| single(State::Ok, Value::Flag(on));
    let mut s = machine(Hub::Capture);
    s.metrics.put(Metric::CaptureRecording, recording(true));
    let mut rt = app(s, (1040.0, 1400.0));
    let first = "Stop the running recording first.";
    let told = |rt: &Runtime<AppState>| texts(rt).iter().filter(|t| *t == first).count();
    let buttons = |rt: &Runtime<AppState>| {
        let all: Vec<_> = rt.elements().into_iter().filter(|e| e.text.as_deref() == Some("Record")).collect();
        all.iter().map(|e| (e.rect[0] + e.rect[2] / 2.0, e.rect[1] + e.rect[3] / 2.0)).collect::<Vec<_>>()
    };
    assert_eq!((told(&rt), buttons(&rt).len()), (2, 2));
    for (x, y) in buttons(&rt) {
        rt.pointer_down(x, y);
        rt.frame(1.0 / 60.0);
        rt.pointer_up(x, y);
        settle(&mut rt);
    }
    assert!(rt.state.metrics.unsent.is_empty(), "it would end the recording");
    rt.state.metrics.put(Metric::CaptureRecording, recording(false));
    rt.invalidate();
    settle(&mut rt);
    assert_eq!(told(&rt), 0);
    let (x, y) = buttons(&rt)[0];
    rt.pointer_down(x, y);
    rt.frame(1.0 / 60.0);
    rt.pointer_up(x, y);
    settle(&mut rt);
    assert_eq!(asked(&mut rt)["key"], "capture.record");
}

/// How long a recording has been going on is told as recorders do, and nothing of it once it has ended.
#[test]
fn a_recording_tells_its_length() {
    let mut s = machine(Hub::Capture);
    s.metrics.put(Metric::CaptureRecording, single(State::Ok, Value::Flag(true)));
    let mut rt = app(s, (560.0, 1400.0));
    let status = |rt: &Runtime<AppState>| texts(rt).into_iter().find(|t| t.contains("ecording") && t.contains('·'));
    let row = rect_of(&rt, "/capture.recording");
    assert_eq!(status(&rt), None);
    for (time, told) in [(0.4, "0:00"), (59.9, "0:59"), (134.0, "2:14"), (3729.0, "1:02:09"), (90_000.0, "25:00:00")] {
        rt.state.metrics.put(Metric::CaptureRecordingTime, single(State::Ok, Value::Number(time)));
        rt.invalidate();
        settle(&mut rt);
        assert_eq!(status(&rt).unwrap(), format!("Recording · {told}"));
        assert_eq!(rect_of(&rt, "/capture.recording"), row, "nothing moves");
    }
    rt.state.metrics.put(Metric::CaptureRecording, single(State::Ok, Value::Flag(false)));
    rt.invalidate();
    settle(&mut rt);
    assert!(status(&rt).is_none() && texts(&rt).contains(&"Not recording".into()));
}

/// Where captures are saved can be opened from there. A folder that is not there yet says so in its row, and only
/// there.
#[test]
fn the_folder_of_the_captures_opens() {
    let mut rt = app(machine(Hub::Capture), (560.0, 1400.0));
    for (metric, recordings) in [(Metric::CaptureScreenshotFolder, false), (Metric::CaptureRecordingFolder, true)] {
        let row = |rt: &Runtime<AppState>| rect_of(rt, &format!("/{}", metric.name()));
        let was = row(&rt);
        press(&mut rt, &format!("{} open", metric.name()));
        let id = rt.state.metrics.unsent.last().expect("nothing was asked for")["id"].as_u64().unwrap() as u32;
        let value = json!({"recordings": recordings});
        assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "capture.open_folder", "value": value}));
        rt.state.metrics.answer(id, Err("this folder doesn't exist yet".into()));
        rt.invalidate();
        settle(&mut rt);
        let told = texts(&rt).iter().filter(|t| plain(t) == "This folder doesn't exist yet.").count();
        assert_eq!(told, 1 + usize::from(recordings), "{metric:?}");
        assert_eq!(row(&rt), was, "{metric:?}: it moves");
    }
}

/// Whether the right thing plays can be heard, and not while it is muted.
#[test]
fn the_sound_can_be_tested() {
    let play = "audio.test button";
    let muted = |on: bool| {
        let mut s = machine(Hub::Sound);
        s.metrics.put(Metric::AudioMuted, single(State::Ok, Value::Flag(on)));
        app(s, (1040.0, 900.0))
    };
    let mut rt = muted(true);
    press(&mut rt, play);
    assert!(rt.state.metrics.unsent.is_empty() && texts(&rt).contains(&"Turn off Mute first.".into()));
    let mut rt = muted(false);
    press(&mut rt, play);
    assert_eq!(asked(&mut rt), json!({"op": "actions.run", "key": "audio.test", "value": {}}));

    // Each says what keeps it from being heard, by the name it has on the page. The microphone needs
    // the sound too, and its own switch isn't the one that is meant then.
    let of = |microphone: (bool, f64), sound: (bool, f64)| {
        let mut s = machine(Hub::Sound);
        let muted = [(Metric::AudioMicrophoneMuted, microphone.0), (Metric::AudioMuted, sound.0)];
        let volumes = [(Metric::AudioMicrophoneVolume, microphone.1), (Metric::AudioVolume, sound.1)];
        for (metric, on) in muted {
            s.metrics.put(metric, single(State::Ok, Value::Flag(on)));
        }
        for (metric, volume) in volumes {
            s.metrics.put(metric, single(State::Ok, Value::Number(volume)));
        }
        app(s, (560.0, 900.0))
    };
    let (fine, muted, silent) = ((false, 40.0), (true, 40.0), (false, 0.0));
    let height = |rt: &Runtime<AppState>, action: &str| rect_of(rt, &format!("/{action}"))[3];
    let usual = of(fine, fine);
    for (microphone, sound, action, first) in [
        (muted, fine, "audio.test_microphone", "Turn off Mute microphone first."),
        (silent, fine, "audio.test_microphone", "Turn up Microphone volume first."),
        (fine, muted, "audio.test_microphone", "Turn off Mute under Output first."),
        (fine, silent, "audio.test_microphone", "Turn up Volume under Output first."),
        (fine, muted, "audio.test", "Turn off Mute first."),
        (fine, silent, "audio.test", "Turn up Volume first."),
        (muted, fine, "audio.test", ""),
        (fine, fine, "audio.test_microphone", ""),
    ] {
        let mut rt = of(microphone, sound);
        press(&mut rt, &format!("{action} button"));
        assert_eq!(rt.state.metrics.unsent.is_empty(), !first.is_empty(), "{first}");
        assert!(first.is_empty() || texts(&rt).iter().any(|t| t == first), "{first}");
        assert_eq!(height(&rt, action), height(&usual, action), "{first} makes the row higher");
    }
}

/// The test of the microphone says when to speak, and when that is over.
#[test]
fn the_microphone_test_says_when_to_speak() {
    let mut s = machine(Hub::Sound);
    for muted in [Metric::AudioMicrophoneMuted, Metric::AudioMuted] {
        s.metrics.put(muted, single(State::Ok, Value::Flag(false)));
    }
    let mut rt = app(s, (1040.0, 900.0));
    rt.poll = Some(atmos::live::poll);
    let says = |rt: &Runtime<AppState>, what: &str| texts(rt).iter().any(|t| t == what);
    let row = |rt: &Runtime<AppState>| rect_of(rt, "/audio.test_microphone");
    let before = row(&rt);
    // `press` lets a second and a half pass.
    press(&mut rt, "audio.test_microphone button");
    assert!(says(&rt, "Speak now…") && !says(&rt, "Working…"));
    settle(&mut rt);
    settle(&mut rt);
    assert!(says(&rt, "Playing it back…") && !says(&rt, "Speak now…"));
    assert_eq!(row(&rt), before);
    rt.state.metrics.answer(1_000_001, Ok(Default::default()));
    rt.invalidate();
    settle(&mut rt);
    assert!(!says(&rt, "Playing it back…") && rt.state.listening.is_none());
}
