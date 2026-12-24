//! Reading stays permissive; what it passes over can be asked for.
#![cfg(all(feature = "unsigned", feature = "composite"))]

use recipe::ingredient::Ingredient;
use recipe::ingredient_builder::IngredientBuilder;
use recipe::ingredient_value::IngredientValue as V;
use recipe::loss::{Account, Loss, LossKind};

fn part(name: &str, format: &str, offset: usize, length: usize) -> Ingredient {
    IngredientBuilder::new()
        .name(name)
        .offset_bytes(offset)
        .length_bytes(length)
        .format(format)
        .build()
}

fn group(name: &str, offset: usize, length: usize, children: Vec<Ingredient>) -> Ingredient {
    let mut group = part(name, "struct", offset, length);
    group.children = Some(children);
    group
}

fn unread(path: &str, bytes: std::ops::Range<usize>) -> Loss {
    Loss {
        kind: LossKind::Unread,
        path: path.into(),
        bytes,
    }
}

#[test]
fn a_layout_without_gaps_loses_nothing() {
    let all = group(
        "h",
        0,
        4,
        vec![part("a", "u16", 0, 2), part("b", "binary", 2, 2)],
    );
    assert_eq!(all.losses(&[1, 2, 3, 4]).unwrap(), []);
    assert_eq!(
        all.parse_lossless(&[1, 2, 3, 4]).unwrap(),
        all.parse(&[1, 2, 3, 4]).unwrap()
    );
}

#[test]
fn text_is_replaced_and_said_to_be() {
    let text = part("t", "string", 0, 2);
    assert_eq!(
        text.parse(&[b'a', 0xFF]).unwrap(),
        V::String("a\u{FFFD}".into())
    );
    let losses = text.losses(&[b'a', 0xFF]).unwrap();
    assert_eq!(
        losses,
        [Loss {
            kind: LossKind::Text,
            path: "t".into(),
            bytes: 0..2
        }]
    );
    let refused = text.parse_lossless(&[b'a', 0xFF]).unwrap_err().to_string();
    assert!(
        refused.contains("bytes 0..2 of t are not UTF-8"),
        "{refused}"
    );
}

#[test]
fn gaps_trailing_input_and_clamped_fields_are_unread() {
    let mut short = part("c", "binary", 1, 3);
    short.max_length = Some(recipe::types::Length(1));
    let inner = group("in", 4, 6, vec![part("b", "u8", 1, 1), short]);
    let all = group("h", 0, 10, vec![part("a", "u8", 0, 1), inner]);
    // a at 0, b and the one byte left of c at 5. Two fields may read one byte.
    let losses = all.losses(&[0; 12]).unwrap();
    assert_eq!(
        losses,
        [
            unread("h", 1..4),
            unread("h.in", 4..5),
            unread("h.in.c", 6..8),
            unread("h.in", 8..10),
            unread("", 10..12)
        ]
    );
    assert!(
        all.parse(&[0; 12]).is_ok(),
        "reading a prefix is not an error"
    );
    assert!(all.parse_lossless(&[0; 12]).is_err());
}

#[test]
fn arrays_are_accounted_for_by_element() {
    let mut items = part("items", "array", 0, 7);
    items.child_size = Some(3);
    items.children = Some(vec![part("x", "u16", 0, 2)]);
    let losses = items.losses(&[0; 7]).unwrap();
    assert_eq!(
        losses,
        [
            unread("items[0]", 2..3),
            unread("items[1]", 5..6),
            unread("items", 6..7)
        ]
    );
}

#[test]
fn a_replaced_field_is_a_loss() {
    let twice = group(
        "h",
        0,
        2,
        vec![part("a", "u8", 0, 1), part("a", "u8", 1, 1)],
    );
    let losses = twice.losses(&[1, 2]).unwrap();
    assert_eq!(
        losses,
        [Loss {
            kind: LossKind::Replaced,
            path: "h.a".into(),
            bytes: 0..1
        }]
    );
}

/// Independent of the code: change one byte, and either the value changes or the byte
/// was reported.
#[test]
fn a_byte_that_does_not_show_is_reported() {
    let mut items = part("items", "array", 6, 8);
    (items.child_size, items.num_elements) = (Some(4), Some(2));
    items.children = Some(vec![
        part("x", "u16", 1, 2),
        group("in", 3, 1, vec![part("y", "u8", 0, 1)]),
    ]);
    let all = group(
        "h",
        0,
        16,
        vec![part("a", "u32", 1, 4), items, part("t", "string", 14, 1)],
    );
    let data: Vec<u8> = (0..18).collect();
    let (value, losses) = (all.parse(&data).unwrap(), all.losses(&data).unwrap());
    for i in 0..data.len() {
        let mut other = data.clone();
        other[i] ^= 1;
        let shows = all.parse(&other).unwrap() != value;
        assert_eq!(
            !shows,
            losses.iter().any(|l| l.bytes.contains(&i)),
            "byte {i}"
        );
    }
}

#[test]
fn an_account_of_nothing_is_all_unread() {
    assert_eq!(Account::new().finish(3), [unread("", 0..3)]);
    assert_eq!(Account::new().finish(0), []);
    let (mut part, mut all) = (Account::new(), Account::new());
    part.region(0..2, "p");
    part.read(1..2);
    all.append(part, 3);
    assert_eq!(
        all.finish(6),
        [unread("", 0..3), unread("p", 3..4), unread("", 5..6)]
    );
}
