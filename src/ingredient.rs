use serde::{Deserialize, Serialize};

use crate::{
    config::Endianness,
    error::RecipeError,
    ingredient_value::IngredientValue,
    parser_registry::ParserRegistry,
    parsers::GLOBAL_REGISTRY,
    types::{Length, Offset},
};

/// Default upper bound for nested Ingredient schemas.
///
/// This prevents malformed or accidentally self-similar schemas from recursing
/// until the process aborts with a stack overflow. The value is intentionally
/// generous for protocol schemas while still catching runaway trees.
pub const DEFAULT_MAX_INGREDIENT_DEPTH: usize = 128;

/// The fundamental Descriptor for a data segment.
///
/// An `Ingredient` acts as a set of instructions for the `ParserRegistry`.
/// It maps a raw, anonymous byte-range to a named, typed, and validated
/// logical value.
///
/// ### Situational Awareness logic:
/// This structure is highly flexible, supporting both primitive scalars (integers, strings)
/// and complex, nested recursive structures (arrays, structs) through its `children`
/// and `format` properties.
#[derive(Deserialize, Serialize, Debug, Clone, Default)]
pub struct Ingredient {
    /// The semantic identifier for this field. Used as the key in the final `PacketResult`.
    pub name: String,

    /// The physical starting point of this ingredient relative to its parent container.
    ///
    /// What is counted from where:
    ///
    /// | the ingredient | its offset counts from |
    /// | --- | --- |
    /// | is the one that is parsed | the start of the data |
    /// | is a child of a `struct` | the start of that struct, which is its own offset |
    /// | is a child of an `array` | the start of the element, which is the array's offset and `index * child_size` |
    ///
    /// So the place in the data is the sum of the offsets around it. What is in an element
    /// cannot reach out of the element. What is in a struct can reach past the struct's
    /// `length`, as far as the data goes. A place outside the data is
    /// [`OutOfBounds`](RecipeError::OutOfBounds), also where the sum is no `usize`.
    ///
    /// `Offset::default()` is 1, not 0. In a literal, write `offset: Offset(0)`.
    pub offset: Offset,

    /// The expected spatial extent of the data in bytes.
    ///
    /// A number or an address has to have the length of its type. Of a `struct` it is not
    /// checked against the children; of an `array` it gives the number of elements if
    /// `num_elements` does not.
    pub length: Length,

    /// The lookup key used to select the appropriate `IngredientParser` from the Registry.
    /// Example: "u32", "ipv4", "custom_protocol_header".
    pub format: String,

    /// A defensive boundary guard for `string` and `binary`: no more bytes than this are
    /// read, however long `length` is. It is not an error, and
    /// [`losses`](Ingredient::losses) reports the bytes that were left. The other formats
    /// do not look at it.
    pub max_length: Option<Length>,

    /// RECURSIVE LENSING:
    /// Enables the nesting of ingredients. If this is present, the parser
    /// will treat the current segment as a container (Struct or Array)
    /// and apply these child-lenses to the inner data.
    pub children: Option<Vec<Ingredient>>,

    /// The fixed footprint of a single repeating element (used for optimized Array parsing).
    pub child_size: Option<usize>,

    /// The iteration count for repeating segments.
    pub num_elements: Option<usize>,

    /// A fallback value for data that may be missing. For the code around the parser: no
    /// parser of this crate puts it in, and data that is missing is an error.
    pub default: Option<IngredientValue>,

    /// The bit-order policy applied during numeric reconstruction.
    pub endianness: Endianness,
}

impl Ingredient {
    /// Executes the lensing operation on a raw byte buffer.
    ///
    /// This is a high-level convenience method that instantiates a local
    /// `ParserRegistry` to resolve the format and extract the value.
    ///
    /// ### Technical Performance Note:
    /// For high-throughput scenarios (500k+ packets), it is recommended to
    /// pass a pre-allocated `ParserRegistry` instead of creating one per call.
    pub fn parse(&self, data: &[u8]) -> Result<IngredientValue, RecipeError> {
        self.validate_tree_depth(DEFAULT_MAX_INGREDIENT_DEPTH)?;
        GLOBAL_REGISTRY.parse_ingredient(data, self)
    }

    /// Validates that this ingredient tree is finite and shallow enough to parse safely.
    ///
    /// The check is iterative instead of recursive, so the validator itself cannot
    /// overflow the stack while inspecting a very deep schema.
    pub fn validate_tree_depth(&self, max_depth: usize) -> Result<(), RecipeError> {
        // Nothing to go through: no list for it either.
        if self.children.is_none() && self.format != "array" {
            return Ok(());
        }
        let mut stack = vec![(self, 0usize)];

        while let Some((node, depth)) = stack.pop() {
            if depth > max_depth {
                return Err(RecipeError::InvalidConfig(format!(
                    "Ingredient tree exceeds maximum depth of {} at '{}'",
                    max_depth, node.name
                )));
            }

            if node.format == "array" && node.child_size == Some(0) {
                return Err(RecipeError::InvalidConfig(format!(
                    "Array ingredient '{}' has child_size=0",
                    node.name
                )));
            }

            if let Some(children) = &node.children {
                for child in children {
                    stack.push((child, depth + 1));
                }
            }
        }

        Ok(())
    }

    /// Verifies that the requested `format` exists within the current "Registry of Knowledge."
    ///
    /// This acts as a pre-flight check during the "Blueprint Loading" phase,
    /// ensuring that the engine won't encounter an `UnsupportedFormat` error
    /// in the middle of a critical real-time parsing loop.
    pub fn validate_format(&self, registry: &ParserRegistry) -> Result<(), RecipeError> {
        if !registry.contains(&self.format) {
            return Err(RecipeError::UnsupportedFormat(self.format.clone()));
        }
        Ok(())
    }
}
