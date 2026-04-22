use std::fmt;
use std::mem::MaybeUninit;
use std::ops::{Deref, DerefMut, Index, IndexMut};
use std::slice;

pub struct FixedCapacityVec<T, const CAPACITY: usize> {
    items: [MaybeUninit<T>; CAPACITY],
    len: usize,
}

impl<T, const CAPACITY: usize> FixedCapacityVec<T, CAPACITY> {
    pub fn new() -> Self {
        Self {
            items: std::array::from_fn(|_| MaybeUninit::uninit()),
            len: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn clear(&mut self) {
        self.truncate(0);
    }

    pub fn truncate(
        &mut self,
        new_len: usize,
    ) {
        if new_len >= self.len {
            return;
        }

        for item_index in new_len..self.len {
            unsafe {
                self.items[item_index].assume_init_drop();
            }
        }
        self.len = new_len;
    }

    pub fn push(
        &mut self,
        value: T,
    ) {
        assert!(
            self.len < CAPACITY,
            "fixed-capacity vec overflowed: len {} exceeded capacity {}",
            self.len + 1,
            CAPACITY
        );
        self.items[self.len].write(value);
        self.len += 1;
    }

    pub fn extend<I>(
        &mut self,
        iter: I,
    ) where
        I: IntoIterator<Item = T>,
    {
        for item in iter {
            self.push(item);
        }
    }

    pub fn get(
        &self,
        index: usize,
    ) -> Option<&T> {
        self.as_slice().get(index)
    }

    pub fn get_mut(
        &mut self,
        index: usize,
    ) -> Option<&mut T> {
        self.as_mut_slice().get_mut(index)
    }

    pub fn iter(&self) -> slice::Iter<'_, T> {
        self.as_slice().iter()
    }

    pub fn iter_mut(&mut self) -> slice::IterMut<'_, T> {
        self.as_mut_slice().iter_mut()
    }

    pub fn as_slice(&self) -> &[T] {
        unsafe { slice::from_raw_parts(self.items.as_ptr().cast::<T>(), self.len) }
    }

    pub fn as_mut_slice(&mut self) -> &mut [T] {
        unsafe { slice::from_raw_parts_mut(self.items.as_mut_ptr().cast::<T>(), self.len) }
    }
}

impl<T, const CAPACITY: usize> Default for FixedCapacityVec<T, CAPACITY> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Clone, const CAPACITY: usize> Clone for FixedCapacityVec<T, CAPACITY> {
    fn clone(&self) -> Self {
        let mut cloned = Self::new();
        cloned.extend(self.iter().cloned());
        cloned
    }
}

impl<T: fmt::Debug, const CAPACITY: usize> fmt::Debug for FixedCapacityVec<T, CAPACITY> {
    fn fmt(
        &self,
        formatter: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        self.as_slice().fmt(formatter)
    }
}

impl<T: PartialEq, const CAPACITY: usize> PartialEq for FixedCapacityVec<T, CAPACITY> {
    fn eq(
        &self,
        other: &Self,
    ) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Eq, const CAPACITY: usize> Eq for FixedCapacityVec<T, CAPACITY> {}

impl<T, const CAPACITY: usize> AsRef<[T]> for FixedCapacityVec<T, CAPACITY> {
    fn as_ref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T, const CAPACITY: usize> AsMut<[T]> for FixedCapacityVec<T, CAPACITY> {
    fn as_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<T, const CAPACITY: usize> Deref for FixedCapacityVec<T, CAPACITY> {
    type Target = [T];

    fn deref(&self) -> &Self::Target {
        self.as_slice()
    }
}

impl<T, const CAPACITY: usize> DerefMut for FixedCapacityVec<T, CAPACITY> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.as_mut_slice()
    }
}

impl<T, I, const CAPACITY: usize> Index<I> for FixedCapacityVec<T, CAPACITY>
where
    [T]: Index<I>,
{
    type Output = <[T] as Index<I>>::Output;

    fn index(
        &self,
        index: I,
    ) -> &Self::Output {
        &self.as_slice()[index]
    }
}

impl<T, I, const CAPACITY: usize> IndexMut<I> for FixedCapacityVec<T, CAPACITY>
where
    [T]: IndexMut<I>,
{
    fn index_mut(
        &mut self,
        index: I,
    ) -> &mut Self::Output {
        &mut self.as_mut_slice()[index]
    }
}

impl<T, const CAPACITY: usize> Drop for FixedCapacityVec<T, CAPACITY> {
    fn drop(&mut self) {
        self.clear();
    }
}

impl<'a, T, const CAPACITY: usize> IntoIterator for &'a FixedCapacityVec<T, CAPACITY> {
    type Item = &'a T;
    type IntoIter = slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, T, const CAPACITY: usize> IntoIterator for &'a mut FixedCapacityVec<T, CAPACITY> {
    type Item = &'a mut T;
    type IntoIter = slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<T, const CAPACITY: usize> std::iter::FromIterator<T> for FixedCapacityVec<T, CAPACITY> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut values = Self::new();
        values.extend(iter);
        values
    }
}
