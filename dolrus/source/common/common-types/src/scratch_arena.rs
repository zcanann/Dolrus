#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ScratchHandle {
    generation: u64,
    index: usize,
}

impl ScratchHandle {
    pub const fn new(
        generation: u64,
        index: usize,
    ) -> Self {
        Self { generation, index }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ScratchArenaSlot<T> {
    generation: u64,
    value: Option<T>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ScratchArena<T> {
    current_generation: u64,
    len: usize,
    slots: Vec<ScratchArenaSlot<T>>,
}

impl<T> Default for ScratchArena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> ScratchArena<T> {
    pub const fn new() -> Self {
        Self {
            current_generation: 1,
            len: 0,
            slots: Vec::new(),
        }
    }

    pub fn reset(&mut self) {
        self.len = 0;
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
                value: Some(value),
            });
        } else {
            self.slots[index].generation = self.current_generation;
            self.slots[index].value = Some(value);
        }

        ScratchHandle::new(self.current_generation, index)
    }

    pub fn get(
        &self,
        handle: ScratchHandle,
    ) -> Option<&T> {
        if handle.index >= self.len {
            return None;
        }

        let slot = self.slots.get(handle.index)?;
        if slot.generation != handle.generation {
            return None;
        }

        slot.value.as_ref()
    }

    pub fn get_mut(
        &mut self,
        handle: ScratchHandle,
    ) -> Option<&mut T> {
        if handle.index >= self.len {
            return None;
        }

        let slot = self.slots.get_mut(handle.index)?;
        if slot.generation != handle.generation {
            return None;
        }

        slot.value.as_mut()
    }
}

#[cfg(test)]
mod tests {
    use super::{ScratchArena, ScratchHandle};

    #[test]
    fn reset_invalidates_old_handles() {
        let mut arena = ScratchArena::new();
        let handle = arena.insert(42_u32);

        assert_eq!(arena.get(handle), Some(&42));

        arena.reset();

        assert_eq!(arena.get(handle), None);
    }

    #[test]
    fn reused_slots_return_new_values() {
        let mut arena = ScratchArena::new();
        let stale_handle = arena.insert(7_u32);

        arena.reset();
        let new_handle = arena.insert(11_u32);

        assert_eq!(arena.get(stale_handle), None);
        assert_eq!(arena.get(new_handle), Some(&11));
    }

    #[test]
    fn get_mut_updates_active_handle() {
        let mut arena = ScratchArena::new();
        let handle: ScratchHandle = arena.insert(1_u32);

        *arena
            .get_mut(handle)
            .expect("active handle should remain valid") = 9;

        assert_eq!(arena.get(handle), Some(&9));
    }
}
