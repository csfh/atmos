//! The window reads no files. Pictures come from atmosd, too, also those of a page with many.

use atmos::Hub;
use atmos::feed::{Feed, Picture};

use super::{Dir, atmosd, found};

/// A picture of one pixel.
const RED: &[u8] = b"\x89PNG\x0d\x0a\x1a\x0a\x00\x00\x00\x0dIHDR\x00\x00\x00\x01\x00\x00\x00\x01\x08\x02\x00\x00\x00\x90wS\xde\x00\x00\x00\x0cIDATx\x9cc8\xa0\xa0\x00\x00\x02\xa4\x01\x01\xe3L\xa7-\x00\x00\x00\x00IEND\xaeB`\x82";

/// The size of a picture, or None when it is known that there is none.
fn picture(feed: &mut Feed, file: &str) -> Option<[u32; 2]> {
    found(&format!("answer about {file}"), || {
        feed.receive();
        feed.follow_pictures();
        match feed.picture(file) {
            Picture::There(image) => Some(image.size()),
            Picture::Missing => Some(None),
            Picture::Coming => None,
        }
    })
}

#[test]
fn atmosd_sends_the_pictures() {
    let dir = Dir::new("pictures");
    dir.start(&atmosd());
    let (mut feed, _) = dir.feed(Hub::Appearance);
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
