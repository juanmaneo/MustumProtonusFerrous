//! Portable `IVector<IInspectable*>`, vector-view and iterator behavior from Wine's `vector.c`.

use std::rc::Rc;

use crate::{HResult, InterfaceId, E_BOUNDS, E_NOTIMPL, S_OK};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VectorIids {
    pub vector: InterfaceId,
    pub view: InterfaceId,
    pub iterable: InterfaceId,
    pub iterator: InterfaceId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionInterface {
    Primary,
    Iterable,
}

fn collection_query(
    primary: InterfaceId,
    iterable: InterfaceId,
    iid: InterfaceId,
) -> Result<CollectionInterface, HResult> {
    if iid.is_base() || iid == primary {
        Ok(CollectionInterface::Primary)
    } else if iid == iterable {
        Ok(CollectionInterface::Iterable)
    } else {
        Err(crate::E_NOINTERFACE)
    }
}

fn get_many<T: Clone>(items: &[T], start: u32, count: u32) -> Result<Vec<T>, HResult> {
    let start = start as usize;
    if start >= items.len() {
        return Err(E_BOUNDS);
    }
    Ok(items
        .iter()
        .skip(start)
        .take(count as usize)
        .cloned()
        .collect())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vector<T> {
    iids: VectorIids,
    items: Vec<T>,
    logical_capacity: u32,
}

impl<T> Vector<T> {
    /// Wine's `vector_create` starts with no allocated elements.
    pub fn new(iids: VectorIids) -> Self {
        Self {
            iids,
            items: Vec::new(),
            logical_capacity: 0,
        }
    }

    pub fn iids(&self) -> VectorIids {
        self.iids
    }
    pub fn size(&self) -> u32 {
        self.items.len() as u32
    }
    pub fn capacity(&self) -> u32 {
        self.logical_capacity
    }
    pub fn query_interface(&self, iid: InterfaceId) -> Result<CollectionInterface, HResult> {
        collection_query(self.iids.vector, self.iids.iterable, iid)
    }

    pub fn set_at(&mut self, index: u32, value: T) -> HResult {
        match self.items.get_mut(index as usize) {
            Some(item) => {
                *item = value;
                S_OK
            }
            None => E_BOUNDS,
        }
    }

    /// Wine's `InsertAt` has undefined behavior past `Size`; the portable API rejects it.
    pub fn insert_at(&mut self, index: u32, value: T) -> HResult {
        if index > self.size() {
            return E_BOUNDS;
        }
        if self.size() == self.logical_capacity {
            self.logical_capacity = self
                .logical_capacity
                .wrapping_mul(3)
                .checked_div(2)
                .unwrap_or(0)
                .max(32);
        }
        self.items.insert(index as usize, value);
        S_OK
    }

    pub fn append(&mut self, value: T) -> HResult {
        self.insert_at(self.size(), value)
    }

    pub fn remove_at(&mut self, index: u32) -> HResult {
        if index >= self.size() {
            return E_BOUNDS;
        }
        self.items.remove(index as usize);
        S_OK
    }

    /// Like Wine, removing the end of an empty vector is successful.
    pub fn remove_at_end(&mut self) -> HResult {
        self.items.pop();
        S_OK
    }

    pub fn clear(&mut self) -> HResult {
        self.items = Vec::new();
        self.logical_capacity = 0;
        S_OK
    }
}

impl<T: Clone> Vector<T> {
    pub fn get_at(&self, index: u32) -> Result<T, HResult> {
        self.items.get(index as usize).cloned().ok_or(E_BOUNDS)
    }

    /// `GetView` creates an independent snapshot that retains the current elements.
    pub fn get_view(&self) -> VectorView<T> {
        VectorView {
            iids: self.iids,
            items: Rc::from(self.items.clone()),
        }
    }

    pub fn get_many(&self, start: u32, count: u32) -> Result<Vec<T>, HResult> {
        get_many(&self.items, start, count)
    }

    /// Wine clears first, then appends all elements.
    pub fn replace_all(&mut self, items: &[T]) -> HResult {
        self.clear();
        for item in items {
            self.append(item.clone());
        }
        S_OK
    }

    /// `IIterable::First` iterates a fresh view, not the live vector.
    pub fn first(&self) -> Iterator<T> {
        self.get_view().first()
    }
}

impl<T: PartialEq> Vector<T> {
    pub fn index_of(&self, value: &T) -> (bool, u32) {
        self.items
            .iter()
            .position(|item| item == value)
            .map(|i| (true, i as u32))
            .unwrap_or((false, 0))
    }
}

impl<T> Vector<T> {
    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct VectorView<T> {
    iids: VectorIids,
    items: Rc<[T]>,
}

impl<T> Clone for VectorView<T> {
    fn clone(&self) -> Self {
        Self {
            iids: self.iids,
            items: Rc::clone(&self.items),
        }
    }
}

impl<T> VectorView<T> {
    pub fn iids(&self) -> VectorIids {
        self.iids
    }
    pub fn size(&self) -> u32 {
        self.items.len() as u32
    }
    pub fn query_interface(&self, iid: InterfaceId) -> Result<CollectionInterface, HResult> {
        collection_query(self.iids.view, self.iids.iterable, iid)
    }
    pub fn first(&self) -> Iterator<T> {
        Iterator {
            iid: self.iids.iterator,
            view: self.clone(),
            index: 0,
            size: self.size(),
        }
    }
    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }
}

impl<T: Clone> VectorView<T> {
    pub fn get_at(&self, index: u32) -> Result<T, HResult> {
        self.items.get(index as usize).cloned().ok_or(E_BOUNDS)
    }
    pub fn get_many(&self, start: u32, count: u32) -> Result<Vec<T>, HResult> {
        get_many(&self.items, start, count)
    }
}

impl<T: PartialEq> VectorView<T> {
    pub fn index_of(&self, value: &T) -> (bool, u32) {
        self.items
            .iter()
            .position(|item| item == value)
            .map(|i| (true, i as u32))
            .unwrap_or((false, 0))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iterator<T> {
    iid: InterfaceId,
    view: VectorView<T>,
    index: u32,
    size: u32,
}

impl<T> Iterator<T> {
    pub fn index(&self) -> u32 {
        self.index
    }
    pub fn has_current(&self) -> bool {
        self.index < self.size
    }
    /// Advances at most once and returns the new `HasCurrent` state.
    pub fn move_next(&mut self) -> bool {
        if self.index < self.size {
            self.index += 1;
        }
        self.has_current()
    }
    pub fn query_interface(&self, iid: InterfaceId) -> Result<CollectionInterface, HResult> {
        if iid.is_base() || iid == self.iid {
            Ok(CollectionInterface::Primary)
        } else {
            Err(crate::E_NOINTERFACE)
        }
    }
    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }
}

impl<T: Clone> Iterator<T> {
    pub fn current(&self) -> Result<T, HResult> {
        self.view.get_at(self.index)
    }
    /// Wine's `GetMany` does not advance the iterator.
    pub fn get_many(&self, count: u32) -> Result<Vec<T>, HResult> {
        self.view.get_many(self.index, count)
    }
}
