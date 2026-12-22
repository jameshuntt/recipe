//! 0.1 reads the children of a struct from the start of the data that the whole recipe is given, wherever
//! the struct is. The documentation of `offset` says otherwise. 0.2 does what it says. Declarations written
//! for 0.1 depend on it, so it stays as it is here.
#![cfg(all(feature = "unsigned", feature = "composite"))]

use recipe::ingredient::Ingredient;
use recipe::ingredient_builder::IngredientBuilder;
use recipe::ingredient_value::IngredientValue as V;
use recipe::types::{Length, Offset};

fn leaf(name: &str, offset: usize) -> Ingredient {
    IngredientBuilder::new()
        .name(name)
        .offset_bytes(offset)
        .length_bytes(1)
        .format("u8")
        .build()
}
fn packet(pair: Ingredient) -> Ingredient {
    IngredientBuilder::new()
        .name("packet")
        .offset_bytes(0)
        .length_bytes(3)
        .format("struct")
        .children(vec![leaf("first", 0), pair])
        .build()
}
fn read(declaration: &Ingredient, data: &[u8]) -> (V, V) {
    let value = declaration.parse(data).unwrap();
    let pair = value.as_struct().unwrap()["pair"]
        .as_struct()
        .unwrap()
        .clone();
    (pair["a"].clone(), pair["b"].clone())
}

/// The offsets of the children count from the start of the packet, which is what 0.1.4 reads.
#[test]
fn offsets_from_the_start_of_the_packet() {
    let mut pair = leaf("pair", 1);
    (pair.format, pair.length) = ("struct".into(), Length(2));
    pair.children = Some(vec![leaf("a", 1), leaf("b", 2)]);
    assert_eq!(read(&packet(pair), &[9, 1, 2]), (V::U8(1), V::U8(2)));
}

/// The same with more data behind it, as in a stream.
#[test]
fn offsets_from_the_start_of_the_packet_and_more_data() {
    let mut pair = leaf("pair", 1);
    (pair.format, pair.length) = ("struct".into(), Length(2));
    pair.children = Some(vec![leaf("a", 1), leaf("b", 2)]);
    assert_eq!(read(&packet(pair), &[9, 1, 2, 77]), (V::U8(1), V::U8(2)));
}

/// A struct written with `..Default::default()`. Its offset is 1, and 0.1.4 does not look at it.
#[test]
fn a_literal_that_leaves_the_offset_out() {
    let whole = Ingredient {
        name: "whole".into(),
        length: Length(2),
        format: "struct".into(),
        children: Some(vec![leaf("a", 0), leaf("b", 1)]),
        ..Default::default()
    };
    assert_eq!(whole.offset, Offset(1));
    let value = whole.parse(&[1, 2, 77]).unwrap();
    let value = value.as_struct().unwrap();
    assert_eq!((&value["a"], &value["b"]), (&V::U8(1), &V::U8(2)));
}

/// A struct at offset 0. Nothing about it changes.
#[test]
fn a_struct_at_the_start() {
    let mut pair = leaf("pair", 0);
    (pair.format, pair.length) = ("struct".into(), Length(2));
    pair.children = Some(vec![leaf("a", 0), leaf("b", 1)]);
    assert_eq!(read(&packet(pair), &[1, 2, 3]), (V::U8(1), V::U8(2)));
}
