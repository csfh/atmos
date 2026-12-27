//! What atmosd sends to be shown: pages, the rows of lists, what is in drawings, and what is around the pages.
//! What each part is for is said where it comes from.

// Generated from backend/internal/view and backend/internal/drawings by `just build`. Do not edit.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::or_none;

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Attention {
    pub count: i64,
    pub says: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Busy {
    pub caption: Said,
    pub old: bool,
    #[serde(deserialize_with = "or_none")]
    pub threads: Vec<Thread>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Button {
    pub label: String,
    pub does: Option<Call>,
    pub asks: Option<Dialog>,
    pub file: Option<File>,
    pub copies: String,
    pub danger: bool,
    pub waits: String,
    #[serde(deserialize_with = "or_none")]
    pub meanwhile: Vec<Stage>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Call {
    pub op: String,
    pub name: String,
    pub value: Json,
    pub key: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Checked {
    #[serde(deserialize_with = "or_none")]
    pub fields: BTreeMap<String, Note>,
    #[serde(deserialize_with = "or_none")]
    pub written: BTreeMap<String, String>,
    #[serde(deserialize_with = "or_none")]
    pub hidden: BTreeMap<String, bool>,
    pub button: String,
    pub value: Option<f64>,
    pub same: bool,
    pub call: Option<Call>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Choice {
    pub key: String,
    pub name: String,
    pub value: String,
    pub on: bool,
    pub removes: Option<Button>,
    pub colors: Option<Colors>,
    pub picture: String,
    #[serde(deserialize_with = "or_none")]
    pub icons: Vec<String>,
    pub waits: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub dark: bool,
    pub background: String,
    pub foreground: String,
    pub accent: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    pub form: String,
    pub model: Said,
    pub system: Said,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Dialog {
    pub title: String,
    pub body: String,
    #[serde(deserialize_with = "or_none")]
    pub fields: Vec<Field>,
    pub button: String,
    pub danger: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Entry {
    pub key: String,
    pub title: String,
    pub apart: String,
    pub mark: Option<Mark>,
    #[serde(deserialize_with = "or_none")]
    pub detail: Vec<String>,
    pub went: Option<Went>,
    pub placed: bool,
    pub explains: bool,
    pub code: String,
    pub value: String,
    pub version: bool,
    pub newer: String,
    pub amount: Option<String>,
    pub exact: String,
    #[serde(deserialize_with = "or_none")]
    pub keys: Vec<String>,
    pub alert: bool,
    pub level: Option<f64>,
    pub switch: Option<Switch>,
    pub slide: Option<Slide>,
    #[serde(deserialize_with = "or_none")]
    pub picks: Vec<Pick>,
    #[serde(deserialize_with = "or_none")]
    pub buttons: Vec<Button>,
    #[serde(deserialize_with = "or_none")]
    pub asides: Vec<Button>,
    pub moves: Option<Call>,
    pub copies: String,
    pub leads: Option<Place>,
    pub heading: Option<Box<Entry>>,
    #[serde(rename = "for")]
    pub stands_for: Option<Box<Entry>>,
    pub later: bool,
    pub hidden: bool,
    #[serde(deserialize_with = "or_none")]
    pub tells: Vec<String>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Field {
    pub name: String,
    pub label: String,
    pub now: String,
    pub suggested: bool,
    pub example: String,
    pub secret: bool,
    pub optional: bool,
    pub long: bool,
    pub named: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct File {
    pub kind: String,
    pub title: String,
    #[serde(deserialize_with = "or_none")]
    pub endings: Vec<String>,
    pub name: String,
    pub from: String,
    pub into: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Format {
    pub time: bool,
    pub times: f64,
    pub decimals: i64,
    pub short: bool,
    pub threes: bool,
    pub unit: String,
    pub zero: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Found {
    pub asked: String,
    pub says: String,
    pub more: String,
    pub reading: bool,
    pub query: String,
    #[serde(deserialize_with = "or_none")]
    pub results: Vec<Result>,
    pub none: String,
    pub instead: Option<Result>,
    pub free: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    #[serde(deserialize_with = "or_none")]
    pub attention: BTreeMap<String, Attention>,
    pub undo: String,
    pub redo: String,
    #[serde(deserialize_with = "or_none")]
    pub trials: Vec<Trial>,
    #[serde(deserialize_with = "or_none")]
    pub favorites: Vec<String>,
    pub look: Look,
    pub kept: Kept,
    pub service: Service,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Gallery {
    pub setting: String,
    pub label: String,
    pub reading: bool,
    pub none: String,
    pub above: String,
    pub below: String,
    #[serde(deserialize_with = "or_none")]
    pub choices: Vec<Choice>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Ground {
    pub reading: bool,
    pub hint: String,
    #[serde(deserialize_with = "or_none")]
    pub displays: Vec<Placed>,
    pub reach: Point,
    pub tells: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Heads {
    pub rows: String,
    pub value: String,
    pub amount: String,
    pub switches: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct InMemory {
    pub used: f64,
    #[serde(deserialize_with = "or_none")]
    pub parts: Vec<Part>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    pub kind: Kind,
    pub key: String,
    pub label: String,
    pub hint: String,
    pub reading: bool,
    pub soon: String,
    pub absent: bool,
    pub value: String,
    pub meter: Option<Meter>,
    pub whole: bool,
    pub picture: Option<String>,
    pub copies: String,
    pub copying: String,
    pub alert: bool,
    pub waits: bool,
    pub switch: Option<Switch>,
    pub slide: Option<Slide>,
    pub pick: Option<Pick>,
    #[serde(deserialize_with = "or_none")]
    pub buttons: Vec<Button>,
    pub count: String,
    pub leads: Option<Place>,
    #[serde(rename = "for")]
    #[serde(deserialize_with = "or_none")]
    pub stands_for: Vec<String>,
    pub list: Option<Listed>,
    #[serde(deserialize_with = "or_none")]
    pub rows: Vec<Entry>,
    pub remark: Option<Remark>,
    pub drawing: String,
    pub of: Json,
    pub metric: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub compact: Option<bool>,
    pub span: String,
    #[serde(deserialize_with = "or_none")]
    pub orders: BTreeMap<String, i64>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Setting,
    Reading,
    Button,
    List,
    Link,
    Note,
    Chart,
    Drawing,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Line {
    pub name: String,
    #[serde(deserialize_with = "or_none")]
    pub points: Vec<Sample>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Listed {
    pub none: String,
    pub filled: String,
    pub well: bool,
    pub find: String,
    pub along: String,
    pub holds: String,
    #[serde(deserialize_with = "or_none")]
    pub orders: Vec<String>,
    pub heads: Option<Heads>,
    pub long: bool,
    pub restless: bool,
    pub cards: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    #[serde(deserialize_with = "or_none")]
    pub colors: BTreeMap<String, String>,
    pub text_size: Option<f64>,
    pub rounding: Option<f64>,
    pub still: bool,
    pub contrast: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mark {
    pub kind: String,
    pub of: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Meter {
    pub label: String,
    pub level: f64,
    pub charge: bool,
    pub draining: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Moved {
    #[serde(deserialize_with = "or_none")]
    pub displays: Vec<Placed>,
    pub does: Option<Call>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Note {
    pub text: String,
    pub error: bool,
    pub lacks: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Offered {
    pub value: String,
    pub label: String,
    pub icon: String,
    #[serde(deserialize_with = "or_none")]
    pub also: Vec<String>,
    pub about: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    #[serde(deserialize_with = "or_none")]
    pub options: Vec<Offered>,
    pub says: String,
    #[serde(deserialize_with = "or_none")]
    pub known: BTreeMap<String, String>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Outcome {
    pub says: String,
    pub short: bool,
    pub at: Option<Place>,
    pub of: String,
    pub back: Option<Call>,
    pub elsewhere: String,
    pub added: Option<Place>,
    pub heard: String,
    pub next: Option<Button>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Outline {
    pub title: String,
    #[serde(deserialize_with = "or_none")]
    pub keys: Vec<String>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Part {
    pub kind: String,
    pub label: String,
    pub value: Said,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Pick {
    pub label: String,
    pub now: String,
    #[serde(deserialize_with = "or_none")]
    pub options: Vec<Offered>,
    pub does: Call,
    pub into: String,
    #[serde(deserialize_with = "or_none")]
    pub other: BTreeMap<String, Call>,
    pub file: Option<File>,
    pub plain: String,
    pub find: String,
    pub fixed: bool,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    pub page: String,
    pub key: String,
    pub entry: String,
    pub setting: String,
    pub find: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Placed {
    pub name: String,
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub called: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Plot {
    pub metric: String,
    pub from: i64,
    pub to: i64,
    pub step: i64,
    pub ago: String,
    pub half: String,
    pub blank: String,
    pub which: String,
    pub top: f64,
    #[serde(deserialize_with = "or_none")]
    pub ticks: Vec<String>,
    #[serde(deserialize_with = "or_none")]
    pub lines: Vec<Line>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Point {
    pub x: i64,
    pub y: i64,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Recent {
    pub label: String,
    #[serde(deserialize_with = "or_none")]
    pub line: Vec<[f64; 2]>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Remark {
    pub says: String,
    pub why: String,
    pub brief: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Result {
    pub label: String,
    pub kind: String,
    pub group: String,
    pub page: String,
    pub section: String,
    pub at: String,
    pub place: Place,
    pub mark: Option<Mark>,
    pub keys: String,
    pub colors: Option<Colors>,
    pub all: bool,
    pub why: Option<Why>,
    pub missing: String,
    #[serde(deserialize_with = "or_none")]
    pub buttons: Vec<Button>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Said {
    pub reading: bool,
    pub says: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sample {
    pub at: i64,
    pub average: f64,
    pub highest: f64,
    pub says: String,
    pub peak: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Scale {
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub usual: Option<f64>,
    #[serde(deserialize_with = "or_none")]
    pub stops: Vec<f64>,
    pub write: Format,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Screen {
    pub reading: bool,
    pub label: String,
    #[serde(deserialize_with = "or_none")]
    pub settings: BTreeMap<String, Json>,
    pub wallpaper: String,
    pub bar: Option<[Vec<Sign>; 3]>,
    #[serde(deserialize_with = "or_none")]
    pub dock: Vec<String>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Service {
    pub title: String,
    pub about: String,
    pub record: Option<Switch>,
    pub hint: String,
    pub log: Button,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sign {
    pub of: String,
    pub kind: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Slide {
    pub label: String,
    pub name: String,
    pub value: Option<f64>,
    pub none: String,
    pub scale: Scale,
    pub does: Call,
    pub into: String,
    pub as_text: bool,
    pub mute: Option<Switch>,
    pub rests: bool,
    pub why: String,
    pub asks: Option<Dialog>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Sought {
    pub list: String,
    pub query: String,
    #[serde(deserialize_with = "or_none")]
    pub rows: BTreeMap<String, Vec<String>>,
    pub count: i64,
    pub of: i64,
    pub keys: bool,
    pub says: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Stage {
    pub after: f64,
    pub says: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Swatches {
    pub setting: String,
    pub label: String,
    pub hint: String,
    pub reading: bool,
    pub none: String,
    pub pick: Option<Pick>,
    #[serde(deserialize_with = "or_none")]
    pub colors: BTreeMap<String, String>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Switch {
    pub label: String,
    pub on: bool,
    pub turns: Call,
    pub back: Call,
    pub asks: Option<Dialog>,
    pub waits: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Thread {
    pub number: i64,
    pub name: String,
    pub usage: f64,
    pub says: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Tile {
    pub setting: String,
    pub label: String,
    pub reading: bool,
    pub says: String,
    pub more: bool,
    pub switch: Option<Switch>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Trial {
    pub id: String,
    pub asks: String,
    pub change: String,
    pub heard: String,
    pub name: String,
    pub until: f64,
    pub made: Place,
    pub keep: Call,
    pub undo: Call,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Update {
    pub page: String,
    #[serde(deserialize_with = "or_none")]
    pub sections: Vec<Outline>,
    #[serde(deserialize_with = "or_none")]
    pub items: Vec<Item>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Vital {
    pub label: String,
    pub value: Said,
    #[serde(deserialize_with = "or_none")]
    pub captions: Vec<String>,
    pub meter: Option<Meter>,
    pub recent: Option<Recent>,
    pub leads: Option<Place>,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Wellness {
    pub wrong: Option<bool>,
    pub says: String,
    pub more: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Went {
    pub was: String,
    pub now: String,
}

#[derive(Clone, PartialEq, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Why {
    pub sentence: String,
    pub part: String,
    pub asked: String,
}
