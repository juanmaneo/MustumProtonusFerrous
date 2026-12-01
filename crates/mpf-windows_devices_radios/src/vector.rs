//! The `IVector<IInspectable*>`, `IVectorView<IInspectable*>` and `IIterator<IInspectable*>`
//! objects from Wine's `dlls/windows.devices.radios/vector.c`.

use std::rc::Rc;

use crate::{Hresult, Iid, Inspectable, E_BOUNDS, E_NOINTERFACE, S_OK};

/// `struct vector_iids`: the IIDs under which a vector and the objects derived from it answer
/// `QueryInterface`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VectorIids {
    pub vector: Iid,
    pub view: Iid,
    pub iterable: Iid,
    pub iterator: Iid,
}

/// The interface pointer that a collection's `QueryInterface` hands out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CollectionInterface {
    /// The object's own interface (`IVector`, `IVectorView` or `IIterator`).
    Primary,
    /// The `IIterable` interface of a vector or vector view.
    Iterable,
}

/// The vector and vector view `QueryInterface`: base interfaces and `primary` give the
/// primary interface, `iids.iterable` gives `IIterable`.
fn collection_query_interface(
    primary: Iid,
    iterable: Iid,
    iid: Iid,
) -> Result<CollectionInterface, Hresult> {
    if iid.is_base() || iid == primary {
        Ok(CollectionInterface::Primary)
    } else if iid == iterable {
        Ok(CollectionInterface::Iterable)
    } else {
        Err(E_NOINTERFACE)
    }
}

/// `GetAt`: `E_BOUNDS` past the end.
fn get_at<T: Clone>(elements: &[T], index: u32) -> Result<T, Hresult> {
    elements.get(index as usize).cloned().ok_or(E_BOUNDS)
}

/// `IndexOf`: whether the element was found, and its first index (0 when not found).
fn index_of<T: PartialEq>(elements: &[T], element: &T) -> (bool, u32) {
    match elements.iter().position(|e| e == element) {
        Some(i) => (true, i as u32),
        None => (false, 0),
    }
}

/// `GetMany`: up to `items_size` elements from `start_index`. A start at or past the end is
/// `E_BOUNDS`, even when nothing is requested.
fn get_many<T: Clone>(
    elements: &[T],
    start_index: u32,
    items_size: u32,
) -> Result<Vec<T>, Hresult> {
    if start_index as usize >= elements.len() {
        return Err(E_BOUNDS);
    }
    Ok(elements[start_index as usize..]
        .iter()
        .take(items_size as usize)
        .cloned()
        .collect())
}

/// `struct vector`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Vector<T> {
    iids: VectorIids,
    elements: Vec<T>,
    capacity: u32,
}

impl<T> Vector<T> {
    /// `vector_create`: empty, with no storage.
    pub fn new(iids: VectorIids) -> Self {
        Self {
            iids,
            elements: Vec::new(),
            capacity: 0,
        }
    }

    pub fn iids(&self) -> VectorIids {
        self.iids
    }

    /// `vector_QueryInterface`.
    pub fn query_interface(&self, iid: Iid) -> Result<CollectionInterface, Hresult> {
        collection_query_interface(self.iids.vector, self.iids.iterable, iid)
    }

    /// `vector_get_Size`.
    pub fn size(&self) -> u32 {
        self.elements.len() as u32
    }

    /// The reference's logical capacity: grown to `max(32, capacity * 3 / 2)` when
    /// full, and reset to 0 by `Clear`. Rust's actual storage allocation is independent.
    pub fn capacity(&self) -> u32 {
        self.capacity
    }

    /// `vector_SetAt`.
    pub fn set_at(&mut self, index: u32, value: T) -> Hresult {
        match self.elements.get_mut(index as usize) {
            Some(slot) => {
                *slot = value;
                S_OK
            }
            None => E_BOUNDS,
        }
    }

    /// `vector_InsertAt`. An index past the end is `E_BOUNDS` (undefined behavior in the
    /// reference).
    pub fn insert_at(&mut self, index: u32, value: T) -> Hresult {
        if index > self.size() {
            return E_BOUNDS;
        }
        if self.size() == self.capacity {
            self.capacity = (self.capacity.wrapping_mul(3) / 2).max(32);
        }
        self.elements.insert(index as usize, value);
        S_OK
    }

    /// `vector_RemoveAt`.
    pub fn remove_at(&mut self, index: u32) -> Hresult {
        if index >= self.size() {
            return E_BOUNDS;
        }
        self.elements.remove(index as usize);
        S_OK
    }

    /// `vector_Append`: `InsertAt(size, value)`.
    pub fn append(&mut self, value: T) -> Hresult {
        self.insert_at(self.size(), value)
    }

    /// `vector_RemoveAtEnd`: succeeds on an empty vector too.
    pub fn remove_at_end(&mut self) -> Hresult {
        self.elements.pop();
        S_OK
    }

    /// `vector_Clear`: drops the elements and the storage.
    pub fn clear(&mut self) -> Hresult {
        self.elements = Vec::new();
        self.capacity = 0;
        S_OK
    }
}

impl<T: Clone> Vector<T> {
    /// `vector_GetAt`.
    pub fn get_at(&self, index: u32) -> Result<T, Hresult> {
        get_at(&self.elements, index)
    }

    /// `vector_GetView`: a snapshot of the current elements.
    pub fn get_view(&self) -> VectorView<T> {
        VectorView {
            iids: self.iids,
            elements: self.elements.as_slice().into(),
        }
    }

    /// `vector_GetMany`.
    pub fn get_many(&self, start_index: u32, items_size: u32) -> Result<Vec<T>, Hresult> {
        get_many(&self.elements, start_index, items_size)
    }

    /// `vector_ReplaceAll`: `Clear`, then `Append` each item.
    pub fn replace_all(&mut self, items: &[T]) -> Hresult {
        let mut hr = self.clear();
        for item in items {
            hr = self.append(item.clone());
        }
        hr
    }

    /// `iterable_First`: an iterator over a fresh view of the vector.
    pub fn first(&self) -> Iterator<T> {
        self.get_view().first()
    }
}

impl<T: PartialEq> Vector<T> {
    /// `vector_IndexOf`.
    pub fn index_of(&self, element: &T) -> (bool, u32) {
        index_of(&self.elements, element)
    }
}

impl<T> Inspectable for Vector<T> {}

/// `struct vector_view`: an immutable snapshot taken by `GetView`.
#[derive(Debug, PartialEq, Eq)]
pub struct VectorView<T> {
    iids: VectorIids,
    elements: Rc<[T]>,
}

impl<T> Clone for VectorView<T> {
    /// Another reference to the same view, as `AddRef` gives.
    fn clone(&self) -> Self {
        Self {
            iids: self.iids,
            elements: Rc::clone(&self.elements),
        }
    }
}

impl<T> VectorView<T> {
    pub fn iids(&self) -> VectorIids {
        self.iids
    }

    /// `vector_view_QueryInterface`.
    pub fn query_interface(&self, iid: Iid) -> Result<CollectionInterface, Hresult> {
        collection_query_interface(self.iids.view, self.iids.iterable, iid)
    }

    /// `vector_view_get_Size`.
    pub fn size(&self) -> u32 {
        self.elements.len() as u32
    }

    /// `iterable_view_First`: an iterator at index 0 under `iids.iterator`.
    pub fn first(&self) -> Iterator<T> {
        Iterator {
            iid: self.iids.iterator,
            view: self.clone(),
            index: 0,
            size: self.size(),
        }
    }
}

impl<T: Clone> VectorView<T> {
    /// `vector_view_GetAt`.
    pub fn get_at(&self, index: u32) -> Result<T, Hresult> {
        get_at(&self.elements, index)
    }

    /// `vector_view_GetMany`.
    pub fn get_many(&self, start_index: u32, items_size: u32) -> Result<Vec<T>, Hresult> {
        get_many(&self.elements, start_index, items_size)
    }
}

impl<T: PartialEq> VectorView<T> {
    /// `vector_view_IndexOf`.
    pub fn index_of(&self, element: &T) -> (bool, u32) {
        index_of(&self.elements, element)
    }
}

impl<T> Inspectable for VectorView<T> {}

/// `struct iterator`: a position in a vector view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Iterator<T> {
    iid: Iid,
    view: VectorView<T>,
    index: u32,
    size: u32,
}

impl<T> Iterator<T> {
    /// `iterator_QueryInterface`: base interfaces and the iterator IID.
    pub fn query_interface(&self, iid: Iid) -> Result<CollectionInterface, Hresult> {
        if iid.is_base() || iid == self.iid {
            Ok(CollectionInterface::Primary)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    /// The current index into the view.
    pub fn index(&self) -> u32 {
        self.index
    }

    /// `iterator_get_HasCurrent`.
    pub fn has_current(&self) -> bool {
        self.index < self.size
    }

    /// `iterator_MoveNext`: advances unless already at the end, then reports `HasCurrent`.
    pub fn move_next(&mut self) -> bool {
        if self.index < self.size {
            self.index += 1;
        }
        self.has_current()
    }
}

impl<T: Clone> Iterator<T> {
    /// `iterator_get_Current`: `GetAt` on the view, so `E_BOUNDS` at the end.
    pub fn current(&self) -> Result<T, Hresult> {
        self.view.get_at(self.index)
    }

    /// `iterator_GetMany`: `GetMany` on the view from the current index. It does not advance
    /// the iterator.
    pub fn get_many(&self, items_size: u32) -> Result<Vec<T>, Hresult> {
        self.view.get_many(self.index, items_size)
    }
}

impl<T> Inspectable for Iterator<T> {}
