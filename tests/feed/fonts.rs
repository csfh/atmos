//! The font for code, which is a setting, so the window has it from atmosd.

use std::time::Duration;

use atmos::cli::Atmosd;
use atmos::cli::window::code_font;

use super::Dir;
use super::common::until_it_answers;

#[test]
fn the_window_is_handed_its_font_for_code() {
    // As large as fonts with many symbols are.
    const SIZE: usize = 3 << 20;
    let dir = Dir::new("font");
    let _running = dir.made_up();
    until_it_answers(&dir.socket());
    let mut atmosd = Atmosd::at(&dir.socket(), Duration::from_secs(5)).unwrap();
    assert!(code_font(&mut atmosd).is_none(), "this machine has none yet");

    let root = dir.0.join("root");
    std::fs::write(root.join("mono.ttf"), vec![7; SIZE]).unwrap();
    std::fs::write(root.join("commands/fc-match --format=%{family[0]}|%{file} monospace"), "Some Mono|/mono.ttf")
        .unwrap();
    let begun = std::time::Instant::now();
    let font = code_font(&mut atmosd).unwrap();
    println!("handed over in {:?}", begun.elapsed());
    assert_eq!((font.family.as_str(), font.data), ("Some Mono", vec![7; SIZE]));
}
