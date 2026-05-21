#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct ArenaHandle {
    generation: u64,
    index: usize,
}

impl ArenaHandle {
    pub const fn dummy() -> Self {
        Self { generation: 0, index: 0 }
    }

    pub const fn new(
        generation: u64,
        index: usize,
    ) -> Self {
        Self { generation, index }
    }

    pub const fn is_dummy(self) -> bool {
        self.index == 0
    }

    pub const fn generation(self) -> u64 {
        self.generation
    }

    pub const fn index(self) -> usize {
        self.index
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Arena<T> {
    current_generation: u64,
    len: usize,
    dummy_value: T,
    generations: Vec<u64>,
    values: Vec<T>,
}

impl<T: Default> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Default> Arena<T> {
    pub fn new() -> Self {
        Self {
            current_generation: 1,
            len: 1,
            dummy_value: T::default(),
            generations: vec![0],
            values: vec![T::default()],
        }
    }

    pub fn reset(&mut self) {
        self.len = 1;
        self.dummy_value = T::default();
        self.generations[0] = 0;
        self.values[0] = T::default();
        self.current_generation = match self.current_generation.checked_add(1) {
            Some(next_generation) => next_generation,
            None => {
                for generation in &mut self.generations {
                    *generation = 0;
                }
                1
            }
        };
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
        if self.generations.capacity() < min_capacity {
            self.generations
                .reserve(min_capacity.saturating_sub(self.generations.len()));
        }
        if self.values.capacity() < min_capacity {
            self.values
                .reserve(min_capacity.saturating_sub(self.values.len()));
        }
    }

    pub fn ensure_min_capacity_exact(
        &mut self,
        min_capacity: usize,
    ) {
        if self.generations.capacity() < min_capacity {
            self.generations
                .reserve_exact(min_capacity.saturating_sub(self.generations.len()));
        }
        if self.values.capacity() < min_capacity {
            self.values
                .reserve_exact(min_capacity.saturating_sub(self.values.len()));
        }
    }

    pub fn shrink_to_fit(&mut self) {
        self.generations.truncate(self.len);
        self.values.truncate(self.len);
        self.generations.shrink_to_fit();
        self.values.shrink_to_fit();
    }

    pub fn insert(
        &mut self,
        value: T,
    ) -> ArenaHandle {
        let index = self.len;
        self.len += 1;

        if index == self.values.len() {
            self.generations.push(self.current_generation);
            self.values.push(value);
        } else {
            self.generations[index] = self.current_generation;
            self.values[index] = value;
        }

        ArenaHandle::new(self.current_generation, index)
    }

    pub fn is_valid_handle(
        &self,
        handle: ArenaHandle,
    ) -> bool {
        if handle.is_dummy() || handle.index >= self.len {
            return false;
        }

        self.generations[handle.index] == handle.generation
    }

    pub fn get(
        &self,
        handle: ArenaHandle,
    ) -> &T {
        if self.is_valid_handle(handle) {
            return &self.values[handle.index];
        }

        &self.dummy_value
    }

    pub fn get_mut(
        &mut self,
        handle: ArenaHandle,
    ) -> &mut T {
        if self.is_valid_handle(handle) {
            return &mut self.values[handle.index];
        }

        self.values[0] = T::default();
        &mut self.values[0]
    }

    pub fn capacity(&self) -> usize {
        self.generations.capacity().min(self.values.capacity())
    }

    pub fn len(&self) -> usize {
        self.len
    }
}

#[cfg(test)]
mod tests {
    use super::{Arena, ArenaHandle};

    #[test]
    fn reset_invalidates_old_handles() {
        let mut arena = Arena::new();
        let handle = arena.insert(42_u32);

        assert_eq!(arena.get(handle), &42);

        arena.reset();

        assert_eq!(arena.get(handle), &0);
        assert!(!arena.is_valid_handle(handle));
    }

    #[test]
    fn reused_slots_return_new_values() {
        let mut arena = Arena::new();
        let stale_handle = arena.insert(7_u32);

        arena.reset();
        let new_handle = arena.insert(11_u32);

        assert_eq!(arena.get(stale_handle), &0);
        assert_eq!(arena.get(new_handle), &11);
        assert!(!arena.is_valid_handle(stale_handle));
        assert!(arena.is_valid_handle(new_handle));
    }

    #[test]
    fn len_counts_dummy_and_live_slots() {
        let mut arena = Arena::new();

        assert_eq!(arena.len(), 1);

        arena.insert(7_u32);
        arena.insert(11_u32);

        assert_eq!(arena.len(), 3);
    }

    #[test]
    fn shrink_to_fit_preserves_live_handles_and_discards_reset_slots() {
        let mut arena = Arena::new();
        let first_handle = arena.insert(7_u32);
        let stale_handle = arena.insert(9_u32);
        arena.reset_with_min_capacity(16);
        let second_handle = arena.insert(11_u32);

        assert!(arena.capacity() >= 16);

        arena.shrink_to_fit();

        assert_eq!(arena.len(), 2);
        assert_eq!(arena.capacity(), 2);
        assert_eq!(arena.get(first_handle), &0);
        assert_eq!(arena.get(stale_handle), &0);
        assert_eq!(arena.get(second_handle), &11);
        assert!(arena.is_valid_handle(second_handle));
    }

    #[test]
    fn get_mut_updates_active_handle() {
        let mut arena = Arena::new();
        let handle: ArenaHandle = arena.insert(1_u32);

        *arena.get_mut(handle) = 9;

        assert_eq!(arena.get(handle), &9);
    }

    #[test]
    fn default_handle_is_dummy_and_returns_default_value() {
        let arena = Arena::<u32>::new();

        assert_eq!(arena.get(ArenaHandle::default()), &0);
        assert!(!arena.is_valid_handle(ArenaHandle::default()));
    }

    #[test]
    fn invalid_mutable_access_resets_and_returns_the_dummy_slot() {
        let mut arena = Arena::<u32>::new();

        *arena.get_mut(ArenaHandle::default()) = 99;
        assert_eq!(arena.get(ArenaHandle::default()), &0);
        assert_eq!(arena.get(ArenaHandle::dummy()), &0);
    }
}
