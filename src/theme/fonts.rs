//! The fonts that the window writes in.

/// The fonts for words and for code, most wanted first. A symbol in any text, such as ☕, has Rune
/// load a font for formulas, and ask it before the ones for Arabic. It has some Arabic letters, but
/// not joined up, so the ones for Arabic are named here, which puts them first.
///
/// Code is in the font that is set for terminals, see [`Fonts::with`], and in these without it.
pub const FAMILIES: (&str, &str) =
    ("Inter, Noto Sans Arabic, Noto Naskh Arabic", "DejaVu Sans Mono, Inter, Noto Sans Arabic, Noto Naskh Arabic");

/// Rune has the same, but leaves them out once it is given any other.
const INTER: [&[u8]; 3] = [
    include_bytes!("fonts/Inter-Regular.ttf"),
    include_bytes!("fonts/Inter-Medium.ttf"),
    include_bytes!("fonts/Inter-SemiBold.ttf"),
];

/// A font, with its file.
pub struct Font {
    pub family: String,
    pub data: Vec<u8>,
}

/// What Rune is given to write with: the files, and the families for words and for code.
pub struct Fonts {
    pub files: &'static [&'static [u8]],
    pub families: (&'static str, &'static str),
}

impl Fonts {
    /// With this one for code, if there is one. Rune keeps its fonts for as long as the program runs.
    pub fn with(code: Option<Font>) -> Fonts {
        let (words, others) = FAMILIES;
        let Some(code) = code.filter(|font| !font.family.contains(['"', '\\'])) else {
            return Fonts { files: &[], families: FAMILIES };
        };
        let files = INTER.into_iter().chain([&*code.data.leak()]).collect::<Vec<_>>();
        Fonts { files: files.leak(), families: (words, format!("\"{}\", {others}", code.family).leak()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_in_the_font_that_atmosd_hands_over() {
        let with = |family: &str| Fonts::with(Some(Font { family: family.into(), data: vec![1, 2] }));
        let fonts = with("Some Mono, Bold");
        assert_eq!(fonts.families, (FAMILIES.0, &*format!("\"Some Mono, Bold\", {}", FAMILIES.1)));
        // Rune leaves out its own for words as soon as it is given any.
        assert_eq!((fonts.files.len(), fonts.files[3]), (4, &[1, 2][..]));
        for without in [Fonts::with(None), with("no \" name")] {
            assert!(without.families == FAMILIES && without.files.is_empty());
        }
    }
}
