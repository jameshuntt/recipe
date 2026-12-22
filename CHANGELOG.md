# Changelog

## 0.1.5 (unreleased)

### a struct reads its own bytes

- `Ingredient::offset` is documented as relative to the parent container, and every format but `struct` did that. `StructParser` never looked at its own offset, so a struct after another field read its children from the start of the data: `{ first: u8 at 0, pair at 1 { a at 0, b at 1 } }` on `09 01 02` gave `a = 9, b = 1`. it gives `a = 1, b = 2` now.
- the change is in `ParserRegistry::parse_ingredient`, which `Ingredient::parse`, `parse_table` and both container parsers go through, so structs in structs and in array elements are right as well. `parse_packet` had the same mistake for its entries.
- `ParserRegistry::parse("struct", data, ..)` and `StructParser::parse` are as they were: they are handed the struct's own bytes.

**who notices.** nothing changes for a struct at offset 0. a struct at another offset gives other values than in 0.1.4. two kinds of declaration may have got the right values from the old behaviour and have to be changed:

- children whose offsets were counted from the start of the data to make up for it. count them from the struct.
- a struct written as a literal with `..Default::default()` and no `offset`. `Offset::default()` is 1, which did not matter for a struct before. write `offset: Offset(0)`, or use `IngredientBuilder`, where it is 0.

no published crate that depends on this one has either.

### what a parse does not keep

- new: `Ingredient::losses(data)` lists what the parsed value does not show (bytes that no field reads, text that is not UTF-8, a field that another of the same name replaces), and `Ingredient::parse_lossless(data)` refuses input that has any. `parse` is as permissive as before.
- new: `recipe::loss::Account`, for parsers above this crate.

### proof

- `cargo test`: the 25 tests of 0.1.4, unchanged, 5 in tests/nested_struct_offsets.rs, 7 in tests/losses.rs and one in the documentation. four of the five offset tests fail on 0.1.4.
