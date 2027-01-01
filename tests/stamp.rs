//! Historical stamp projections.

#![cfg(feature = "stamp")]

use repertoire::stamp::{Unknown, decode, newer_than};

#[test]
fn legacy_policy_preserves_duplicates_unknowns_and_malformed_numbers() {
    let values = decode(b"derive = 3\nextra = 6\nderive = 9\n[table]\nskip = 5\n");
    assert_eq!(
        values,
        [
            ("derive".into(), Some(3)),
            ("extra".into(), Some(6)),
            ("derive".into(), Some(9))
        ]
    );
    let local = |key: &str| (key == "derive").then_some(4);
    assert_eq!(
        newer_than(&values, &local, Unknown::Holds).unwrap().name,
        "extra"
    );
    assert_eq!(
        newer_than(&values, &local, Unknown::Passes).unwrap().theirs,
        "9"
    );
    for input in ["derive = -1", "derive = 4294967296", "derive = 'five'"] {
        assert_eq!(
            newer_than(&decode(input.as_bytes()), &local, Unknown::Passes)
                .unwrap()
                .theirs,
            "unreadable"
        );
    }
    assert!(newer_than(&decode(b"derive = 4"), &local, Unknown::Holds).is_none());
}
