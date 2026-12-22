//! `Ingredient::offset` is relative to the parent container, for a struct as for
//! every other format.
#![cfg(all(feature = "unsigned", feature = "composite"))]

use recipe::config::Endianness;
use recipe::error::RecipeError;
use recipe::ingredient::Ingredient;
use recipe::ingredient_builder::IngredientBuilder;
use recipe::ingredient_value::IngredientValue as V;
use recipe::parser_registry::ParserRegistry;
use recipe::parsers::{parse_packet, parse_packet_numbered};
use recipe::recipe_builder::RecipeBuilder;

fn leaf(name: &str, format: &str, offset: usize, length: usize) -> Ingredient {
    let mut leaf = IngredientBuilder::new()
        .name(name)
        .offset_bytes(offset)
        .length_bytes(length)
        .format(format)
        .build();
    leaf.endianness = Endianness::Big;
    leaf
}

fn group(name: &str, offset: usize, length: usize, children: Vec<Ingredient>) -> Ingredient {
    let mut group = leaf(name, "struct", offset, length);
    group.children = Some(children);
    group
}

fn at<'v>(value: &'v V, path: &[&str]) -> &'v V {
    path.iter()
        .fold(value, |v, name| match name.parse::<usize>() {
            Ok(i) => &v.as_array().unwrap()[i],
            Err(_) => &v.as_struct().unwrap()[*name],
        })
}

#[test]
fn a_struct_after_another_field_reads_its_own_bytes() {
    let pair = vec![leaf("a", "u8", 0, 1), leaf("b", "u8", 1, 1)];
    let all = group(
        "all",
        0,
        3,
        vec![leaf("first", "u8", 0, 1), group("pair", 1, 2, pair)],
    );
    let value = all.parse(&[9, 1, 2]).unwrap();
    assert_eq!(at(&value, &["first"]), &V::U8(9));
    assert_eq!(at(&value, &["pair", "a"]), &V::U8(1));
    assert_eq!(at(&value, &["pair", "b"]), &V::U8(2));
}

/// The bytes are their own positions, so every value says where it was read.
#[test]
fn offsets_add_up_through_structs_and_arrays() {
    let element = vec![
        leaf("x", "u8", 0, 1),
        group("in", 1, 2, vec![leaf("y", "u16", 0, 2)]),
    ];
    let mut items = leaf("items", "array", 2, 6);
    (items.child_size, items.num_elements) = (Some(3), Some(2));
    items.children = Some(element);
    // An array of one field per element goes another way through the parser.
    let mut single = leaf("single", "array", 8, 4);
    (single.child_size, single.num_elements) = (Some(2), Some(2));
    single.children = Some(vec![group("in", 1, 1, vec![leaf("z", "u8", 0, 1)])]);

    let deep = group("deep", 4, 14, vec![leaf("p", "u8", 0, 1), items, single]);
    let root = group("root", 3, 18, vec![deep]);
    let value = root.parse(&(0..21).collect::<Vec<u8>>()).unwrap();
    let read = |path: &[&str]| at(&value, path).clone();
    assert_eq!(read(&["deep", "p"]), V::U8(7));
    assert_eq!(read(&["deep", "items", "0", "x"]), V::U8(9));
    assert_eq!(read(&["deep", "items", "0", "in", "y"]), V::U16(0x0A0B));
    assert_eq!(read(&["deep", "items", "1", "in", "y"]), V::U16(0x0D0E));
    assert_eq!(read(&["deep", "single", "0", "in", "z"]), V::U8(16));
    assert_eq!(read(&["deep", "single", "1", "in", "z"]), V::U8(18));
}

#[test]
fn a_struct_past_the_end_is_refused() {
    let past = group("s", 4, 1, vec![leaf("a", "u8", 0, 1)]);
    for data in [&[1, 2, 3][..], &[1, 2, 3, 4]] {
        assert!(matches!(past.parse(data), Err(RecipeError::OutOfBounds)));
    }
    assert!(past.parse(&[1, 2, 3, 4, 5]).is_ok());
}

/// Handing a struct its own bytes is what `ParserRegistry::parse` is for. It does
/// not look at the offset, before and after 0.1.5.
#[test]
fn the_parser_itself_is_given_the_bytes_of_the_struct() {
    let pair = group("pair", 7, 1, vec![leaf("a", "u8", 0, 1)]);
    let value = ParserRegistry::new().parse("struct", &[5], &pair).unwrap();
    assert_eq!(at(&value, &["a"]), &V::U8(5));
}

#[test]
fn packets_place_their_entries_the_same_way() {
    let entry = group("entry", 2, 1, vec![leaf("a", "u8", 0, 1)]);
    let config = RecipeBuilder::new()
        .header("M", 0, 1)
        .add_ingredient_to_body(leaf("t", "u8", 0, 1))
        .new_entry(0)
        .unwrap()
        .ingredient_to_entry(entry)
        .unwrap()
        .timestamp_to_entry(leaf("t", "u8", 0, 1))
        .unwrap()
        .add_entry()
        .unwrap()
        .build()
        .unwrap();
    let data = [1, 2, 3];
    assert_eq!(parse_packet(&data, &config).unwrap()["a.a"], V::U8(3));
    let numbered = parse_packet_numbered(&data, &config).unwrap();
    assert_eq!(at(&numbered["entry_0.entry"], &["a"]), &V::U8(3));
}
