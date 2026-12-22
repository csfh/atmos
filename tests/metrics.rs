//! The window's metric feed against the real bin/atmosd, which `just build` makes. Each test has
//! its own socket, so none can reach an atmosd that is in use.

use std::io::Write;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use atmos::metrics::{BluetoothDevicesRow, CATALOGUE, Chart, Feed, Metric, Place, Reading, State, Value};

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

fn feed(dir: &Dir, atmosd: Option<PathBuf>) -> (Feed, Arc<AtomicUsize>) {
    let wakes = Arc::new(AtomicUsize::new(0));
    let count = wakes.clone();
    let mut feed = Feed::default();
    let place = Place { socket: Some(dir.socket()), atmosd, state: Some(dir.0.join("state")), unit: false };
    feed.connect_to(place, Arc::new(move || _ = count.fetch_add(1, Ordering::Relaxed)));
    (feed, wakes)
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
    assert!(Command::new("cp").arg("-r").arg(fixtures.join("before")).arg(dir.0.join("root")).status().unwrap().success());
    let _atmosd = Running(
        Command::new(atmosd()).arg("--root").arg(dir.0.join("root")).arg("--socket").arg(dir.socket()).arg("daemon").spawn().unwrap(),
    );
    while !dir.socket().exists() {
        std::thread::sleep(Duration::from_millis(5));
    }
    // Only now, or the window would start an atmosd that reads the real machine.
    let (mut feed, wakes) = feed(&dir, Some(atmosd()));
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
    feed.watch(&[Metric::BluetoothPowered, Metric::BluetoothDevices, Metric::PowerProfile, Metric::AudioVolume, Metric::HardwareModel]);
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

/// The window starts atmosd, says when it dies and brings it back. atmosd stays when it is let go.
#[test]
fn atmosd_outlives_the_window() {
    let dir = Dir::new("life");
    let (mut feed, _) = feed(&dir, Some(atmosd()));
    let deadline = Instant::now() + Duration::from_secs(5);
    while dir.pid().is_none() {
        assert!(Instant::now() < deadline, "atmosd waits for a page that shows metrics");
        std::thread::sleep(Duration::from_millis(5));
    }

    feed.watch(BOTH);
    let threads = wait_for(&mut feed, Metric::CpuThreadUsage, |r| r.state == State::Ok);
    assert!(!threads.by_number().is_empty() && threads.by_number().iter().all(|(_, v)| (0.0..=100.0).contains(v)));

    dir.signal("-KILL");
    let lost = wait_for(&mut feed, Metric::CpuThreadUsage, |r| r.state != State::Ok);
    assert_eq!((lost.state, lost.reason.as_deref()), (State::Stale, Some("atmosd stopped")));
    assert_eq!(lost.values.len(), threads.values.len());
    wait_for(&mut feed, Metric::CpuThreadUsage, |r| r.state == State::Ok);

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
    one.follow_chart(Some(&HOUR), 0.0);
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

    one.collect(false);
    switch(&mut one, false);
    dir.signal("-TERM");
    drop(one);
    let (mut two, _) = feed(&dir, Some(atmosd()));
    two.watch(shown);
    switch(&mut two, false);
    wait_for(&mut two, Metric::CpuUsage, |r| r.state == State::Ok);
    two.collect(true);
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

/// What the feed says about a server that sends `lines` and then stays quiet.
fn told_by(name: &str, lines: &str) -> Reading {
    let dir = Dir::new(name);
    let server = UnixListener::bind(dir.socket()).unwrap();
    let (mut feed, _) = feed(&dir, None);
    feed.watch(&[Metric::CpuUsage]);
    // The window connects once as it opens and again to watch. Each connection stays open.
    let lines = lines.to_string();
    std::thread::spawn(move || {
        let mut clients = Vec::new();
        for mut client in server.incoming().flatten() {
            let _ = client.write_all(lines.as_bytes());
            clients.push(client);
        }
    });
    wait_for(&mut feed, Metric::CpuUsage, |r| r.state != State::Pending)
}

#[test]
fn an_atmosd_that_does_not_fit_is_explained() {
    let hello = |catalogue: &str| format!("{{\"event\":\"hello\",\"result\":{{\"catalogue\":\"{catalogue}\"}}}}\n");
    for (name, lines, want) in [
        ("other", hello("something else"), "different build"),
        ("noise", hello(CATALOGUE) + "nonsense\n", "unreadable"),
        ("refuses", hello(CATALOGUE) + "{\"ok\":false,\"error\":{\"message\":\"unknown metric: x\"}}\n", "unknown metric: x"),
        ("silent", hello(CATALOGUE), "stopped answering"),
    ] {
        let reading = told_by(name, &lines);
        assert_eq!(reading.state, State::Unavailable, "{name}");
        assert!(reading.reason.as_deref().unwrap().contains(want), "{name}: {reading:?}");
    }
}

#[test]
fn an_atmosd_that_can_not_start_is_explained() {
    for (name, bin, want) in [("absent", None, "not found"), ("broken", Some(PathBuf::from("/usr/bin/false")), "just build")] {
        let dir = Dir::new(name);
        let (mut feed, _) = feed(&dir, bin);
        feed.watch(&[Metric::CpuUsage]);
        let reading = wait_for(&mut feed, Metric::CpuUsage, |r| r.state != State::Pending);
        assert_eq!(reading.state, State::Unavailable);
        assert!(reading.reason.as_deref().unwrap().contains(want), "{reading:?}");
    }
}
