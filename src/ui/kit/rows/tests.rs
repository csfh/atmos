use super::values::value_font;
use crate::theme::type_;

/// Or a value would jump about as it changes.
#[test]
fn all_digits_of_an_amount_are_as_wide() {
    for font in [type_::VALUE, type_::METRIC] {
        let width = |digit: u32| rune::text::advance(&digit.to_string().repeat(8), font);
        assert!((1..10).all(|digit| (width(digit) - width(0)).abs() < 0.01), "{font:?}");
    }
}

#[test]
fn only_addresses_and_paths_are_monospaced() {
    for value in [
        "ssh -p 2222 user@192.0.2.7",
        "192.0.2.7/24",
        "~/Shots",
        "/home/user/My shots",
        "fe80::1",
        "a4:5e:60",
        "1.1.1.1, fe80::1",
    ] {
        assert_eq!(value_font(value), type_::CODE, "{value}");
    }
    for value in ["81%", "-0.25", "1 h", "12/s", "1.25×", "524,288", "8.7 GB of 780 GB free", "2 cores, 4 threads"] {
        assert_eq!(value_font(value), type_::VALUE, "{value}");
    }
    // Versions, whatever they are made of.
    for value in ["7.3.10-1-omarchy", "4.6.1-1", "1.3-1 · 2.6 GB", "7.3.10-1 → 7.3.11-1", "03.06 (2026-07-13)"] {
        assert_eq!(value_font(value), type_::HINT, "{value}");
    }
    for value in ["2.0 · 97 MB", "3.5 → 3.7", "7.3.10", "5.1", "1.0rc2", "20260101"] {
        assert_eq!(value_font(value), type_::VALUE, "{value}");
    }
    for value in ["Not running", "Home", "Home5", "Home: attic", "AMD Ryzen 7 7840U", "Can't be connected", ""] {
        assert_eq!(value_font(value), type_::VALUE, "{value}");
    }
}
