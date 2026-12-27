//! Reads how the desktop looks, and again only what may have changed.

use std::path::{Path, PathBuf};

use super::Desktop;
use super::colors::palette;
use super::corners::{hyprland, rounding};
use super::preferences::preferences;
use super::text_size::text_size;
use super::watched::Watched;
use crate::paths::var;

/// Hyprland doesn't say when its corners change, so it is asked every so many times.
const CORNERS: u32 = 4;

pub(super) struct Looking {
    theme: Watched,
    style: Watched,
    /// Where dconf keeps what gsettings says.
    settings: Watched,
    preferences: fn() -> [Option<bool>; 2],
    hyprland: Option<PathBuf>,
    times: u32,
    seen: Desktop,
}

impl Looking {
    /// At the desktop of whoever runs this.
    pub(super) fn begin() -> Option<Looking> {
        Some(Looking::at(&var("HOME")?, preferences, hyprland()))
    }

    fn at(home: &Path, preferences: fn() -> [Option<bool>; 2], hyprland: Option<PathBuf>) -> Looking {
        let file = |name: &str| Watched::new(home.join(name));
        Looking {
            theme: file(".local/state/omarchy/current/theme/colors.toml"),
            style: file(".config/omarchy/shell.toml"),
            settings: file(".config/dconf/user"),
            preferences,
            hyprland,
            times: 0,
            seen: Desktop::default(),
        }
    }

    /// How it looks now. What can't be read stays as it was.
    pub(super) fn again(&mut self) -> Desktop {
        let themed = self.theme.changed();
        if themed {
            self.seen.palette = palette(&self.theme.text()).unwrap_or(self.seen.palette);
        }
        if self.style.changed() {
            self.seen.text_size = text_size(&self.style.text());
        }
        if self.settings.changed() {
            let [still, contrast] = (self.preferences)();
            self.seen.still = still.unwrap_or(self.seen.still);
            self.seen.contrast = contrast.unwrap_or(self.seen.contrast);
        }
        // A theme can have others.
        if themed || self.times.is_multiple_of(CORNERS) {
            self.seen.rounding = self.hyprland.as_deref().and_then(rounding).unwrap_or(self.seen.rounding);
        }
        self.times = self.times.wrapping_add(1);
        self.seen
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;

    use super::*;

    #[test]
    fn it_follows_the_files_and_hyprland() {
        let home = std::env::temp_dir().join(format!("atmos-desktop-{}", std::process::id()));
        let (theme, style) = (home.join(".local/state/omarchy/current/theme"), home.join(".config/omarchy"));
        std::fs::create_dir_all(&theme).and_then(|()| std::fs::create_dir_all(&style)).unwrap();
        let socket = home.join("hyprland");
        let hyprland = UnixListener::bind(&socket).unwrap();
        std::thread::spawn(move || {
            for (stream, round) in hyprland.incoming().zip([9, 4]) {
                let (mut stream, mut asked) = (stream.unwrap(), [0; 64]);
                let long = stream.read(&mut asked).unwrap();
                assert_eq!(&asked[..long], b"j/getoption decoration:rounding");
                write!(stream, r#"{{"option": "decoration:rounding", "int": {round}, "set": true}}"#).unwrap();
            }
        });

        let mut looking = Looking::at(&home, || [Some(true), None], Some(socket));
        let first = looking.again();
        assert_eq!((first.palette, first.text_size, first.rounding), (Desktop::default().palette, 12.0, 9.0));
        assert!(first.still && !first.contrast);

        let light = "background = \"#eff1f5\"\nforeground = \"#4c4f69\"\n";
        std::fs::write(theme.join("colors.toml"), light).unwrap();
        std::fs::write(style.join("shell.toml"), "[font]\nbase-size = 15\n").unwrap();
        let then = looking.again();
        assert!(!then.palette.dark());
        assert_eq!((then.text_size, then.rounding), (15.0, 4.0), "Hyprland is asked again for another theme");

        // While a theme is exchanged it isn't there, and Hyprland can be gone.
        std::fs::remove_dir_all(&theme).unwrap();
        assert_eq!(looking.again(), then);
        std::fs::remove_file(style.join("shell.toml")).unwrap();
        assert_eq!(looking.again(), Desktop { text_size: 12.0, ..then });
        std::fs::remove_dir_all(&home).unwrap();
    }
}
