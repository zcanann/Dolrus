use crate::ArenaHandle;

const PAGED_ARENA_PAGE_SLOT_COUNT: usize = 256;

#[derive(Clone, Debug, Eq, PartialEq)]
struct PagedArenaSlot<T> {
    generation: u64,
    value: T,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PagedArena<T> {
    current_generation: u64,
    len: usize,
    dummy_value: T,
    pages: Vec<Vec<PagedArenaSlot<T>>>,
}

impl<T: Default> Default for PagedArena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Default> PagedArena<T> {
    pub fn new() -> Self {
        let mut first_page = Vec::with_capacity(PAGED_ARENA_PAGE_SLOT_COUNT);
        first_page.push(PagedArenaSlot {
            generation: 0,
            value: T::default(),
        });

        Self {
            current_generation: 1,
            len: 1,
            dummy_value: T::default(),
            pages: vec![first_page],
        }
    }

    pub fn reset(&mut self) {
        self.len = 1;
        self.dummy_value = T::default();
        self.ensure_first_page();
        self.pages[0].truncate(1);
        self.pages[0][0].generation = 0;
        self.pages[0][0].value = T::default();
        for page in self.pages.iter_mut().skip(1) {
            page.clear();
        }
        self.current_generation = match self.current_generation.checked_add(1) {
            Some(next_generation) => next_generation,
            None => {
                for page in &mut self.pages {
                    for slot in page {
                        slot.generation = 0;
                    }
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
        while self.capacity() < min_capacity {
            self.pages.push(Vec::with_capacity(PAGED_ARENA_PAGE_SLOT_COUNT));
        }
    }

    pub fn insert(
        &mut self,
        value: T,
    ) -> ArenaHandle {
        let index = self.len;
        self.len = self.len.saturating_add(1);
        let (page_index, slot_index) = page_position(index);
        self.ensure_page(page_index);

        if slot_index == self.pages[page_index].len() {
            self.pages[page_index].push(PagedArenaSlot {
                generation: self.current_generation,
                value,
            });
        } else {
            self.pages[page_index][slot_index].generation = self.current_generation;
            self.pages[page_index][slot_index].value = value;
        }

        ArenaHandle::new(self.current_generation, index)
    }

    pub fn is_valid_handle(
        &self,
        handle: ArenaHandle,
    ) -> bool {
        if handle.is_dummy() || handle.index() >= self.len {
            return false;
        }

        let (page_index, slot_index) = page_position(handle.index());
        self.pages
            .get(page_index)
            .and_then(|page| page.get(slot_index))
            .is_some_and(|slot| slot.generation == handle.generation())
    }

    pub fn get(
        &self,
        handle: ArenaHandle,
    ) -> &T {
        if self.is_valid_handle(handle) {
            let (page_index, slot_index) = page_position(handle.index());
            return &self.pages[page_index][slot_index].value;
        }

        &self.dummy_value
    }

    pub fn get_mut(
        &mut self,
        handle: ArenaHandle,
    ) -> &mut T {
        if self.is_valid_handle(handle) {
            let (page_index, slot_index) = page_position(handle.index());
            return &mut self.pages[page_index][slot_index].value;
        }

        self.ensure_first_page();
        self.pages[0][0].value = T::default();
        &mut self.pages[0][0].value
    }

    pub fn capacity(&self) -> usize {
        self.pages.len().saturating_mul(PAGED_ARENA_PAGE_SLOT_COUNT)
    }

    fn ensure_first_page(&mut self) {
        if self.pages.is_empty() {
            self.pages.push(Vec::with_capacity(PAGED_ARENA_PAGE_SLOT_COUNT));
        }
        if self.pages[0].is_empty() {
            self.pages[0].push(PagedArenaSlot {
                generation: 0,
                value: T::default(),
            });
        }
    }

    fn ensure_page(
        &mut self,
        page_index: usize,
    ) {
        while self.pages.len() <= page_index {
            self.pages.push(Vec::with_capacity(PAGED_ARENA_PAGE_SLOT_COUNT));
        }
    }
}

const fn page_position(index: usize) -> (usize, usize) {
    (index / PAGED_ARENA_PAGE_SLOT_COUNT, index % PAGED_ARENA_PAGE_SLOT_COUNT)
}

#[cfg(test)]
mod tests {
    use super::{PAGED_ARENA_PAGE_SLOT_COUNT, PagedArena};
    use crate::ArenaHandle;

    #[test]
    fn inserted_values_cross_page_boundaries() {
        let mut arena = PagedArena::<u32>::new();
        let mut last_handle = ArenaHandle::default();
        for value in 0..=PAGED_ARENA_PAGE_SLOT_COUNT {
            last_handle = arena.insert(value as u32);
        }

        assert_eq!(arena.get(last_handle), &(PAGED_ARENA_PAGE_SLOT_COUNT as u32));
        assert!(arena.capacity() >= PAGED_ARENA_PAGE_SLOT_COUNT * 2);
    }

    #[test]
    fn reset_invalidates_old_handles_without_losing_page_capacity() {
        let mut arena = PagedArena::<u32>::new();
        arena.ensure_min_capacity(PAGED_ARENA_PAGE_SLOT_COUNT * 3);
        let old_capacity = arena.capacity();
        let old_handle = arena.insert(42);

        arena.reset();
        let new_handle = arena.insert(7);

        assert_eq!(arena.capacity(), old_capacity);
        assert_eq!(arena.get(old_handle), &0);
        assert_eq!(arena.get(new_handle), &7);
        assert!(!arena.is_valid_handle(old_handle));
        assert!(arena.is_valid_handle(new_handle));
    }

    #[test]
    fn invalid_mutable_access_returns_dummy_slot() {
        let mut arena = PagedArena::<u32>::new();

        *arena.get_mut(ArenaHandle::default()) = 99;

        assert_eq!(arena.get(ArenaHandle::default()), &0);
    }
}
