// SPDX-FileCopyrightText: 2027 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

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

#[test]
fn an_existing_stamp_requires_a_complete_flat_document() {
    use repertoire::stamp::checked;
    for text in [
        "",
        "# empty",
        "badly broken",
        "[stamp]\nderive = 517",
        "derive = 515\n[table]\nfuture = 1",
        "derive = 3\nderive = 8",
        "derive = 0x20",
        "derive = 1_000",
        "derive = 'new'",
        "derive = -1",
        "derive = 4294967296",
    ] {
        assert!(checked(text).is_err(), "{text}");
    }
    let text = "# library\nderive = 517\nfuture = 5";
    assert_eq!(checked(text).unwrap(), decode(text.as_bytes()));
}
