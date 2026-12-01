//! `vector.c`: bounds, snapshot views and iterator behavior, without COM identity.

use crate::{HResult, E_BOUNDS};

/// Use identity keys as T to reproduce COM pointer identity in IndexOf.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vector<T> {
    items: Vec<T>,
}

impl<T: Clone + PartialEq> Vector<T> {
    pub fn new(items: Vec<T>) -> Self {
        Self { items }
    }

    pub fn size(&self) -> usize {
        self.items.len()
    }

    pub fn get_at(&self, index: usize) -> Result<&T, HResult> {
        self.items.get(index).ok_or(E_BOUNDS)
    }

    pub fn index_of(&self, item: &T) -> (usize, bool) {
        self.items
            .iter()
            .position(|v| v == item)
            .map_or((0, false), |i| (i, true))
    }

    pub fn set_at(&mut self, index: usize, item: T) -> Result<(), HResult> {
        *self.items.get_mut(index).ok_or(E_BOUNDS)? = item;
        Ok(())
    }

    /// Unlike C's unchecked memmove, invalid insertion indices return E_BOUNDS.
    pub fn insert_at(&mut self, index: usize, item: T) -> Result<(), HResult> {
        if index > self.items.len() {
            return Err(E_BOUNDS);
        }
        self.items.insert(index, item);
        Ok(())
    }

    pub fn remove_at(&mut self, index: usize) -> Result<T, HResult> {
        if index >= self.items.len() {
            return Err(E_BOUNDS);
        }
        Ok(self.items.remove(index))
    }

    pub fn append(&mut self, item: T) {
        self.items.push(item);
    }

    /// Empty vectors are accepted by vector_RemoveAtEnd.
    pub fn remove_at_end(&mut self) {
        self.items.pop();
    }

    pub fn clear(&mut self) {
        self.items = Vec::new();
    }

    pub fn replace_all(&mut self, items: &[T]) {
        self.items = items.to_vec();
    }

    /// Even a zero-sized request at size is E_BOUNDS, including an empty vector.
    pub fn get_many(&self, start: usize, count: usize) -> Result<&[T], HResult> {
        if start >= self.size() {
            return Err(E_BOUNDS);
        }
        Ok(&self.items[start..start.saturating_add(count).min(self.size())])
    }

    /// `vector_GetView` copies the element list, not a live view.
    pub fn view(&self) -> Self {
        self.clone()
    }

    pub fn first(&self) -> Cursor<T> {
        Cursor {
            view: self.view(),
            index: 0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Cursor<T> {
    view: Vector<T>,
    index: usize,
}

impl<T: Clone + PartialEq> Cursor<T> {
    pub fn current(&self) -> Result<&T, HResult> {
        self.view.get_at(self.index)
    }

    pub fn has_current(&self) -> bool {
        self.index < self.view.size()
    }

    pub fn move_next(&mut self) -> bool {
        if self.has_current() {
            self.index += 1;
        }
        self.has_current()
    }

    /// Reference quirk: iterator_GetMany does NOT advance its index.
    pub fn get_many(&self, count: usize) -> Result<&[T], HResult> {
        self.view.get_many(self.index, count)
    }
}
