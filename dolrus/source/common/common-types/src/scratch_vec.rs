use crate::ScratchSpan;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScratchVec<T> {
    values: Vec<T>,
}

impl<T> Default for ScratchVec<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> ScratchVec<T> {
    pub const fn new() -> Self {
        Self { values: Vec::new() }
    }

    pub fn reset(&mut self) {
        self.values.clear();
    }

    pub fn reset_with_min_capacity(
        &mut self,
        min_capacity: usize,
    ) {
        self.reset();
        if self.values.capacity() < min_capacity {
            self.values.reserve(min_capacity - self.values.capacity());
        }
    }

    pub fn push(
        &mut self,
        value: T,
    ) {
        self.values.push(value);
    }

    pub fn as_slice(&self) -> &[T] {
        &self.values
    }

    pub fn last_mut(&mut self) -> Option<&mut T> {
        self.values.last_mut()
    }
}

impl<T: Clone> ScratchVec<T> {
    pub fn extend_from_slice(
        &mut self,
        values: &[T],
    ) -> ScratchSpan {
        if values.is_empty() {
            return ScratchSpan::empty();
        }

        let start = self.values.len();
        self.values.extend_from_slice(values);

        ScratchSpan { start, len: values.len() }
    }
}
