//! What a parse does not keep.
//!
//! Parsers are permissive on purpose: text is decoded lossily, bytes that no
//! ingredient describes are passed over, a field may be shorter than its room.
//! That is right for reading. Whoever writes the bytes again, compares them or
//! signs them has to know. [`Ingredient::losses`] lists what the parsed value does
//! not show, and [`Ingredient::parse_lossless`] refuses input that has any.
//!
//! ```
//! use recipe::ingredient_builder::IngredientBuilder;
//! use recipe::loss::LossKind;
//!
//! let name = IngredientBuilder::new().name("name").length_bytes(2).format("string").build();
//! assert!(name.parse(&[b'a', 0xFF]).is_ok()); // "a\u{FFFD}"
//! assert_eq!(name.losses(&[b'a', 0xFF]).unwrap()[0].kind, LossKind::Text);
//! assert!(name.parse_lossless(&[b'a', 0xFF]).is_err());
//! assert!(name.parse_lossless(b"ab").is_ok());
//! ```

use std::collections::HashSet;
use std::fmt;
use std::ops::Range;

use crate::error::RecipeError;
use crate::ingredient::Ingredient;
use crate::ingredient_value::IngredientValue;
use crate::parsers::struct_bytes;

/// Bytes, or something about them, that the parsed value does not show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loss {
    /// What is lost.
    pub kind: LossKind,
    /// The innermost field it belongs to, as `a.b[2]` with the names as declared;
    /// empty for the whole input.
    pub path: String,
    /// The bytes concerned.
    pub bytes: Range<usize>,
}

/// The ways information is lost.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum LossKind {
    /// No field reads these bytes: a gap, the unread end of a scope, trailing input.
    Unread,
    /// Text that is not UTF-8. The value has U+FFFD instead.
    Text,
    /// A number in more bytes than it needs. The value does not say so.
    WideNumber,
    /// Another field of the same name replaces this one in the value.
    Replaced,
}

impl fmt::Display for Loss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match self.kind {
            LossKind::Unread => "are read by no field",
            LossKind::Text => "are not UTF-8",
            LossKind::WideNumber => "hold a number that needs fewer",
            LossKind::Replaced => "belong to a field that another of the same name replaces",
        };
        let place = if self.path.is_empty() {
            "the input"
        } else {
            &self.path
        };
        write!(
            f,
            "bytes {}..{} of {place} {what}",
            self.bytes.start, self.bytes.end
        )
    }
}

/// Keeps account of what was read while a parser goes over some input.
///
/// For parsers above this crate, which read more than ingredients. Everything is
/// in positions of the whole input.
#[derive(Debug, Clone, Default)]
pub struct Account {
    read: Vec<Range<usize>>,
    regions: Vec<(Range<usize>, String)>,
    losses: Vec<Loss>,
}

impl Account {
    /// Nothing read yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The value shows these bytes.
    pub fn read(&mut self, bytes: Range<usize>) {
        self.read.push(bytes);
    }

    /// These bytes belong to `path`. Unread bytes are reported under the innermost region.
    pub fn region(&mut self, bytes: Range<usize>, path: &str) {
        self.regions.push((bytes, path.to_string()));
    }

    /// Something is lost here, though the bytes were read.
    pub fn loss(&mut self, kind: LossKind, bytes: Range<usize>, path: &str) {
        self.losses.push(Loss {
            kind,
            path: path.to_string(),
            bytes,
        });
    }

    /// Take over the account of a part of the input that starts at `offset`.
    pub fn append(&mut self, part: Account, offset: usize) {
        let moved = |r: Range<usize>| r.start.saturating_add(offset)..r.end.saturating_add(offset);
        self.read.extend(part.read.into_iter().map(moved));
        self.regions
            .extend(part.regions.into_iter().map(|(r, path)| (moved(r), path)));
        self.losses.extend(part.losses.into_iter().map(|l| Loss {
            bytes: moved(l.bytes),
            ..l
        }));
    }

    /// Account for an ingredient that parses, whose container starts at `base`.
    pub fn ingredient(
        &mut self,
        data: &[u8],
        base: usize,
        ingredient: &Ingredient,
        path: &str,
    ) -> Result<(), RecipeError> {
        let local = data.get(base..).ok_or(RecipeError::OutOfBounds)?;
        let children = ingredient.children.as_deref().unwrap_or_default();
        let start = base.saturating_add(ingredient.offset.0);
        match ingredient.format.as_str() {
            "struct" => {
                struct_bytes(local, ingredient)?;
                self.region(start..start.saturating_add(ingredient.length.0), path);
                self.parts(data, start, children, path)
            }
            "array" => {
                let stride = ingredient.child_size.unwrap_or(0).max(1);
                let count = ingredient
                    .num_elements
                    .unwrap_or(ingredient.length.0 / stride);
                self.region(start..start.saturating_add(ingredient.length.0), path);
                for i in 0..count {
                    let (at, path) = (
                        start.saturating_add(i.saturating_mul(stride)),
                        format!("{path}[{i}]"),
                    );
                    let end = at.saturating_add(stride);
                    if end > data.len() {
                        return Err(RecipeError::OutOfBounds);
                    }
                    self.region(at..end, &path);
                    self.parts(data, at, children, &path)?;
                }
                Ok(())
            }
            format => {
                let mut length = ingredient.length.0;
                self.region(start..start.saturating_add(length), path);
                if let (true, Some(max)) =
                    (matches!(format, "string" | "binary"), ingredient.max_length)
                {
                    length = length.min(max.0);
                }
                let bytes = start..start.saturating_add(length);
                let text = data.get(bytes.clone()).ok_or(RecipeError::OutOfBounds)?;
                if format == "string" && std::str::from_utf8(text).is_err() {
                    self.loss(LossKind::Text, bytes.clone(), path);
                }
                self.read(bytes);
                Ok(())
            }
        }
    }

    fn parts(
        &mut self,
        data: &[u8],
        base: usize,
        children: &[Ingredient],
        path: &str,
    ) -> Result<(), RecipeError> {
        let mut later = HashSet::new();
        for child in children.iter().rev() {
            let path = join(path, &child.name);
            if !later.insert(child.name.as_str()) {
                let start = base.saturating_add(child.offset.0);
                self.loss(
                    LossKind::Replaced,
                    start..start.saturating_add(child.length.0),
                    &path,
                );
            }
            self.ingredient(data, base, child, &path)?;
        }
        Ok(())
    }

    /// Everything lost of an input of `len` bytes, in the order of the bytes.
    pub fn finish(mut self, len: usize) -> Vec<Loss> {
        self.read.sort_by_key(|r| r.start);
        self.read.push(len..len);
        self.regions
            .sort_by_key(|(r, _)| (r.start, usize::MAX - r.end));
        let mut regions = self.regions.iter().peekable();
        // The regions around the current position, the innermost last.
        let mut around: Vec<&(Range<usize>, String)> = Vec::new();
        let mut at = 0;
        for read in &self.read {
            while at < read.start.min(len) {
                while let Some(region) = regions.next_if(|(r, _)| r.start <= at) {
                    around.push(region);
                }
                while around.last().is_some_and(|(r, _)| r.end <= at) {
                    around.pop();
                }
                let mut end = read.start.min(len);
                if let Some((next, _)) = regions.peek() {
                    end = end.min(next.start);
                }
                let mut path = String::new();
                if let Some((region, name)) = around.last() {
                    end = end.min(region.end);
                    path.clone_from(name);
                }
                self.losses.push(Loss {
                    kind: LossKind::Unread,
                    path,
                    bytes: at..end,
                });
                at = end;
            }
            at = at.max(read.end);
        }
        self.losses.sort_by_key(|l| (l.bytes.start, l.bytes.end));
        self.losses
    }
}

/// `path.name`, or just the name at the top.
pub fn join(path: &str, name: &str) -> String {
    if path.is_empty() {
        name.to_string()
    } else {
        format!("{path}.{name}")
    }
}

impl Ingredient {
    /// Everything about `data` that the parsed value does not show, in the order of
    /// the bytes. Empty means that the value and this ingredient determine `data`.
    ///
    /// # Errors
    ///
    /// Those of [`parse`](Ingredient::parse).
    pub fn losses(&self, data: &[u8]) -> Result<Vec<Loss>, RecipeError> {
        self.parse(data)?;
        self.account(data)
    }

    fn account(&self, data: &[u8]) -> Result<Vec<Loss>, RecipeError> {
        let mut account = Account::new();
        account.ingredient(data, 0, self, &self.name)?;
        Ok(account.finish(data.len()))
    }

    /// Parse input of which nothing is lost, and refuse any other.
    ///
    /// # Errors
    ///
    /// Those of [`parse`](Ingredient::parse), and `InvalidData` naming the first loss.
    pub fn parse_lossless(&self, data: &[u8]) -> Result<IngredientValue, RecipeError> {
        let value = self.parse(data)?;
        match self.account(data)?.first() {
            None => Ok(value),
            Some(loss) => Err(RecipeError::InvalidData(loss.to_string())),
        }
    }
}
