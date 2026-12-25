use super::field::may_be_secret;

/// atmosd is tested with the same names.
#[test]
fn what_may_be_secret_is_known_by_its_name() {
    let all = include_str!("../../../backend/internal/metrics/testdata/secrets.json");
    let all: serde_json::Value = serde_json::from_str(all).unwrap();
    let names = all["names"].as_array().unwrap();
    assert!(!names.is_empty() && names.iter().all(|name| may_be_secret(name.as_str().unwrap())), "{names:?}");
    for other in all["others"].as_array().unwrap() {
        assert!(!may_be_secret(other[0].as_str().unwrap()), "{other}");
    }
}
