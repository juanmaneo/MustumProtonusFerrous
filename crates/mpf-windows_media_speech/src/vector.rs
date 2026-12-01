//! `vector.c`: snapshot vector/view/iterator with pointer-identity IndexOf.
use crate::{HResult, E_BOUNDS};
use std::sync::Arc;

/// Cloning an item preserves its identity, like duplicating a HSTRING handle.
pub type Item<T> = Arc<T>;

#[derive(Debug)]
pub struct Vector<T> {
    elements: Vec<Item<T>>,
}

impl<T> Clone for Vector<T> {
    /// `vector_hstring_create_copy` (vector.c 734–755): the copy's capacity equals its size.
    fn clone(&self) -> Self {
        Self {
            elements: self.elements.clone(),
        }
    }
}

impl<T> Default for Vector<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Vector<T> {
    pub fn new() -> Self {
        Self {
            elements: Vec::new(),
        }
    }
    pub fn from_items(items: impl IntoIterator<Item = Item<T>>) -> Self {
        Self {
            elements: items.into_iter().collect(),
        }
    }
    pub fn size(&self) -> usize {
        self.elements.len()
    }
    pub fn capacity(&self) -> usize {
        self.elements.capacity()
    }
    pub fn get_at(&self, index: usize) -> Result<Item<T>, HResult> {
        self.elements.get(index).cloned().ok_or(E_BOUNDS)
    }
    pub fn get_many(&self, start: usize, count: usize) -> Result<Vec<Item<T>>, HResult> {
        if start >= self.size() {
            return Err(E_BOUNDS);
        }
        Ok(self.elements[start..].iter().take(count).cloned().collect())
    }
    pub fn index_of(&self, item: &Item<T>) -> (bool, usize) {
        match self
            .elements
            .iter()
            .position(|entry| Arc::ptr_eq(entry, item))
        {
            Some(index) => (true, index),
            None => (false, 0),
        }
    }
    pub fn set_at(&mut self, index: usize, item: Item<T>) -> Result<(), HResult> {
        let Some(entry) = self.elements.get_mut(index) else {
            return Err(E_BOUNDS);
        };
        *entry = item;
        Ok(())
    }
    pub fn insert_at(&mut self, index: usize, item: Item<T>) -> Result<(), HResult> {
        if index > self.size() {
            return Err(E_BOUNDS);
        }
        if self.size() == self.capacity() {
            let target = 32.max(self.capacity() * 3 / 2);
            self.elements.reserve_exact(target - self.capacity());
        }
        self.elements.insert(index, item);
        Ok(())
    }
    pub fn append(&mut self, item: Item<T>) {
        let _ = self.insert_at(self.size(), item);
    }
    pub fn remove_at(&mut self, index: usize) -> Result<(), HResult> {
        if index >= self.size() {
            return Err(E_BOUNDS);
        }
        self.elements.remove(index);
        Ok(())
    }
    pub fn remove_at_end(&mut self) {
        self.elements.pop();
    }
    pub fn clear(&mut self) {
        self.elements = Vec::new();
    }
    pub fn replace_all(&mut self, items: impl IntoIterator<Item = Item<T>>) {
        self.clear();
        for item in items {
            self.append(item);
        }
    }
    pub fn get_view(&self) -> View<T> {
        View {
            elements: self.elements.clone(),
        }
    }
}

#[derive(Debug)]
pub struct View<T> {
    elements: Vec<Item<T>>,
}

impl<T> Clone for View<T> {
    fn clone(&self) -> Self {
        Self {
            elements: self.elements.clone(),
        }
    }
}

impl<T> View<T> {
    pub fn size(&self) -> usize {
        self.elements.len()
    }
    pub fn get_at(&self, index: usize) -> Result<Item<T>, HResult> {
        self.elements.get(index).cloned().ok_or(E_BOUNDS)
    }
    pub fn get_many(&self, start: usize, count: usize) -> Result<Vec<Item<T>>, HResult> {
        if start >= self.size() {
            return Err(E_BOUNDS);
        }
        Ok(self.elements[start..].iter().take(count).cloned().collect())
    }
    pub fn index_of(&self, item: &Item<T>) -> (bool, usize) {
        match self
            .elements
            .iter()
            .position(|entry| Arc::ptr_eq(entry, item))
        {
            Some(index) => (true, index),
            None => (false, 0),
        }
    }
    pub fn first(&self) -> Iterator<T> {
        Iterator {
            view: self.clone(),
            index: 0,
        }
    }
}

#[derive(Debug)]
pub struct Iterator<T> {
    view: View<T>,
    index: usize,
}
impl<T> Iterator<T> {
    pub fn has_current(&self) -> bool {
        self.index < self.view.size()
    }
    pub fn current(&self) -> Result<Item<T>, HResult> {
        self.view.get_at(self.index)
    }
    pub fn move_next(&mut self) -> bool {
        if self.has_current() {
            self.index += 1;
        }
        self.has_current()
    }
    pub fn get_many(&self, count: usize) -> Result<Vec<Item<T>>, HResult> {
        self.view.get_many(self.index, count)
    }
}
