# Changelog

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
