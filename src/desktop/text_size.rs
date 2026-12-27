//! The size of the desktop's text, from the `shell.toml` of Omarchy.

use super::USUAL_TEXT;

/// The one that `base-size` under `[font]` says, or the usual one.
pub(super) fn text_size(text: &str) -> f64 {
    let font = text.lines().map(str::trim).skip_while(|line| !line.starts_with("[font]")).skip(1);
    let mut sizes = font.take_while(|line| !line.starts_with('[')).filter_map(|line| {
        let (name, value) = line.split_once('=')?;
        let value = value.split('#').next()?.trim().trim_matches('"');
        (name.trim() == "base-size").then(|| value.parse().ok()).flatten()
    });
    sizes.next().unwrap_or(USUAL_TEXT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_is_that_of_the_font() {
        assert_eq!(text_size("[bar]\nbase-size = 9\n\n[font]\nfamily = \"x\"\nbase-size = 15 # large\n"), 15.0);
        assert_eq!(text_size("[font] \nbase-size=\"13.5\""), 13.5);
        for without in ["", "base-size = 15", "[font]\nbase-size = large", "[font]\n[bar]\nbase-size = 15"] {
            assert_eq!(text_size(without), USUAL_TEXT, "{without}");
        }
    }
}
