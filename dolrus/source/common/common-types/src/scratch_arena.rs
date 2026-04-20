#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub struct ScratchHandle {
    generation: u64,
    index: usize,
}

impl ScratchHandle {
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
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ScratchArenaSlot<T> {
    generation: u64,
    value: T,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScratchArena<T> {
    current_generation: u64,
    len: usize,
    dummy_value: T,
    slots: Vec<ScratchArenaSlot<T>>,
}

impl<T: Default> Default for ScratchArena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Default> ScratchArena<T> {
    pub fn new() -> Self {
        Self {
            current_generation: 1,
            len: 1,
            dummy_value: T::default(),
            slots: vec![ScratchArenaSlot {
                generation: 0,
                value: T::default(),
            }],
        }
    }

    pub fn reset(&mut self) {
        self.len = 1;
        self.dummy_value = T::default();
        self.slots[0].generation = 0;
        self.slots[0].value = T::default();
        self.current_generation = match self.current_generation.checked_add(1) {
            Some(next_generation) => next_generation,
            None => {
                for slot in &mut self.slots {
                    slot.generation = 0;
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
        if self.slots.capacity() < min_capacity {
            self.slots.reserve(min_capacity - self.slots.capacity());
        }
    }

    pub fn insert(
        &mut self,
        value: T,
    ) -> ScratchHandle {
        let index = self.len;
        self.len += 1;

        if index == self.slots.len() {
            self.slots.push(ScratchArenaSlot {
                generation: self.current_generation,
                value,
            });
        } else {
            self.slots[index].generation = self.current_generation;
            self.slots[index].value = value;
        }

        ScratchHandle::new(self.current_generation, index)
    }

    pub fn is_valid_handle(
        &self,
        handle: ScratchHandle,
    ) -> bool {
        if handle.is_dummy() || handle.index >= self.len {
            return false;
        }

        self.slots[handle.index].generation == handle.generation
    }

    pub fn get(
        &self,
        handle: ScratchHandle,
    ) -> &T {
        if self.is_valid_handle(handle) {
            return &self.slots[handle.index].value;
        }

        &self.dummy_value
    }

    pub fn get_mut(
        &mut self,
        handle: ScratchHandle,
    ) -> &mut T {
        if self.is_valid_handle(handle) {
            return &mut self.slots[handle.index].value;
        }

        self.slots[0].value = T::default();
        &mut self.slots[0].value
    }
}

#[cfg(test)]
mod tests {
    use super::{ScratchArena, ScratchHandle};

    #[test]
    fn reset_invalidates_old_handles() {
        let mut arena = ScratchArena::new();
        let handle = arena.insert(42_u32);

        assert_eq!(arena.get(handle), &42);

        arena.reset();

        assert_eq!(arena.get(handle), &0);
        assert!(!arena.is_valid_handle(handle));
    }

    #[test]
    fn reused_slots_return_new_values() {
        let mut arena = ScratchArena::new();
        let stale_handle = arena.insert(7_u32);

        arena.reset();
        let new_handle = arena.insert(11_u32);

        assert_eq!(arena.get(stale_handle), &0);
        assert_eq!(arena.get(new_handle), &11);
        assert!(!arena.is_valid_handle(stale_handle));
        assert!(arena.is_valid_handle(new_handle));
    }

    #[test]
    fn get_mut_updates_active_handle() {
        let mut arena = ScratchArena::new();
        let handle: ScratchHandle = arena.insert(1_u32);

        *arena.get_mut(handle) = 9;

        assert_eq!(arena.get(handle), &9);
    }

    #[test]
    fn default_handle_is_dummy_and_returns_default_value() {
        let arena = ScratchArena::<u32>::new();

        assert_eq!(arena.get(ScratchHandle::default()), &0);
        assert!(!arena.is_valid_handle(ScratchHandle::default()));
    }

    #[test]
    fn invalid_mutable_access_resets_and_returns_the_dummy_slot() {
        let mut arena = ScratchArena::<u32>::new();

        *arena.get_mut(ScratchHandle::default()) = 99;
        assert_eq!(arena.get(ScratchHandle::default()), &0);
        assert_eq!(arena.get(ScratchHandle::dummy()), &0);
    }
}
