//! Everything that atmosd tells and changes, by each way that leads to it: its socket, which the window has as well,
//! MCP, and the commands.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::process::Stdio;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use atmos::cli::Atmosd;
use serde_json::{Value as Json, json};

use super::*;

#[derive(Clone, Copy, Debug)]
enum Way {
    Socket,
    Agent,
    Commands,
}

/// What came of a change, of undoing it, or of making it again: why it was refused, what atmosd says of it, what the
/// setting is afterwards, if it was one, and how the machine is, which has a list of the programs that were run.
struct Outcome {
    refused: Option<String>,
    said: Option<Json>,
    value: Option<String>,
    machine: BTreeMap<String, String>,
}

fn socket(home: &Home) -> Atmosd {
    Atmosd::at(&home.0.join("run/atmos/atmosd.sock"), Duration::from_secs(10)).expect("atmosd is there")
}

/// What a tool of the MCP server answers, or why it doesn't.
fn call(home: &Home, tool: &str, given: &Json) -> Result<Json, String> {
    let mut mcp = home.command(Path::new(env!("CARGO_BIN_EXE_atmos")), &["mcp"]);
    let mut mcp = mcp.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let ask = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": tool, "arguments": given}});
    writeln!(mcp.stdin.take().unwrap(), "{ask}").unwrap();
    let out = mcp.wait_with_output().unwrap();
    let answer: Json = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    let result = &answer["result"];
    let text = result["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{answer}"));
    if result["isError"] == true { Err(text.into()) } else { Ok(serde_json::from_str(text).unwrap()) }
}

/// A value as somebody would type it.
fn typed(value: &Json) -> String {
    match value {
        Json::Bool(on) => if *on { "on" } else { "off" }.into(),
        Json::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Something to ask for: how it is said on the socket, as a tool for agents, and as a command.
struct Asked {
    socket: Json,
    tool: (&'static str, Json),
    command: Vec<String>,
}

impl Asked {
    /// One of the changes in testdata.
    fn change(what: &Json) -> Asked {
        if let Some(name) = what["set"].as_str() {
            let to = &what["to"];
            return Asked {
                socket: json!({"op": "metrics.set", "key": name, "value": to}),
                tool: ("set", json!({"name": name, "value": to})),
                command: vec!["set".into(), name.into(), typed(to)],
            };
        }
        let (action, with) = (what["run"].as_str().unwrap(), &what["with"]);
        let given = with.as_object().unwrap().iter().map(|(name, value)| format!("{name}={}", typed(value)));
        Asked {
            socket: json!({"op": "actions.run", "key": action, "value": with}),
            tool: ("run", json!({"action": action, "with": with})),
            command: ["run".into(), action.into()].into_iter().chain(given).collect(),
        }
    }

    /// The last change once more: undone, or made again.
    fn turn(which: &'static str) -> Asked {
        let socket = json!({"op": format!("changes.{which}")});
        Asked { socket, tool: (which, json!({})), command: vec![which.into()] }
    }

    fn by(&self, way: Way, home: &Home) -> (Option<String>, Option<Json>) {
        let result = match way {
            Way::Socket => socket(home).ask(self.socket.clone()),
            Way::Agent => call(home, self.tool.0, &self.tool.1),
            Way::Commands => {
                let args: Vec<&str> = self.command.iter().map(String::as_str).collect();
                let out = home.run(Path::new(env!("CARGO_BIN_EXE_atmos")), &args);
                let why = String::from_utf8(out.stderr).unwrap();
                // It answers in words, which other tests look at.
                return (why.trim_end().strip_prefix("atmos: ").map(Into::into), None);
            }
        };
        match result {
            Ok(said) => (None, Some(timeless(said))),
            Err(why) => (Some(why), None),
        }
    }
}

/// What a setting is now, by the way that it was changed.
fn value(way: Way, home: &Home, name: &str) -> String {
    let names = json!({"names": [name]});
    let read = match way {
        Way::Socket => socket(home).ask(json!({"op": "metrics.get", "names": [name]})).unwrap(),
        Way::Agent => call(home, "read", &names).unwrap(),
        Way::Commands => return home.atmos(&["get", name]),
    };
    let reading = &read["readings"][0];
    format!("{} {}", reading["state"], timeless(reading["values"].clone()))
}

/// Every file of a made-up machine with what is in it.
fn files(root: &Path) -> BTreeMap<String, String> {
    let mut all = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for path in fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()) {
            if path.is_symlink() {
                all.push((path.clone(), fs::read_link(&path).unwrap().display().to_string()));
            } else if path.is_dir() {
                folders.push(path);
            } else {
                all.push((path.clone(), String::from_utf8_lossy(&fs::read(&path).unwrap_or_default()).into()));
            }
        }
    }
    let here = root.to_str().unwrap();
    let short = |path: &Path| undated(path.strip_prefix(root).unwrap().to_str().unwrap());
    all.into_iter().map(|(path, text)| (short(&path), text.replace(here, ""))).collect()
}

/// Makes a change on a machine of its own, undoes it, and makes it again. A setting must be as before once it is
/// undone, and as it was set once it is made again.
fn outcomes(way: Way, which: usize, what: &Json) -> Vec<Outcome> {
    let home = Home::new(&format!("way-{which}-{way:?}"));
    let (_running, root) = obliging(&home);
    let now = || what["set"].as_str().map(|name| value(way, &home, name));
    let before = now();
    let mut all: Vec<Outcome> = Vec::new();
    for asked in [Asked::change(what), Asked::turn("undo"), Asked::turn("redo")] {
        let (refused, said) = asked.by(way, &home);
        let stop = refused.is_some();
        all.push(Outcome { refused, said, value: now(), machine: files(&root) });
        if stop {
            break;
        }
    }
    if let [set, undone, again] = &all[..] {
        assert_eq!((&undone.value, &again.value), (&before, &set.value), "{what} by {way:?}");
        assert!(set.value.is_none() || set.value != before, "{what} by {way:?} changes nothing");
    }
    all
}

/// Whatever can be changed can be by each way, and the same comes of it: of the change, of undoing it, and of making it
/// again. Every setting is there with a change that goes all the way. An action may have nothing to undo, or refuse.
#[test]
fn every_change_can_be_made_by_every_way() {
    let changes: Vec<Json> = serde_json::from_slice(&fs::read(common::testdata("changes.json")).unwrap()).unwrap();
    let home = Home::new("ways");
    let _running = made_up(&home);
    let all = socket(&home).ask(json!({"op": "metrics.list"})).unwrap();
    let named = |of: &Json| of["name"].as_str().unwrap().to_string();
    let settings = all["metrics"].as_array().unwrap().iter().filter(|metric| metric["writable"] == true).map(named);
    let settings: BTreeSet<String> = settings.collect();
    let actions = all["actions"].as_array().unwrap().iter().map(named);
    let there: BTreeSet<String> = settings.iter().cloned().chain(actions).collect();
    let tried = changes.iter().map(|one| one["set"].as_str().or(one["run"].as_str()).unwrap().to_string());
    assert_eq!(tried.collect::<BTreeSet<_>>(), there);

    let (next, wrong, turned) = (AtomicUsize::new(0), Mutex::new(Vec::new()), Mutex::new(BTreeSet::new()));
    let work = || {
        loop {
            let which = next.fetch_add(1, Ordering::Relaxed);
            let Some(what) = changes.get(which) else { return };
            let [window, agent, commands] =
                within_a_minute(|| [Way::Socket, Way::Agent, Way::Commands].map(|way| outcomes(way, which, what)));
            let all_the_way = window.iter().filter(|one| one.refused.is_none()).count() == 3;
            if let Some(setting) = what["set"].as_str().filter(|_| all_the_way) {
                turned.lock().unwrap().insert(setting.to_string());
            }
            // The made-up machine takes a value as it is or not at all, so another one is a mistake of atmosd.
            if let Some(why) = window[0].refused.as_ref().filter(|why| why.contains("a different value")) {
                wrong.lock().unwrap().push(format!("{what}: {why}"));
            }
            for (way, other) in [(Way::Agent, agent), (Way::Commands, commands)] {
                assert_eq!(other.len(), window.len(), "{what} by {way:?}");
                for (window, other) in window.iter().zip(&other) {
                    if let Some(difference) = difference(window, other) {
                        wrong.lock().unwrap().push(format!("{what} by {way:?}: {difference}"));
                    }
                }
            }
        }
    };
    std::thread::scope(|threads| (0..16).for_each(|_| _ = threads.spawn(work)));
    let wrong = wrong.into_inner().unwrap();
    assert!(wrong.is_empty(), "{} differ:\n{}", wrong.len(), wrong.join("\n"));
    assert_eq!(turned.into_inner().unwrap(), settings, "some are never set, undone and set again");
}

/// What `all` comes to with the clock on one minute from beginning to end. A reminder for half past two is set as the
/// minutes until then, which are fewer a minute later.
fn within_a_minute<T>(all: impl Fn() -> T) -> T {
    let minute = || SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs() / 60;
    loop {
        let (began, came) = (minute(), all());
        if minute() == began {
            return came;
        }
    }
}

/// Where something else came of a change than by the socket.
fn difference(window: &Outcome, other: &Outcome) -> Option<String> {
    if window.refused != other.refused {
        return Some(format!("{:?}, not {:?}", other.refused, window.refused));
    }
    if other.said.is_some() && window.said != other.said {
        return Some(format!("{:?}, not {:?}", other.said, window.said));
    }
    let files: BTreeSet<_> = window.machine.keys().chain(other.machine.keys()).collect();
    let file = files.into_iter().find(|file| window.machine.get(*file) != other.machine.get(*file))?;
    Some(format!("{file}: {:?}, not {:?}", other.machine.get(file), window.machine.get(file)))
}

/// Without when it was, which is never the same, and what only agents are told: that there is nothing to tell. JSON
/// has one kind of number, where the socket has two.
fn timeless(said: Json) -> Json {
    /// In 2001. Nothing else is that large a number.
    const TIME: f64 = 1e12;
    let same = |(name, value): (String, Json)| {
        let time = name == "when" || value.as_f64().is_some_and(|number| number > TIME);
        (!time && value != NOTHING).then(|| (name, timeless(value)))
    };
    match said {
        Json::Object(all) => all.into_iter().filter_map(same).collect(),
        Json::Array(all) => all.into_iter().map(timeless).collect(),
        Json::Number(number) => json!(number.as_f64()),
        Json::String(text) => undated(&text).into(),
        other => other,
    }
}

const NOTHING: &str = "Done. Nothing in the list of changes is different.";

/// The same for the name of a folder that a reset copies files to.
fn undated(text: &str) -> String {
    match text.split_once("before-reset-") {
        Some((before, after)) => format!("{before}{}", after.trim_start_matches(|c: char| c.is_ascii_digit())),
        None => text.into(),
    }
}

/// Whether `atmos get` has all of a reading: a line for each value or row of it, or why there is none.
fn is_printed(reading: &Json, printed: &str) -> bool {
    let name = format!("{}\t", typed(&reading["name"]));
    let mut lines: Vec<&str> = printed.lines().filter_map(|line| line.strip_prefix(&name)).collect();
    if reading["state"] != "ok" {
        return lines == [format!("{}: {}", typed(&reading["state"]), typed(&reading["reason"]))];
    }
    if let Some(rows) = reading["rows"].as_array() {
        let row = |line: &str| serde_json::from_str(line).map(timeless).unwrap_or_default();
        let same = |(line, had): (&&str, &Json)| row(line) == timeless(had.clone());
        return if rows.is_empty() {
            lines == ["none"]
        } else {
            lines.len() == rows.len() && lines.iter().zip(rows).all(same)
        };
    }
    // They are in another order.
    let values = reading["values"].as_object().unwrap();
    for of in values.keys().filter(|of| !of.is_empty()) {
        let Some(at) = lines.iter().position(|line| line.starts_with(&format!("{of}\t"))) else { return false };
        lines.remove(at);
    }
    lines.len() == usize::from(values.contains_key(""))
}

/// Whatever can be read can be read by each way, and it is the same.
#[test]
fn everything_can_be_read_by_every_way() {
    let home = Home::new("reads");
    let _running = made_up(&home);
    let all = socket(&home).ask(json!({"op": "metrics.list"})).unwrap();
    let names: Vec<&str> = all["metrics"].as_array().unwrap().iter().map(|one| one["name"].as_str().unwrap()).collect();
    let mut read = socket(&home).ask(json!({"op": "metrics.get", "names": names})).unwrap();
    let agents = call(&home, "read", &json!({"names": names})).unwrap();
    for (window, agent) in read["readings"].as_array().unwrap().iter().zip(agents["readings"].as_array().unwrap()) {
        assert_eq!(timeless(window.clone()), timeless(agent.clone()));
    }
    let Json::Array(readings) = read["readings"].take() else { panic!("{read}") };
    assert_eq!(readings.iter().map(|one| one["name"].as_str().unwrap()).collect::<Vec<_>>(), names);
    let there = readings.iter().filter(|one| one["state"] == "ok").count();
    assert!(there + 10 > names.len(), "only {there} of {} have a value", names.len());

    let printed = home.atmos(&["get"]);
    let missing: Vec<_> = readings.iter().filter(|reading| !is_printed(reading, &printed)).collect();
    assert!(missing.is_empty(), "{missing:?}");
}
