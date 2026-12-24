//! What each feature brings, and that nothing needs a feature it does not name.

use recipe::error::RecipeError;
use recipe::ingredient_builder::IngredientBuilder;
use recipe::ingredient_value::IngredientValue as V;
use recipe::parser_registry::ParserRegistry;

/// A format is known if and only if its feature is on. An unknown one is an error, not a panic.
#[test]
fn a_feature_brings_its_formats() {
    let formats: [(&str, bool); 16] = [
        ("binary", true),
        ("string", true),
        ("array", cfg!(feature = "composite")),
        ("struct", cfg!(feature = "composite")),
        ("i8", cfg!(feature = "signed")),
        ("i16", cfg!(feature = "signed")),
        ("i32", cfg!(feature = "signed")),
        ("i64", cfg!(feature = "signed")),
        ("u8", cfg!(feature = "unsigned")),
        ("u16", cfg!(feature = "unsigned")),
        ("u32", cfg!(feature = "unsigned")),
        ("u64", cfg!(feature = "unsigned")),
        ("f32", cfg!(feature = "float")),
        ("f64", cfg!(feature = "float")),
        ("ipv4", cfg!(feature = "network")),
        ("ipv6", cfg!(feature = "network")),
    ];
    let registry = ParserRegistry::default();
    for (format, on) in formats {
        assert_eq!(registry.contains(format), on, "{format}");
        let part = IngredientBuilder::new().name("x").format(format).build();
        let unknown =
            matches!(part.parse(&[]), Err(RecipeError::UnsupportedFormat(f)) if f == format);
        assert_eq!(unknown, !on, "{format}");
    }
}

/// Text and bytes, strict and permissive, need no feature.
#[test]
fn without_any_feature() {
    let part = |format| {
        IngredientBuilder::new()
            .name("x")
            .offset_bytes(1)
            .length_bytes(2)
            .format(format)
            .build()
    };
    let data = *b"abc";
    assert_eq!(
        part("binary").parse(&data).unwrap(),
        V::Binary(vec![b'b', b'c'])
    );
    assert_eq!(part("string").parse(&data).unwrap(), V::String("bc".into()));
    assert_eq!(part("string").losses(&data).unwrap()[0].bytes, 0..1);
    assert!(part("string").parse_lossless(&data).is_err());
}
