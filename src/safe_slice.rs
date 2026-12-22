use crate::error::RecipeError;

/// `length` bytes from `offset` on, or `OutOfBounds`.
pub(crate) fn safe_slice(data: &[u8], offset: usize, length: usize) -> Result<&[u8], RecipeError> {
    let end = offset.checked_add(length).ok_or(RecipeError::OutOfBounds)?;
    data.get(offset..end).ok_or(RecipeError::OutOfBounds)
}
