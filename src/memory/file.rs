//! The file that the memory of the window is in.

use std::fs;
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use super::Memory;

impl Memory {
    /// What the last window left in this file. With nothing, or something that makes no sense, nothing is known.
    pub fn read(file: Option<PathBuf>) -> Memory {
        let text = file.as_ref().and_then(|file| fs::read_to_string(file).ok());
        let had: Memory = text.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        Memory { file, ..had }
    }

    /// Leaves it for the next window, if there is something new in it. Without it that one only opens less smoothly.
    pub fn keep(&mut self) {
        if std::mem::take(&mut self.changed)
            && let Some(file) = &self.file
            && let Ok(text) = serde_json::to_vec(self)
        {
            let _ = replace(file, &text);
        }
    }
}

/// Writes the file beside and swaps it in, so that nobody ever reads half of it.
fn replace(file: &Path, text: &[u8]) -> std::io::Result<()> {
    fs::create_dir_all(file.parent().unwrap_or(file))?;
    let new = file.with_extension(format!("{}.new", std::process::id()));
    let mut own = fs::OpenOptions::new();
    let written =
        own.write(true).create(true).truncate(true).mode(0o600).open(&new).and_then(|mut f| f.write_all(text));
    written.and_then(|()| fs::rename(&new, file)).inspect_err(|_| _ = fs::remove_file(&new))
}

#[cfg(test)]
mod tests {
    use super::super::Room;
    use super::*;

    #[test]
    fn a_window_remembers_what_the_last_one_knew() {
        let folder = std::env::temp_dir().join(format!("atmos-memory-{}", std::process::id()));
        let file = folder.join("atmos/window.json");
        let open = || Memory::read(Some(file.clone()));
        let room = |rows| Room { rows, height: 40.5, low: u32::MAX, icons: true };

        let mut last = open();
        assert!(last.lists.is_empty());
        last.keep();
        assert!(!file.exists(), "there is nothing to keep");
        last.remember_lists([("a".into(), room(2)), ("b".into(), room(3))]);
        last.keep();
        assert_eq!(open(), last);
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1, "nothing is left beside it");

        fs::write(&file, r#"{"text_size": 14, "lists": {"c": {"rows": 1, "height": 20.0}}}"#).unwrap();
        last.remember_lists([("a".into(), room(2))]);
        last.keep();
        assert_eq!(
            open().lists.keys().collect::<Vec<_>>(),
            ["c"],
            "what isn't new isn't written, and an older file read"
        );
        fs::write(&file, "of a later Atmos").unwrap();
        assert!(open().lists.is_empty());
        fs::remove_dir_all(&folder).unwrap();
    }
}
