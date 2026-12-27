//! What the window makes of an atmosd that the test plays: one of another build, one that ends, and what it answers.

use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use atmos::Hub;
use atmos::feed::{Feed, JOBS, Lost, Work};
use atmos_protocol::view::Call;
use atmos_protocol::{DIALECT, wire};
use serde_json::{Value as Json, json};

use super::{Dir, until, why_lost};

/// What atmosd says first.
pub fn hello() -> Json {
    greeting(DIALECT)
}

fn greeting(dialect: &str) -> Json {
    json!({"event": "hello", "result": {"dialect": dialect}})
}

/// Whoever connects to this is sent these bytes, and nothing after them. Each connection stays open.
pub fn only_send(server: UnixListener, bytes: Vec<u8>) {
    std::thread::spawn(move || {
        let mut clients = Vec::new();
        for mut client in server.incoming().flatten() {
            let _ = client.write_all(&bytes);
            clients.push(client);
        }
    });
}

/// These messages as they are sent.
pub fn sent(messages: &[Json]) -> Vec<u8> {
    let mut bytes = Vec::new();
    messages.iter().for_each(|message| wire::write(&mut bytes, message).unwrap());
    bytes
}

/// A page with a volume of this.
fn page(volume: &str) -> Json {
    let item = json!({"kind": "setting", "key": "audio.volume", "label": "Volume", "value": volume});
    json!({"event": "page", "result": {"page": "sound", "sections": [{"title": "Output", "keys": ["audio.volume"]}], "items": [item]}})
}

/// A window with an atmosd that the test plays, once both know of each other.
fn greeted(dir: &Dir) -> (Feed, Arc<AtomicUsize>, UnixStream) {
    let server = UnixListener::bind(dir.socket()).unwrap();
    let (mut feed, wakes) = dir.feed(Hub::Sound);
    let (mut client, _) = server.accept().unwrap();
    client.write_all(&sent(&[hello()])).unwrap();
    // Being connected is news of its own. Before that nothing can be asked.
    until("connection", || wakes.load(Ordering::Relaxed) > 0);
    feed.receive();
    (feed, wakes, client)
}

#[test]
fn an_atmosd_that_does_not_fit_is_explained() {
    let refusal = json!({"ok": false, "error": {"message": "unknown page: x", "says": "There is no page x."}});
    let mut newer = greeting("something else");
    newer["result"]["replaced"] = json!(true);
    for (name, bytes, want) in [
        ("other", sent(&[greeting("something else")]), Lost::Mismatched),
        ("newer", sent(&[newer]), Lost::Updated),
        ("older", b"{\"event\":\"hello\",\"result\":{}}\n".to_vec(), Lost::Mismatched),
        ("refuses", sent(&[hello(), refusal]), Lost::Failed("There is no page x.".into())),
        ("silent", sent(&[hello()]), Lost::Hangs),
    ] {
        let dir = Dir::new(name);
        only_send(UnixListener::bind(dir.socket()).unwrap(), bytes);
        let (mut feed, _) = dir.feed(Hub::Sound);
        assert_eq!(why_lost(&mut feed), want, "{name}");
    }
}

/// One that is about to end may still take a call. The window waits for the next one, and says nothing of it.
#[test]
fn an_atmosd_that_hangs_up_at_once_is_called_again() {
    let dir = Dir::new("hangs-up");
    let server = UnixListener::bind(dir.socket()).unwrap();
    let (mut feed, _) = dir.feed(Hub::Sound);
    drop(server.accept().unwrap());
    let (mut client, _) = server.accept().unwrap();
    feed.receive();
    assert_eq!((feed.lost(), feed.heard()), (None, false));
    client.write_all(&sent(&[hello(), json!({"event": "frame", "result": {}})])).unwrap();
    until("connection", || {
        feed.receive();
        feed.heard()
    });
    assert_eq!(feed.lost(), None);

    // One that was heard and then hangs up did stop.
    drop(client);
    assert_eq!(why_lost(&mut feed), Lost::Stopped);
}

/// The window is woken for what is new about its page, and has it then.
#[test]
fn the_page_is_as_it_was_told_last() {
    let dir = Dir::new("told");
    let (mut feed, wakes, client) = greeted(&dir);
    for volume in ["5%", "6%"] {
        let before = wakes.load(Ordering::Relaxed);
        wire::write(&client, &page(volume)).unwrap();
        until("page", || wakes.load(Ordering::Relaxed) > before);
        assert!(feed.receive());
        assert_eq!(feed.page().unwrap().item("audio.volume").unwrap().value, volume);
    }
    assert!(!feed.receive(), "there is nothing new");
}

/// atmosd tells what was called off at the prompt for the password from what failed.
#[test]
fn what_was_called_off_is_no_failure() {
    let dir = Dir::new("dismissed");
    let (mut feed, _, client) = greeted(&dir);
    let firewall = Call::set("security.firewall", true);
    let mut went = |id: u32, code: &str| {
        feed.run(&firewall);
        let error = json!({"code": code, "message": "the reason", "says": "The reason."});
        assert!(feed.is_busy(&firewall.key));
        wire::write(&client, &json!({"id": id, "ok": false, "error": error})).unwrap();
        until("answer", || {
            feed.receive();
            !feed.is_busy(&firewall.key)
        });
        feed.work(&firewall.key).cloned()
    };
    assert_eq!(went(JOBS + 1, "dismissed"), None);
    assert_eq!(went(JOBS + 2, "denied"), Some(Work::Failed("The reason.".into(), None)));
}
