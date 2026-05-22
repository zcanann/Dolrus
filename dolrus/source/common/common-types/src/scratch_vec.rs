use crate::ScratchSpan;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScratchVec<T> {
    dummy_value: T,
    mutable_dummy_value: T,
    values: Vec<T>,
}

impl<T: Default> Default for ScratchVec<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Default> ScratchVec<T> {
    pub fn new() -> Self {
        Self {
            dummy_value: T::default(),
            mutable_dummy_value: T::default(),
            values: Vec::new(),
        }
    }

    pub fn reset(&mut self) {
        self.values.clear();
        self.dummy_value = T::default();
        self.mutable_dummy_value = T::default();
    }

    pub fn reset_with_min_capacity(
        &mut self,
        min_capacity: usize,
    ) {
        self.reset();
        self.ensure_min_capacity(min_capacity);
    }

    pub fn ensure_min_capacity(
        &mut self,
        min_capacity: usize,
    ) {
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

    pub fn extend_from_boxed_slice(
        &mut self,
        values: Box<[T]>,
    ) -> ScratchSpan {
        if values.is_empty() {
            return ScratchSpan::empty();
        }

        let start = self.values.len();
        let len = values.len();
        self.values.extend(Vec::from(values));

        ScratchSpan { start, len }
    }

    pub fn as_slice(&self) -> &[T] {
        &self.values
    }

    pub fn take_boxed_slice(&mut self) -> Box<[T]> {
        self.dummy_value = T::default();
        self.mutable_dummy_value = T::default();
        std::mem::take(&mut self.values).into_boxed_slice()
    }

    pub fn as_mut_slice(&mut self) -> &mut [T] {
        &mut self.values
    }

    pub fn truncate(
        &mut self,
        len: usize,
    ) {
        self.values.truncate(len);
    }

    pub fn dedup_by(
        &mut self,
        same_bucket: impl FnMut(&mut T, &mut T) -> bool,
    ) {
        self.values.dedup_by(same_bucket);
    }

    pub fn len(&self) -> usize {
        self.values.len()
    }

    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.values.capacity()
    }

    pub fn last(&self) -> &T {
        self.values.last().unwrap_or(&self.dummy_value)
    }

    pub fn last_mut(&mut self) -> &mut T {
        if let Some(last_value) = self.values.last_mut() {
            return last_value;
        }

        self.mutable_dummy_value = T::default();
        &mut self.mutable_dummy_value
    }
}

impl<T: Clone + Default> ScratchVec<T> {
    pub fn reset_with_default_len(
        &mut self,
        len: usize,
    ) {
        self.reset();
        self.values.resize(len, T::default());
    }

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

#[cfg(test)]
mod tests {
    use super::ScratchVec;

    #[test]
    fn empty_last_returns_default_value() {
        let values = ScratchVec::<u32>::new();

        assert_eq!(values.last(), &0);
    }

    #[test]
    fn empty_last_mut_returns_reset_dummy_value() {
        let mut values = ScratchVec::<u32>::new();

        *values.last_mut() = 7;
        assert_eq!(values.last(), &0);

        *values.last_mut() = 11;
        assert_eq!(values.last(), &0);
    }

    #[test]
    fn last_mut_updates_live_tail_value() {
        let mut values = ScratchVec::<u32>::new();
        values.push(3);

        *values.last_mut() = 9;

        assert_eq!(values.as_slice(), &[9]);
    }

    #[test]
    fn truncate_preserves_short_prefix() {
        let mut values = ScratchVec::<u32>::new();
        values.push(3);
        values.push(5);
        values.push(7);

        values.truncate(2);

        assert_eq!(values.as_slice(), &[3, 5]);
    }

    #[test]
    fn dedup_by_collapses_adjacent_matches() {
        let mut values = ScratchVec::<u32>::new();
        values.push(3);
        values.push(3);
        values.push(5);

        values.dedup_by(|left, right| left == right);

        assert_eq!(values.as_slice(), &[3, 5]);
    }

    #[test]
    fn take_boxed_slice_moves_values_and_resets_scratch() {
        let mut values = ScratchVec::<u32>::new();
        values.push(3);
        values.push(5);

        let boxed_values = values.take_boxed_slice();

        assert_eq!(&*boxed_values, &[3, 5]);
        assert!(values.is_empty());
        assert_eq!(values.last(), &0);
    }

    #[test]
    fn extend_from_boxed_slice_moves_values() {
        let mut values = ScratchVec::<u32>::new();
        values.push(3);

        let span = values.extend_from_boxed_slice(Box::new([5, 7]));

        assert_eq!(values.as_slice(), &[3, 5, 7]);
        assert_eq!(span.start, 1);
        assert_eq!(span.len, 2);
    }

    #[test]
    fn reset_with_default_len_fills_requested_length() {
        let mut values = ScratchVec::<u32>::new();
        values.push(7);

        values.reset_with_default_len(3);

        assert_eq!(values.as_slice(), &[0, 0, 0]);
        assert_eq!(values.last(), &0);
    }
}
