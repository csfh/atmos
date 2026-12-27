//! Searching a menu.

use super::super::options::{known_as, options};
use crate::metrics::Offered;

#[test]
fn a_menu_lists_the_likeliest_first() {
    let zones = [
        "Africa/Lusaka",
        "America/Argentina/Tucuman",
        "America/Blanc-Sablon",
        "America/Managua",
        "America/New York",
        "Europe/Copenhagen",
        "Europe/London",
        "US/Eastern",
    ]
    .map(|name| Offered::new(name, name));
    for (query, want) in [
        ("us", vec!["US/Eastern"]),
        ("usa", vec!["Africa/Lusaka"]),
        ("lon", vec!["Europe/London"]),
        ("cuma", vec!["America/Argentina/Tucuman"]),
        ("agen", vec!["Europe/Copenhagen"]),
        ("man", vec!["America/Managua"]),
        ("york ame", vec!["America/New York"]),
        ("copenhagn", vec!["Europe/Copenhagen"]),
        ("lodnno", vec![]),
        ("kopenhagen", vec!["Europe/Copenhagen"]),
        ("lnodon", vec!["Europe/London"]),
        ("londno", vec!["Europe/London"]),
        ("mars", vec![]),
    ] {
        assert_eq!(options(&zones, query).iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), want, "{query}");
    }
    assert_eq!(options(&zones, " ").len(), zones.len());

    // Accents and the long minus need not be typed.
    let odd = ["Abidjan, Côte d’Ivoire", "Español", "UTC−5", "Türkçe"].map(|name| Offered::new(name, name));
    for (query, want) in
        [("cote d'ivoire", 0), ("espanol", 1), ("Español", 1), ("utc-5", 2), ("turkce", 3), ("TÜRKÇE", 3)]
    {
        assert_eq!(options(&odd, query), [&odd[want]], "{query}");
    }

    // What is called just that is before what only begins so.
    let fixed = ["UTC−1", "UTC", "UTC+1"].map(|name| Offered::new(name, name));
    assert_eq!(options(&fixed, "utc")[0].label, "UTC");

    // Other names find it too, below what is called so.
    let zones = [("Kolkata, India", "Asia/Calcutta"), ("Calcutta, Ohio", ""), ("New York", "US/Eastern")]
        .map(|(name, also)| Offered { also: also.split(", ").map(Into::into).collect(), ..Offered::new(name, name) });
    for (query, want) in [
        ("calcutta", vec!["Calcutta, Ohio", "Kolkata, India"]),
        ("india asia", vec!["Kolkata, India"]),
        ("eastern", vec!["New York"]),
        ("easten", vec!["New York"]),
    ] {
        assert_eq!(options(&zones, query).iter().map(|o| o.label.as_str()).collect::<Vec<_>>(), want, "{query}");
    }
}

#[test]
fn a_menu_tells_which_other_name_was_found() {
    let zone = |label: &str, also: &str| Offered {
        also: also.split(", ").map(Into::into).collect(),
        ..Offered::new(label, label)
    };
    let west = zone("Los Angeles, United States", "America/Los Angeles, San Francisco, San Diego, USA, America");
    let danish = zone("Danish", "dk, Dansk, Denmark");
    for (option, query, want) in [
        (&west, "san fr", Some("San Francisco")),
        (&west, "san", Some("San Francisco")),
        (&west, "diego", Some("San Diego")),
        (&west, "san fransisco", Some("San Francisco")),
        (&west, "america", Some("America")),
        (&west, "diego united", Some("San Diego")),
        (&west, "los ang", None),
        (&west, "los angelse", None),
        (&west, "geles", None),
        (&west, "", None),
        (&danish, "dk", Some("dk")),
        (&danish, "dan", None),
        (&danish, "DANSK", Some("Dansk")),
    ] {
        assert_eq!(known_as(option, query), want, "{query}");
    }
}
