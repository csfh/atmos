//! The window's metric feed against the real bin/atmosd, which `just build` makes. Each test has
//! its own socket, so none can reach an atmosd that is in use.

use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use atmos::metrics::{
    ABSENT, BluetoothDevicesRow, CATALOGUE, Chart, Feed, Metric, Picture, Reading, State, Value, Work, wire,
};
use atmos::{AppState, Hub};
use rune::{Env, Runtime};
use serde_json::json;

const BOTH: &[Metric] = &[Metric::CpuThreadUsage, Metric::CpuUsage];

fn package(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn atmosd() -> PathBuf {
    let bin = package("bin/atmosd");
    assert!(bin.is_file(), "bin/atmosd is missing: run `just build`");
    bin
}

/// A directory of the test's own. At the end it is removed, and any atmosd on its socket stopped.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("atmos-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    fn socket(&self) -> PathBuf {
        self.0.join("s")
    }

    /// The atmosd on this test's socket, and no other.
    fn pid(&self) -> Option<u32> {
        let pattern = format!("--socket {} daemon", self.socket().display());
        let out = Command::new("pgrep").args(["-f", "--", &pattern]).output().unwrap();
        String::from_utf8(out.stdout).unwrap().lines().next()?.parse().ok()
    }

    fn signal(&self, signal: &str) {
        let pid = self.pid().expect("no atmosd");
        assert!(Command::new("kill").args([signal, &pid.to_string()]).status().unwrap().success());
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        if let Some(pid) = self.pid() {
            let _ = Command::new("kill").args(["-KILL", &pid.to_string()]).status();
        }
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Starts this atmosd on the socket of the test, once one from before has ended.
fn start(dir: &Dir, atmosd: &Path) {
    while dir.pid().is_some() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut command = Command::new(atmosd);
    command.arg("--state").arg(dir.0.join("state")).arg("--socket").arg(dir.socket()).arg("daemon");
    let mut child = command.spawn().unwrap();
    std::thread::spawn(move || child.wait());
}

/// What a window has of this atmosd, or of whatever else is at the socket of the test, and how often it was woken.
fn feed(dir: &Dir, atmosd: Option<PathBuf>) -> (Feed, Arc<AtomicUsize>) {
    if let Some(atmosd) = atmosd {
        start(dir, &atmosd);
    }
    let wakes = Arc::new(AtomicUsize::new(0));
    let count = wakes.clone();
    let mut feed = Feed::default();
    feed.connect_to(Some(dir.socket()), Arc::new(move || _ = count.fetch_add(1, Ordering::Relaxed)));
    (feed, wakes)
}

/// A picture of one pixel.
const RED: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9cc8\xa0\xa0\x00\x00\x02\xa4\x01\x01\xe3L\xa7-\x00\x00\x00\x00IEND\xaeB`\x82";

/// The size of a picture, or None when it is known that there is none.
fn picture(feed: &mut Feed, file: &str) -> Option<[u32; 2]> {
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        feed.receive();
        feed.follow_pictures();
        match feed.picture(file) {
            Picture::There(image) => return image.size(),
            Picture::Missing => return None,
            Picture::Coming => assert!(Instant::now() < deadline, "no answer about {file}"),
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Why there is no atmosd, once that is known. What was never read stays pending meanwhile.
fn why_lost(feed: &mut Feed) -> String {
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        feed.receive();
        if let Some(reason) = feed.lost() {
            assert_eq!(feed.get(Metric::CpuUsage).state, State::Pending);
            return reason.into();
        }
        assert!(Instant::now() < deadline, "atmosd isn't missed");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn wait_for(feed: &mut Feed, metric: Metric, done: impl Fn(&Reading) -> bool) -> Reading {
    let deadline = Instant::now() + Duration::from_secs(12);
    loop {
        feed.receive();
        let reading = feed.get(metric);
        if done(reading) {
            return reading.clone();
        }
        assert!(Instant::now() < deadline, "still {reading:?}");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The Go fixtures, read by atmosd and received here, give the values the Go tests expect.
#[test]
fn a_known_machine_gives_the_expected_values() {
    let dir = Dir::new("known");
    let stat = dir.0.join("root/proc/stat");
    let fixtures = package("backend/internal/metrics/testdata");
    assert!(
        Command::new("cp").arg("-r").arg(fixtures.join("before")).arg(dir.0.join("root")).status().unwrap().success()
    );
    let _atmosd = Running(
        Command::new(atmosd())
            .arg("--root")
            .arg(dir.0.join("root"))
            .arg("--socket")
            .arg(dir.socket())
            .arg("daemon")
            .spawn()
            .unwrap(),
    );
    while !dir.socket().exists() {
        std::thread::sleep(Duration::from_millis(5));
    }
    // Only now, or the window would start an atmosd that reads the real machine.
    let (mut feed, wakes) = feed(&dir, None);
    feed.watch(BOTH);
    assert_eq!(feed.get(Metric::CpuUsage).state, State::Pending);

    // Counters that stand still have no answer, and none is made up.
    let still = wait_for(&mut feed, Metric::CpuThreadUsage, |r| r.state != State::Pending);
    assert_eq!((still.state, still.values.len()), (State::Failed, 0), "{still:?}");

    std::fs::copy(fixtures.join("after/proc/stat"), dir.0.join("next")).unwrap();
    std::fs::rename(dir.0.join("next"), &stat).unwrap();
    let threads = wait_for(&mut feed, Metric::CpuThreadUsage, |r| !r.values.is_empty());
    assert_eq!(threads.by_number(), [(0, 0.0), (1, 25.0), (2, 55.0), (10, 100.0)]);
    let total = wait_for(&mut feed, Metric::CpuUsage, |r| !r.values.is_empty());
    assert_eq!(total.number(), Some(25.0));
    assert!(total.at > 0 && wakes.load(Ordering::Relaxed) > 0);

    // The other kinds.
    feed.watch(&[
        Metric::BluetoothPowered,
        Metric::BluetoothDevices,
        Metric::PowerProfile,
        Metric::AudioVolume,
        Metric::HardwareModel,
    ]);
    let mut read = |metric| wait_for(&mut feed, metric, |r| r.state == State::Ok);
    assert_eq!(read(Metric::BluetoothPowered).flag(), Some(true));
    assert_eq!(read(Metric::PowerProfile).value(), Some(&Value::Text("power-saver".into())));
    assert_eq!(read(Metric::AudioVolume).number(), Some(125.0));
    assert_eq!(read(Metric::HardwareModel).value(), Some(&Value::Text("Framework Laptop 13".into())));
    read(Metric::BluetoothDevices);
    let devices = feed.table::<BluetoothDevicesRow>();
    let shown: Vec<_> = devices.iter().map(|d| (d.name.as_str(), d.connected, d.battery)).collect();
    assert_eq!(shown, [("Headset", true, Some(80.0)), ("Keyboard", false, None)]);
}

/// What is changed without atmosd fails at once, in words that say so by themselves.
/// The window reads no files. Pictures come from atmosd, too, also those of a page with many.
#[test]
fn atmosd_sends_the_pictures() {
    let dir = Dir::new("pictures");
    let (mut feed, _) = feed(&dir, Some(atmosd()));
    feed.watch(BOTH);
    let own = dir.0.join("red.png").display().to_string();
    let none = dir.0.join("none").display().to_string();
    std::fs::write(&own, RED).unwrap();
    assert_eq!(picture(&mut feed, &own), Some([1, 1]));
    assert_eq!(picture(&mut feed, &none), None);
    // One question is asked at a time, so many files are no more than one of them.
    let many: Vec<_> = (0..200).map(|n| dir.0.join(n.to_string())).collect();
    many.iter().for_each(|file| std::fs::copy(&own, file).map(drop).unwrap());
    for file in &many {
        feed.picture(file.to_str().unwrap());
    }
    for file in &many {
        assert_eq!(picture(&mut feed, file.to_str().unwrap()), Some([1, 1]));
    }
}

#[test]
fn a_change_without_atmosd_fails() {
    let dir = Dir::new("alone");
    let (mut feed, _) = feed(&dir, None);
    feed.watch(BOTH);
    assert_eq!(why_lost(&mut feed), ABSENT);
    feed.set(Metric::AudioMuted, Value::Flag(true));
    let failed = Work::Failed("the Atmos service was not connected".into(), None);
    assert_eq!(feed.work(Metric::AudioMuted.name()), Some(&failed));
}

/// The window says when atmosd dies, and goes on once it is back. atmosd stays when its window is let go.
#[test]
fn atmosd_outlives_the_window() {
    let dir = Dir::new("life");
    let (mut feed, _) = feed(&dir, Some(atmosd()));
    feed.watch(BOTH);
    let threads = wait_for(&mut feed, Metric::CpuThreadUsage, |r| r.state == State::Ok);
    assert!(!threads.by_number().is_empty() && threads.by_number().iter().all(|(_, v)| (0.0..=100.0).contains(v)));

    dir.signal("-KILL");
    let lost = wait_for(&mut feed, Metric::CpuThreadUsage, |r| r.state != State::Ok);
    assert_eq!((lost.state, &lost.reason, feed.lost()), (State::Stale, &None, Some("the Atmos service stopped")));
    assert_eq!(lost.values.len(), threads.values.len());
    start(&dir, &atmosd());
    wait_for(&mut feed, Metric::CpuThreadUsage, |r| r.state == State::Ok);
    assert_eq!(feed.lost(), None);

    let pid = dir.pid();
    drop(feed);
    std::thread::sleep(Duration::from_millis(500));
    assert!(pid.is_some() && dir.pid() == pid, "atmosd left with its window");
}

static HOUR: Chart = Chart { metric: Metric::CpuUsage, span_ms: 3_600_000, points: 60 };

/// Collecting is on until it is paused, stays paused over a restart, and never stops live readings.
#[test]
fn collecting_can_be_paused() {
    let dir = Dir::new("pause");
    let switch = |feed: &mut Feed, on| _ = wait_for(feed, Metric::HistoryCollecting, |r| r.flag() == Some(on));
    let shown = &[Metric::CpuUsage, Metric::HistoryCollecting];
    let (mut one, _) = feed(&dir, Some(atmosd()));
    one.watch(shown);
    one.follow_charts(&[HOUR], 0.0);
    switch(&mut one, true);
    let deadline = Instant::now() + Duration::from_secs(5);
    let history = loop {
        one.receive();
        if let Some(found) = one.history(Metric::CpuUsage) {
            break found.unwrap().clone();
        }
        assert!(Instant::now() < deadline, "no history came");
        std::thread::sleep(Duration::from_millis(5));
    };
    assert_eq!((history.to - history.from, history.step_ms), (HOUR.span_ms, 60_000));

    one.set(Metric::HistoryCollecting, Value::Flag(false));
    switch(&mut one, false);
    dir.signal("-TERM");
    drop(one);
    let (mut two, _) = feed(&dir, Some(atmosd()));
    two.watch(shown);
    switch(&mut two, false);
    wait_for(&mut two, Metric::CpuUsage, |r| r.state == State::Ok);
    two.set(Metric::HistoryCollecting, Value::Flag(true));
    switch(&mut two, true);
    assert!(dir.0.join("state/history.db").is_file());
}

/// A history that can't be opened is explained, and live readings go on without it.
#[test]
fn a_broken_history_is_explained() {
    let dir = Dir::new("unreadable");
    std::fs::create_dir_all(dir.0.join("state")).unwrap();
    let file = dir.0.join("state/history.db");
    std::fs::write(&file, "this is not a database, however long it goes on").unwrap();
    let (mut feed, _) = feed(&dir, Some(atmosd()));
    feed.watch(&[Metric::CpuUsage, Metric::HistoryCollecting]);
    let switch = wait_for(&mut feed, Metric::HistoryCollecting, |r| r.state != State::Pending);
    let reason = switch.reason.unwrap_or_default();
    assert!(reason.contains("can't be opened") && reason.contains("history.db"), "{reason}");
    wait_for(&mut feed, Metric::CpuUsage, |r| r.state == State::Ok);
    assert!(std::fs::read_to_string(&file).unwrap().starts_with("this is not"), "the file was replaced");
}

/// A build that takes atmosd's place on disk takes over, with or without a window.
#[test]
fn a_new_build_takes_over() {
    let dir = Dir::new("build");
    let bin = dir.0.join("atmosd");
    let install = || {
        std::fs::copy(atmosd(), dir.0.join("next")).unwrap();
        std::fs::rename(dir.0.join("next"), &bin).unwrap();
    };
    install();
    let (mut feed, _) = feed(&dir, Some(bin.clone()));
    feed.watch(&[Metric::CpuUsage]);
    wait_for(&mut feed, Metric::CpuUsage, |r| r.state == State::Ok);
    let runs = || std::fs::read_link(format!("/proc/{}/exe", dir.pid().unwrap_or_default())).unwrap_or_default();
    assert_eq!(runs(), bin);
    install();
    assert_ne!(runs(), bin, "the old build should run from a deleted file");
    let swapped = now_ms();
    let deadline = Instant::now() + Duration::from_secs(8);
    while runs() != bin {
        assert!(Instant::now() < deadline, "still running {:?}", runs());
        std::thread::sleep(Duration::from_millis(20));
    }
    let again = wait_for(&mut feed, Metric::CpuUsage, |r| r.state == State::Ok && r.at > swapped + 5000);
    assert!(again.number().is_some());
}

fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64
}

/// What the feed says about a server that sends `bytes` and then stays quiet.
fn told_by(name: &str, bytes: Vec<u8>) -> String {
    let dir = Dir::new(name);
    let server = UnixListener::bind(dir.socket()).unwrap();
    let (mut feed, _) = feed(&dir, None);
    feed.watch(&[Metric::CpuUsage]);
    // Each connection stays open.
    std::thread::spawn(move || {
        let mut clients = Vec::new();
        for mut client in server.incoming().flatten() {
            let _ = client.write_all(&bytes);
            clients.push(client);
        }
    });
    why_lost(&mut feed)
}

/// How atmosd greets.
fn hello() -> Vec<u8> {
    let mut bytes = Vec::new();
    wire::write(&mut bytes, &json!({"event": "hello", "result": {"catalogue": CATALOGUE}})).unwrap();
    bytes
}

/// The system still connects to an atmosd that hangs. That doesn't make it one that answers, and it is
/// sent no change, which it would make whenever it goes on.
#[test]
fn an_atmosd_that_hangs_stays_lost() {
    let dir = Dir::new("hangs");
    let server = UnixListener::bind(dir.socket()).unwrap();
    let (mut feed, _) = feed(&dir, None);
    feed.watch(&[Metric::CpuUsage]);
    assert!(why_lost(&mut feed).contains("stopped answering"));
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        feed.receive();
        assert!(feed.lost().is_some(), "it counts as back");
        std::thread::sleep(Duration::from_millis(5));
    }
    feed.set(Metric::HistoryCollecting, Value::Flag(false));
    assert!(matches!(feed.work(Metric::HistoryCollecting.name()), Some(Work::Failed(..))));
    // It goes on.
    std::thread::spawn(move || {
        let mut clients = Vec::new();
        for mut client in server.incoming().flatten() {
            let _ = client.write_all(&hello());
            clients.push(client);
        }
    });
    let there = Instant::now();
    while feed.lost().is_some() {
        feed.receive();
        assert!(there.elapsed() < Duration::from_secs(2), "it isn't found again");
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// It starts again when it is asked to, as the same process, and nobody is told that it was gone.
#[test]
fn a_window_can_have_atmosd_restart() {
    let dir = Dir::new("again");
    let (mut feed, _) = feed(&dir, Some(atmosd()));
    feed.watch(&[Metric::MemoryUsage]);
    wait_for(&mut feed, Metric::MemoryUsage, |r| r.state == State::Ok);
    let (pid, asked) = (dir.pid(), Instant::now());
    feed.restart();
    assert!(feed.restarting());
    while feed.restarting() {
        feed.receive();
        assert_eq!(feed.lost(), None);
        assert!(asked.elapsed() < Duration::from_secs(12), "it isn't back");
        std::thread::sleep(Duration::from_millis(5));
    }
    let back = now_ms();
    wait_for(&mut feed, Metric::MemoryUsage, |r| r.state == State::Ok && r.at >= back);
    assert!(pid.is_some() && dir.pid() == pid);
}

/// Another start of Atmos has the open window do what it is for. That goes through atmosd, and on after that was
/// away.
#[test]
fn the_second_window_is_the_first() {
    use atmos::single::{Asked, Start, meet};
    use atmos::state::Call;
    let dir = Dir::new("windows");
    let asked = |hub: Hub| Asked { call: Some(Call::Page(hub)), token: "a token".into() };
    assert!(matches!(meet(&dir.socket(), "here", &asked(Hub::Home)), Start::First(_)), "without an atmosd");
    start(&dir, &atmosd());
    while UnixStream::connect(dir.socket()).is_err() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let Start::First(listener) = meet(&dir.socket(), "here", &asked(Hub::Home)) else { panic!("it is the first") };
    let (tell, told) = std::sync::mpsc::channel();
    listener.serve(move |asked, done| {
        // One that hangs says nothing.
        if asked.call != Some(Call::Page(Hub::Power)) {
            done();
        }
        tell.send(asked).unwrap();
    });
    assert!(matches!(meet(&dir.socket(), "here", &asked(Hub::Sound)), Start::Shown));
    assert_eq!(told.recv().unwrap(), asked(Hub::Sound));
    assert!(matches!(meet(&dir.socket(), "elsewhere", &asked(Hub::Sound)), Start::First(_)), "another desktop");

    dir.signal("-KILL");
    std::thread::sleep(Duration::from_millis(100));
    start(&dir, &atmosd());
    let back = Instant::now();
    // Until it has said that it is there, another would open.
    while !matches!(meet(&dir.socket(), "here", &asked(Hub::Idle)), Start::Shown) {
        assert!(back.elapsed() < Duration::from_secs(8), "it isn't known any more");
        std::thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(told.recv().unwrap(), asked(Hub::Idle));
    assert!(matches!(meet(&dir.socket(), "here", &asked(Hub::Power)), Start::First(_)), "it opens its own then");
}

#[test]
fn an_atmosd_that_does_not_fit_is_explained() {
    let sends = |messages: &[serde_json::Value]| {
        let mut bytes = Vec::new();
        messages.iter().for_each(|m| wire::write(&mut bytes, m).unwrap());
        bytes
    };
    let hello = |catalogue: &str| json!({"event": "hello", "result": {"catalogue": catalogue}});
    for (name, bytes, want) in [
        ("other", sends(&[hello("something else")]), "different build"),
        ("older", b"{\"event\":\"hello\",\"result\":{}}\n".to_vec(), "different build"),
        (
            "refuses",
            sends(&[hello(CATALOGUE), json!({"ok": false, "error": {"message": "unknown metric: x"}})]),
            "unknown metric: x",
        ),
        ("silent", sends(&[hello(CATALOGUE)]), "stopped answering"),
    ] {
        let reason = told_by(name, bytes);
        assert!(reason.contains(want), "{name}: {reason}");
    }
}

/// The page is only drawn again for a reading that says something new.
#[test]
fn a_reading_that_repeats_the_last_is_no_news() {
    let dir = Dir::new("repeats");
    let server = UnixListener::bind(dir.socket()).unwrap();
    let (mut feed, wakes) = feed(&dir, None);
    feed.watch(&[Metric::CpuUsage]);
    let (mut client, _) = server.accept().unwrap();
    wire::write(&client, &json!({"event": "hello", "result": {"catalogue": CATALOGUE}})).unwrap();
    let mut send = |state: &str, at: i64, value: f64| {
        // Being connected is news of its own.
        let deadline = Instant::now() + Duration::from_secs(5);
        while wakes.load(Ordering::Relaxed) == 0 {
            assert!(Instant::now() < deadline, "not connected");
            std::thread::sleep(Duration::from_millis(1));
        }
        feed.receive();
        let before = wakes.load(Ordering::Relaxed);
        let result = json!({"name": "cpu.usage", "state": state, "at": at, "values": {"": value}});
        wire::write(&mut client, &json!({"event": "metric", "result": result})).unwrap();
        while wakes.load(Ordering::Relaxed) == before {
            assert!(Instant::now() < deadline, "no reading");
            std::thread::sleep(Duration::from_millis(1));
        }
        (feed.receive(), feed.get(Metric::CpuUsage).at)
    };
    assert_eq!(send("ok", 1000, 5.0), (true, 1000));
    assert_eq!(send("ok", 2000, 5.0), (false, 2000), "only its time is new");
    assert_eq!(send("ok", 3000, 6.0), (true, 3000));
    assert_eq!(send("stale", 3000, 6.0), (true, 3000));
}

/// For a window that nobody sees, which takes no news, atmosd stops reading. It goes on as the window is back, and
/// what was read before is there until then.
#[test]
fn nothing_is_read_for_a_window_that_is_not_seen() {
    let dir = Dir::new("unseen");
    let (mut feed, wakes) = feed(&dir, Some(atmosd()));
    feed.watch(BOTH);
    wait_for(&mut feed, Metric::CpuUsage, |r| r.state == State::Ok);
    // As long as it is taken, it goes on.
    let count = |secs: f32| {
        let before = wakes.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_secs_f32(secs));
        wakes.load(Ordering::Relaxed) - before
    };
    assert!(count(2.5) >= 1);
    feed.receive();
    count(13.0);
    assert_eq!(count(3.5), 0, "it is still read");
    assert_eq!(feed.lost(), None);

    feed.receive();
    assert_eq!(feed.get(Metric::CpuUsage).state, State::Ok);
    // What was recorded meanwhile may come first.
    let back = now_ms();
    wait_for(&mut feed, Metric::CpuUsage, |r| r.at >= back);
    assert!(count(2.5) >= 1);
}

/// atmosd tells what was called off at the prompt for the password from what failed.
#[test]
fn what_was_called_off_is_no_failure() {
    let dir = Dir::new("dismissed");
    let server = UnixListener::bind(dir.socket()).unwrap();
    let (mut feed, wakes) = feed(&dir, None);
    feed.watch(&[Metric::CpuUsage]);
    let (client, _) = server.accept().unwrap();
    wire::write(&client, &json!({"event": "hello", "result": {"catalogue": CATALOGUE}})).unwrap();
    // Being connected is news of its own. Before that nothing can be asked.
    let deadline = Instant::now() + Duration::from_secs(5);
    while wakes.load(Ordering::Relaxed) == 0 {
        assert!(Instant::now() < deadline, "not connected");
        std::thread::sleep(Duration::from_millis(1));
    }
    let key = Metric::SecurityFirewall.name();
    let mut went = |id: u32, code: &str| {
        feed.set(Metric::SecurityFirewall, Value::Flag(true));
        let error = json!({"code": code, "message": "the reason"});
        let deadline = Instant::now() + Duration::from_secs(5);
        assert_eq!(feed.work(key), Some(&Work::Busy));
        wire::write(&client, &json!({"id": id, "ok": false, "error": error})).unwrap();
        while feed.work(key) == Some(&Work::Busy) {
            assert!(Instant::now() < deadline, "no answer");
            feed.receive();
            std::thread::sleep(Duration::from_millis(1));
        }
        feed.work(key).cloned()
    };
    assert_eq!(went(1_000_001, "dismissed"), None);
    assert_eq!(went(1_000_002, "denied"), Some(Work::Failed("the reason".into(), None)));
}

/// The window asks for what a search goes through once its field has the focus, and lets go of it after.
#[test]
fn a_search_has_atmosd_read_the_names() {
    let dir = Dir::new("names");
    let fixtures = package("backend/internal/metrics/testdata");
    let root = dir.0.join("root");
    assert!(Command::new("cp").arg("-r").arg(fixtures.join("before")).arg(&root).status().unwrap().success());
    let mut atmosd_ = Command::new(atmosd());
    atmosd_.arg("--root").arg(&root).arg("--socket").arg(dir.socket()).arg("daemon");
    let _atmosd = Running(atmosd_.spawn().unwrap());
    while !dir.socket().exists() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut s = AppState { active_hub: Hub::Home, ..AppState::default() };
    s.metrics = feed(&dir, None).0;
    let mut rt = Runtime::new(s, atmos::view, (1040.0, 700.0), Env::new(true, 1.0));
    rt.poll = Some(atmos::live::poll);
    let wait = |rt: &mut Runtime<AppState>, what: &str, done: &dyn Fn(&AppState) -> bool| {
        let from = Instant::now();
        while !done(&rt.state) {
            assert!(from.elapsed() < Duration::from_secs(12), "still no {what}");
            rt.frame(0.016);
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    wait(&mut rt, "page", &|s| s.metrics.get(Metric::MemoryUsage).state == State::Ok);
    assert_eq!(rt.state.metrics.get(Metric::AppsInstalled).state, State::Pending);
    rt.state.open_search();
    for table in atmos::pages::THINGS {
        wait(&mut rt, table.name(), &|s| s.metrics.get(table).state != State::Pending);
    }
    rt.state.search.query = "tokyo".into();
    assert_eq!(rt.state.found()[0].name(), "Tokyo Night");
    // The page was read all the while.
    assert_eq!(rt.state.metrics.get(Metric::MemoryUsage).state, State::Ok);
    rt.state.clear_search();
    rt.state.search.field.focused = false;
    wait(&mut rt, "end", &|s| s.metrics.get(Metric::AppsInstalled).state == State::Pending);
}

/// What a window has seen, and how it was set to show that, is there for the next one before that is drawn. All of
/// it comes from atmosd. Without one, a window opens all the same.
#[test]
fn a_window_opens_like_the_last_one() {
    let dir = Dir::new("last");
    let root = dir.0.join("root");
    let fixtures = package("backend/internal/metrics/testdata/before");
    assert!(Command::new("cp").arg("-r").arg(fixtures).arg(&root).status().unwrap().success());
    let mut command = Command::new(atmosd());
    command.arg("--root").arg(&root).arg("--socket").arg(dir.socket()).arg("--state").arg(dir.0.join("state"));
    let running = Running(command.arg("daemon").spawn().unwrap());
    while UnixStream::connect(dir.socket()).is_err() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let window = || {
        let mut s = AppState { active_hub: Hub::Sound, ..AppState::default() };
        s.metrics = feed(&dir, None).0;
        atmos::live::begin(&mut s);
        s
    };
    let first = window();
    assert_eq!((&first.views, &first.memory), (&Default::default(), &Default::default()));
    let mut rt = Runtime::new(first, atmos::view, (1040.0, 700.0), Env::new(true, 1.0));
    rt.poll = Some(atmos::live::poll);
    rt.frame(0.016);
    assert!(rt.state.fold_sidebar());
    rt.state.look_back(atmos::state::Span::Month);
    let deadline = Instant::now() + Duration::from_secs(12);
    while rt.state.memory.lists.is_empty() || rt.state.memory.news().is_some() {
        assert!(Instant::now() < deadline, "{:?}", rt.state.memory);
        rt.frame(0.016);
        std::thread::sleep(Duration::from_millis(5));
    }
    // A change is answered once the setting has been read back.
    wait_for(&mut rt.state.metrics, Metric::AtmosChartSpan, |r| {
        r.values.values().any(|v| *v == Value::Text("month".into()))
    });
    let next = window();
    assert_eq!(next.views, rt.state.views);
    assert!(next.views.folded && !next.memory.colors.is_empty());
    assert_eq!(next.memory.lists, rt.state.memory.lists);
    assert!(next.metrics.table::<atmos::metrics::AtmosChangesRow>().is_empty(), "it is no change to undo");

    drop(running);
    std::fs::remove_file(dir.socket()).unwrap();
    let from = Instant::now();
    assert_eq!(window().views, Default::default());
    assert!(from.elapsed() < Duration::from_secs(1), "it waited {:?}", from.elapsed());
}

/// An atmosd that comes back by itself, as after an update, is found at once, not with the next try. That
/// also holds right after the window was opened.
#[test]
fn an_atmosd_that_another_starts_is_found_soon() {
    let dir = Dir::new("back");
    let start = || {
        let mut command = Command::new(atmosd());
        command.arg("--root").arg(package("backend/internal/metrics/testdata/before"));
        let running = Running(command.arg("--socket").arg(dir.socket()).arg("daemon").spawn().unwrap());
        while UnixStream::connect(dir.socket()).is_err() {
            std::thread::sleep(Duration::from_millis(5));
        }
        running
    };
    let (mut feed, _) = feed(&dir, None);
    feed.watch(&[Metric::MemoryUsage]);
    for wait in [2500, 700] {
        // Past the first try, which waits for one that was just started.
        std::thread::sleep(Duration::from_millis(wait));
        feed.receive();
        assert!(feed.lost().is_some());
        let atmosd = start();
        let there = Instant::now();
        while feed.lost().is_some() {
            feed.receive();
            assert!(there.elapsed() < Duration::from_millis(1000), "it isn't found");
            std::thread::sleep(Duration::from_millis(5));
        }
        wait_for(&mut feed, Metric::MemoryUsage, |r| r.state == State::Ok);
        drop(atmosd);
    }
}

/// All `.rs` files in a folder that are part of the program rather than of its tests.
fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push(path);
        }
    }
    found.retain(|path| !path.components().any(|part| part.as_os_str() == "tests") && !path.ends_with("tests.rs"));
}

/// The window reads and changes nothing by itself. Only the socket of atmosd leads out of it, so what it can do
/// agents and the command line can do as well.
#[test]
fn the_window_only_talks_to_atmosd() {
    /// What reaches something else: programs, files, and other connections.
    const ELSEWHERE: [&str; 8] =
        ["Command::", ".spawn()", "fs::", "File::", "OpenOptions", "UnixListener", "UnixDatagram", "TcpStream"];
    /// Becoming the program that an update has put in place of this one, and which of the two it is.
    const ITSELF: [&str; 3] =
        ["use std::os::unix::fs::MetadataExt;", "std::fs::metadata(\"/proc/self/exe\")", "Command::new(program)"];
    let src = package("src");
    let mut files = Vec::new();
    sources(&src, &mut files);
    assert!(files.len() > 100, "{files:?}");
    for file in files {
        let name = file.strip_prefix(&src).unwrap().to_str().unwrap().to_string();
        // The commands that install atmosd, start it, and talk to it themselves.
        if name.starts_with("cli/") {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let program = text.split("#[cfg(test)]").next().unwrap();
        for line in program.lines().map(str::trim).filter(|line| !line.starts_with("//")) {
            let known =
                name == "single.rs" && (ITSELF.iter().any(|own| line.contains(own)) || line.starts_with("use "));
            assert!(known || !ELSEWHERE.iter().any(|way| line.contains(way)), "{name} goes around atmosd: {line}");
            let connects = line.contains("UnixStream") && !name.starts_with("metrics/link/");
            assert!(!connects, "{name} has a connection of its own: {line}");
            let commands = line.contains("cli::") && name != "start.rs" && line != "use crate::cli::Atmosd;";
            assert!(!commands, "{name} does what a command is for: {line}");
        }
    }
}
