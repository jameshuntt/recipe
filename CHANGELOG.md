# Changelog

## 0.2.0 (2026-12-23)

0.1.5, and a correction that changes values: where the children of a struct are read. no item is removed and no signature changes, so a crate that has to change something still compiles. read "who notices" before moving to it.

### a struct reads its own bytes

- `Ingredient::offset` is documented as relative to the parent container, and every format but `struct` did that. `StructParser` never looked at its own offset, so a struct after another field read its children from the start of the data: `{ first: u8 at 0, pair at 1 { a at 0, b at 1 } }` on `09 01 02` gave `a = 9, b = 1`. it gives `a = 1, b = 2` now.
- the change is in `ParserRegistry::parse_ingredient`, which `Ingredient::parse`, `parse_table` and both container parsers go through, so structs in structs and in array elements are right as well. `parse_packet` had the same mistake for its entries.
- `ParserRegistry::parse("struct", data, ..)` and `StructParser::parse` are as they were: they are handed the struct's own bytes.

**who notices.** nothing changes for a struct at offset 0. a struct at another offset gives other values than in 0.1. two kinds of declaration may have got the right values from the old behaviour and have to be changed:

- children whose offsets were counted from the start of the data to make up for it. count them from the struct.
- a struct written as a literal with `..Default::default()` and no `offset`. `Offset::default()` is 1, which did not matter for a struct before. write `offset: Offset(0)`, or use `IngredientBuilder`, where it is 0.

no published crate that depends on this one has either.

### what a parse does not keep

- new: `Ingredient::losses(data)` lists what the parsed value does not show (bytes that no field reads, text that is not UTF-8, a field that another of the same name replaces), and `Ingredient::parse_lossless(data)` refuses input that has any. `parse` is as permissive as before.
- new: `recipe::loss::Account`, for parsers above this crate.

### the rest

- the documentation says what an offset counts from.
- new: MIGRATION.md, for whoever comes from 0.1.5. its example and the one in the readme are tests. the one in the readme did not compile.

### proof

- `cargo test`: the tests of 0.1.5 without the 4 that hold on to the old offsets, and 5 in tests/nested_struct_offsets.rs, 7 in losses.rs, 3 in offsets_reference.rs and three in the documentation. four of the five offset tests fail on 0.1.
- offsets_reference.rs reads 3,771 nested declarations, each on every length of input from 0 to 9, a second time with code of its own, and compares.
- a crate with declarations written for 0.1.4 passes its 4 tests with 0.1.4 and 0.1.5. with 0.2.0 it compiles, and 3 of the 4 fail: two read other values without an error, one is `OutOfBounds`. that is why this is not 0.1.6.

## 0.1.5 (2026-12-23)

every declaration that 0.1.4 reads gives the same value. what changes are panics, a read outside a field, and builds that failed. the correction of where a struct's children are read is in 0.2.0, because it changes values.

### offsets and lengths that do not fit

- `calculate_bounds`, the function and the trait's, added offset and length unchecked. an offset near `usize::MAX` was a panic, in a release build as well. it is `OutOfBounds`. so are `start_end_from_ingredient!` and `impl_numeric_parser!`, which other crates can use.
- **`macros::U32SwizzleParser` read past the end of a field shorter than four bytes**, through `get_unchecked`, without `unsafe` at the caller. a pattern that needs a byte the field does not have is `InvalidLength` now. there is no `unsafe` in it any more.
- `parse_ipv4_basic` panicked for an address past the end. it is `OutOfBounds`.
- an `array` reserved memory for the number of elements it claims, which could abort the process. it reserves for what the data can hold.
- `Length::padded` saturates, and nothing is `aligned` to 0. both could panic.

### features

- 28 of the 32 sets of features did not compile, `--no-default-features` among them. all do. `payload` needs `unsigned`, `float` and `composite`, and is there with these three; `U32SwizzleParser` needs `unsigned`. nothing changes with the default features.
- CI builds every set.
- `readme` is set in Cargo.toml: cargo looks for `README.md`, and the file is `readme.md`.

### the rest

- new: `Default` for `ParserRegistry` and `RecipeBuilder`, the same as `new()`.
- the documentation of `max_length`, `default` and `Entry::offset` described things that no parser does. that of `offset` says what 0.1 does with a struct.
- the source is formatted with rustfmt and clippy has nothing to say with warnings denied. CI asks for both.

### proof

- `cargo test`: the 25 tests of 0.1.4, 7 in tests/malformed.rs, 2 in features.rs and 4 in struct_offsets.rs. the seven in malformed.rs fail in a debug build without the change, one by aborting. the four in struct_offsets.rs pass on 0.1.4 as well: they say that declarations written for it are read as they were. two of the 25 computed whether an error was the right one and did not assert it; they do.
- `cargo semver-checks` against 0.1.4 finds no change that needs more than a patch.
