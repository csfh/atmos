//! The colors of the theme, from its `colors.toml`.

use crate::theme::Palette;

/// None for a file that says nothing of them, as one that is only being written.
pub(super) fn palette(text: &str) -> Option<Palette> {
    let colors = || text.lines().filter_map(color);
    colors().any(|(name, _)| name == "background").then(|| Palette::from(colors()))
}

/// The name and the value of `name = "value"`.
fn color(line: &str) -> Option<(&str, &str)> {
    let (name, value) = line.split_once('=')?;
    Some((name.trim(), value.trim().strip_prefix('"')?.split_once('"')?.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colors_are_those_of_the_file() {
        let of = |all: [(&'static str, &'static str); 3]| Some(Palette::from(all.into_iter()));
        let text =
            "# Latte\nbackground = \"#eff1f5\" # paper\n foreground=\"#4c4f69\"\naccent = \"#1e66f5\"\ncolor0 = 1\n";
        assert_eq!(palette(text), of([("background", "#eff1f5"), ("foreground", "#4c4f69"), ("accent", "#1e66f5")]));
        for unfinished in ["", "accent = \"#1e66f5\"\nback"] {
            assert_eq!(palette(unfinished), None);
        }
    }
}
