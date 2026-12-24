//! What the parser reads, against a second reading of the rules that shares no code with it.
//!
//! The rules, as `Ingredient::offset` has them: everything is at the sum of the offsets around
//! it, an element of an array at `i * child_size` more; what is in an element ends with the
//! element, everything else with the data.
#![cfg(all(feature = "unsigned", feature = "composite"))]

use recipe::ingredient::Ingredient;
use recipe::ingredient_builder::IngredientBuilder;
use recipe::ingredient_value::IngredientValue as V;
use std::collections::HashMap;

fn part(name: &str, format: &str, offset: usize, length: usize) -> Ingredient {
    IngredientBuilder::new()
        .name(name)
        .offset_bytes(offset)
        .length_bytes(length)
        .format(format)
        .build()
}

fn with(mut container: Ingredient, children: Vec<Ingredient>) -> Ingredient {
    container.children = Some(children);
    container
}

/// `base` and `limit` are positions in all of `data`. Sums are in `u128`, which none of them reach.
fn read(data: &[u8], base: u128, limit: u128, part: &Ingredient) -> Option<V> {
    let (start, length) = (base + part.offset.0 as u128, part.length.0 as u128);
    let children = |base, limit| -> Option<V> {
        let children = part.children.as_ref()?.iter();
        let read = children.map(|c| Some((c.name.clone(), read(data, base, limit, c)?)));
        read.collect::<Option<HashMap<_, _>>>().map(V::Struct)
    };
    match part.format.as_str() {
        "struct" => (start <= limit).then(|| children(start, limit))?,
        "array" => {
            let stride = part.child_size? as u128;
            let count = part
                .num_elements
                .map_or(length / stride.max(1), |n| n as u128);
            if stride == 0 || count > 0 && start + count * stride > limit {
                return None;
            }
            let element = |i| children(start + i * stride, start + (i + 1) * stride);
            (0..count)
                .map(element)
                .collect::<Option<Vec<_>>>()
                .map(V::Array)
        }
        format => {
            if start + length > limit {
                return None;
            }
            let bytes = &data[start as usize..(start + length) as usize];
            match (format, bytes) {
                ("u8", [byte]) => Some(V::U8(*byte)),
                ("u8", _) => None,
                _ => Some(V::Binary(bytes.to_vec())),
            }
        }
    }
}

const DATA: [u8; 9] = [10, 11, 12, 13, 14, 15, 16, 17, 18];

/// Parse every prefix of the data; how many of them could be read.
fn agree(part: &Ingredient) -> usize {
    let read_all = (0..=DATA.len()).filter(|&len| {
        let data = &DATA[..len];
        let expected = read(data, 0, len as u128, part);
        let parsed = part.parse(data);
        assert_eq!(parsed.as_ref().ok(), expected.as_ref(), "{part:?} {data:?}");
        // What was read is accounted for without an error, and only then.
        assert_eq!(part.losses(data).is_ok(), expected.is_some(), "{part:?}");
        expected.is_some()
    });
    read_all.count()
}

const OFFSETS: [usize; 6] = [0, 1, 2, 5, usize::MAX - 1, usize::MAX];

/// A struct after a field, in it a struct, in it two leaves.
#[test]
fn structs_in_structs() {
    let mut read = 0;
    for outer in OFFSETS {
        for inner in OFFSETS {
            for leaf in OFFSETS {
                for length in [0, 1, 3, usize::MAX] {
                    let leaves = vec![part("a", "u8", 0, 1), part("b", "binary", leaf, length)];
                    let inside = with(part("in", "struct", inner, 4), leaves);
                    let whole = vec![
                        part("first", "u8", 0, 1),
                        with(part("out", "struct", outer, 8), vec![inside]),
                    ];
                    read += agree(&with(part("all", "struct", 0, 9), whole));
                }
            }
        }
    }
    assert!(read > 500, "{read}");
}

/// Arrays as the whole recipe and inside a struct, with the elements counted or not.
#[test]
fn arrays_anywhere() {
    let mut read = 0;
    for around in [None, Some(0), Some(2), Some(usize::MAX)] {
        for at in OFFSETS {
            for stride in [1, 2, 3, usize::MAX] {
                for count in [None, Some(0), Some(1), Some(3), Some(usize::MAX)] {
                    for leaf in [0, 1, usize::MAX] {
                        for fields in 1..=2 {
                            let fields = ["x", "y"][..fields].iter();
                            let fields = fields.map(|name| part(name, "u8", leaf, 1)).collect();
                            let mut array = with(part("items", "array", at, 6), fields);
                            (array.child_size, array.num_elements) = (Some(stride), count);
                            let whole = match around {
                                None => array,
                                Some(at) => with(part("s", "struct", at, 7), vec![array]),
                            };
                            read += agree(&whole);
                        }
                    }
                }
            }
        }
    }
    assert!(read > 500, "{read}");
}

/// Structs with arrays of structs in every element: the offsets of four containers add up.
#[test]
fn arrays_of_structs_of_arrays() {
    let mut read = 0;
    for at in 0..3 {
        for inside in 0..3 {
            for deep in 0..3 {
                let mut bytes = with(part("bytes", "array", deep, 2), vec![part("b", "u8", 0, 1)]);
                bytes.child_size = Some(1);
                let pair = with(part("pair", "struct", inside, 2), vec![bytes]);
                let mut items = with(part("items", "array", at, 8), vec![pair]);
                items.child_size = Some(4);
                read += agree(&with(part("all", "struct", 0, 9), vec![items]));
            }
        }
    }
    assert!(read > 10, "{read}");
}
