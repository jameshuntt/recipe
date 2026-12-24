# Moving from recipe 0.1.5 to 0.2.0

Everything that compiles with 0.1.5 compiles with 0.2.0. No item is removed and no signature changes.
What changes is where the children of a struct are read, so look at your declarations and not at the
compiler.

## What changes

In 0.1 the offset of a struct was not looked at. Its children were read from the start of the data,
wherever the struct was. In 0.2 they are read from the start of the struct, as the documentation of
`offset` always said and as every other format did.

```rust
use recipe::ingredient_builder::IngredientBuilder;
use recipe::ingredient_value::IngredientValue as V;

let byte = |name: &str, at| {
    IngredientBuilder::new().name(name).offset_bytes(at).length_bytes(1).format("u8").build()
};
let pair = IngredientBuilder::new()
    .name("pair")
    .offset_bytes(1)
    .length_bytes(2)
    .format("struct")
    .children(vec![byte("a", 0), byte("b", 1)])
    .build();
let packet = IngredientBuilder::new()
    .name("packet")
    .offset_bytes(0)
    .length_bytes(3)
    .format("struct")
    .children(vec![byte("first", 0), pair])
    .build();

let value = packet.parse(&[9, 1, 2]).unwrap();
let pair = value.as_struct().unwrap()["pair"].as_struct().unwrap();
// 0.1 read a = 9 and b = 1 here.
assert_eq!((&pair["a"], &pair["b"]), (&V::U8(1), &V::U8(2)));
```

## Which declarations to change

A struct at offset 0 reads what it read before. So does everything that has no struct in it. Two kinds of
declaration have to change:

1. **Children counted from the start of the data**, to make up for the old behaviour. In the example above
   that would have been `byte("a", 1), byte("b", 2)`. Count them from the struct: subtract the struct's
   own offset. In an array, the struct's offset within the element.
2. **A struct written as a literal that leaves `offset` to `..Default::default()`.** `Offset::default()` is
   1, which made no difference for a struct in 0.1. Write `offset: Offset(0)`, or use `IngredientBuilder`,
   where it is 0.

A declaration of the first kind that is not changed reads other bytes, or is `OutOfBounds`. It is not
always an error, so test each declaration that has a struct at another offset than 0, with bytes whose
values you know. To find them, look for `format("struct")` and `"struct"`.

## What is new

`Ingredient::losses` lists what a parsed value does not show of its input, and `Ingredient::parse_lossless`
refuses input that has any. `parse` accepts what it accepted before.

## Other crates of the family

`recipe_writer` 0.3, `recipe_registry` 0.2 and `recipes` 0.3 are for `recipe` 0.2. The lines before them are
for 0.1. The types of `recipe` are in the interface of all three, so move to all that you use together.
`cargo tree -d` shows whether two versions of `recipe` are in a build.
