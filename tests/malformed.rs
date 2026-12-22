//! Declarations and data that do not fit each other: an error, never a panic, and never bytes
//! from somewhere else.
#![cfg(all(feature = "unsigned", feature = "composite"))]

use recipe::error::RecipeError;
use recipe::ingredient::Ingredient;
use recipe::ingredient_builder::IngredientBuilder;
use recipe::ingredient_value::IngredientValue as V;
use recipe::parsers::{calculate_bounds, parse_ipv4_basic};
use recipe::traits::{CalculateBounds, IngredientParser};
use recipe::types::{Length, Offset};

const DATA: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];

fn leaf(format: &str, offset: usize, length: usize) -> Ingredient {
    IngredientBuilder::new()
        .name(format)
        .offset_bytes(offset)
        .length_bytes(length)
        .format(format)
        .build()
}

fn out_of_bounds<T: std::fmt::Debug>(result: Result<T, RecipeError>) {
    assert!(
        matches!(result, Err(RecipeError::OutOfBounds)),
        "{result:?}"
    );
}

struct Bounds;
impl CalculateBounds for Bounds {}

/// The end of a field is past what a `usize` can say.
#[test]
fn bounds_that_overflow_are_out_of_bounds() {
    for (offset, length) in [(usize::MAX, 2), (2, usize::MAX), (usize::MAX, usize::MAX)] {
        let field = leaf("binary", offset, length);
        out_of_bounds(calculate_bounds(&DATA, &field));
        out_of_bounds(Bounds::calculate_bounds(&DATA, &field));
    }
}

#[test]
fn every_format_refuses_an_offset_that_overflows() {
    let formats = [
        ("u8", 1),
        ("u16", 2),
        ("u32", 4),
        ("u64", 8),
        ("binary", 2),
        ("string", 2),
        #[cfg(feature = "signed")]
        ("i32", 4),
        #[cfg(feature = "float")]
        ("f64", 8),
        #[cfg(feature = "network")]
        ("ipv4", 4),
        #[cfg(feature = "network")]
        ("ipv6", 16),
    ];
    for (format, length) in formats {
        for offset in [usize::MAX, usize::MAX - length + 1, usize::MAX - length] {
            out_of_bounds(leaf(format, offset, length).parse(&DATA));
        }
    }
}

/// The parsers that the exported macros make for other crates.
#[test]
fn the_exported_parser_macros_do_not_overflow() {
    recipe::impl_numeric_parser!(Wide, u16, 2, V::U16, V::U16);
    out_of_bounds(Wide.parse(&DATA, &leaf("u16", usize::MAX, 2)));
    assert_eq!(
        Wide.parse(&DATA, &leaf("u16", 0, 2)).unwrap(),
        V::U16(0x0201)
    );
}

#[test]
fn an_address_past_the_end_is_out_of_bounds() {
    assert_eq!(parse_ipv4_basic(&DATA, 4, 4).unwrap(), "5.6.7.8");
    out_of_bounds(parse_ipv4_basic(&DATA, 5, 4));
    out_of_bounds(parse_ipv4_basic(&DATA, usize::MAX, 4));
}

/// It read past the end of its field, whatever was there, and past the end of the data.
#[test]
fn a_swizzled_number_stays_inside_its_field() {
    let parser = recipe::macros::U32SwizzleParser {
        name: "middle".into(),
        pattern: vec![1, 0, 3, 2],
    };
    assert_eq!(
        parser.parse(&DATA, &leaf("u32", 0, 4)).unwrap(),
        V::U32(u32::from_ne_bytes([2, 1, 4, 3]))
    );
    for length in [0, 1, 3] {
        let read = parser.parse(&DATA[..length], &leaf("u32", 0, length));
        assert!(matches!(read, Err(RecipeError::InvalidLength)), "{read:?}");
    }
    out_of_bounds(parser.parse(&DATA, &leaf("u32", 6, 4)));
    // A pattern that needs one byte needs a field of one byte.
    let splat = recipe::macros::U32SwizzleParser {
        name: "splat".into(),
        pattern: vec![0; 4],
    };
    let read = splat.parse(&DATA, &leaf("u32", 7, 1)).unwrap();
    assert_eq!(read, V::U32(0x0808_0808));
}

/// The number of elements is a claim. Memory is taken for what the data can hold.
#[test]
fn an_array_that_claims_more_elements_than_there_are_bytes() {
    let mut array = leaf("array", 0, 8);
    array.child_size = Some(1);
    array.children = Some(vec![leaf("u8", 0, 1)]);
    for count in [9, 1 << 40, usize::MAX] {
        array.num_elements = Some(count);
        out_of_bounds(array.parse(&DATA));
    }
    (array.num_elements, array.child_size) = (Some(2), Some(usize::MAX));
    out_of_bounds(array.parse(&DATA));
}

#[test]
fn helpers_on_offsets_and_lengths_do_not_panic() {
    assert!(!Offset(3).aligned(0));
    assert_eq!(Length(3).padded(usize::MAX), Length(usize::MAX));
}
