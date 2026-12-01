//! `vector.c`: generic identity collections and snapshot iterators.

use std::rc::Rc;

use crate::*;

/// The parameterized interfaces passed to C's `vector_create`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VectorIids {
    pub vector: Guid,
    pub view: Guid,
    pub iterable: Guid,
    pub iterator: Guid,
}

pub const OCCLUSION_IIDS: VectorIids = VectorIids {
    vector: IID_IVECTOR_COREINPUTVIEWOCCLUSION,
    view: IID_IVECTORVIEW_COREINPUTVIEWOCCLUSION,
    iterable: IID_IITERABLE_COREINPUTVIEWOCCLUSION,
    iterator: IID_IITERATOR_COREINPUTVIEWOCCLUSION,
};

/// `IndexOf` compares pointer identity, returns the first match, or `(0, false)`.
fn index_of<T>(elements: &[Rc<T>], element: &Rc<T>) -> (usize, bool) {
    match elements.iter().position(|item| Rc::ptr_eq(item, element)) {
        Some(index) => (index, true),
        None => (0, false),
    }
}

fn get_many<T>(elements: &[Rc<T>], start: usize, capacity: usize) -> Result<&[Rc<T>], Hresult> {
    if start >= elements.len() {
        return Err(E_BOUNDS);
    }
    let count = capacity.min(elements.len() - start);
    Ok(&elements[start..start + count])
}

/// Mutable `IVector<T>`. Element handles preserve reference identity, not value equality.
#[derive(Debug)]
pub struct Vector<T> {
    iids: VectorIids,
    elements: Vec<Rc<T>>,
}

impl<T> Inspectable for Vector<T> {
    fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        if is_agile_base_interface(iid) || *iid == self.iids.vector {
            Ok(Interface::Vector)
        } else if *iid == self.iids.iterable {
            Ok(Interface::Iterable)
        } else {
            Err(E_NOINTERFACE)
        }
    }
}

impl<T> Vector<T> {
    pub fn new(iids: VectorIids) -> Self {
        Self {
            iids,
            elements: Vec::new(),
        }
    }

    pub fn get_at(&self, index: usize) -> Result<Rc<T>, Hresult> {
        self.elements.get(index).cloned().ok_or(E_BOUNDS)
    }

    pub fn size(&self) -> usize {
        self.elements.len()
    }

    /// `vector_GetView` copies the handles, so later vector mutations cannot change the view.
    pub fn get_view(&self) -> VectorView<T> {
        VectorView {
            iids: self.iids,
            elements: self.elements.clone().into(),
        }
    }

    pub fn index_of(&self, element: &Rc<T>) -> (usize, bool) {
        index_of(&self.elements, element)
    }

    pub fn set_at(&mut self, index: usize, value: Rc<T>) -> Hresult {
        let Some(element) = self.elements.get_mut(index) else {
            return E_BOUNDS;
        };
        *element = value;
        S_OK
    }

    /// C does not validate `index > size`; this safe port returns E_BOUNDS instead of UB.
    pub fn insert_at(&mut self, index: usize, value: Rc<T>) -> Hresult {
        if index > self.elements.len() {
            return E_BOUNDS;
        }
        self.elements.insert(index, value);
        S_OK
    }

    pub fn remove_at(&mut self, index: usize) -> Hresult {
        if index >= self.elements.len() {
            return E_BOUNDS;
        }
        self.elements.remove(index);
        S_OK
    }

    pub fn append(&mut self, value: Rc<T>) -> Hresult {
        self.insert_at(self.size(), value)
    }

    /// In particular, removing from an empty vector succeeds.
    pub fn remove_at_end(&mut self) -> Hresult {
        self.elements.pop();
        S_OK
    }

    pub fn clear(&mut self) -> Hresult {
        self.elements = Vec::new();
        S_OK
    }

    pub fn get_many(&self, start: usize, capacity: usize) -> Result<&[Rc<T>], Hresult> {
        get_many(&self.elements, start, capacity)
    }

    pub fn replace_all(&mut self, items: &[Rc<T>]) -> Hresult {
        self.clear();
        self.elements.extend_from_slice(items);
        S_OK
    }

    /// `iterable_First` first creates a snapshot, then an iterator over it.
    pub fn first(&self) -> VectorIterator<T> {
        self.get_view().first()
    }
}

/// Immutable snapshot of the vector's handles, not a live view of the vector.
#[derive(Debug)]
pub struct VectorView<T> {
    iids: VectorIids,
    elements: Rc<[Rc<T>]>,
}

impl<T> Inspectable for VectorView<T> {
    fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        if is_agile_base_interface(iid) || *iid == self.iids.view {
            Ok(Interface::VectorView)
        } else if *iid == self.iids.iterable {
            Ok(Interface::Iterable)
        } else {
            Err(E_NOINTERFACE)
        }
    }
}

impl<T> VectorView<T> {
    pub fn get_at(&self, index: usize) -> Result<Rc<T>, Hresult> {
        self.elements.get(index).cloned().ok_or(E_BOUNDS)
    }

    pub fn size(&self) -> usize {
        self.elements.len()
    }

    pub fn index_of(&self, element: &Rc<T>) -> (usize, bool) {
        index_of(&self.elements, element)
    }

    pub fn get_many(&self, start: usize, capacity: usize) -> Result<&[Rc<T>], Hresult> {
        get_many(&self.elements, start, capacity)
    }

    pub fn first(&self) -> VectorIterator<T> {
        VectorIterator {
            view: VectorView {
                iids: self.iids,
                elements: Rc::clone(&self.elements),
            },
            index: 0,
        }
    }
}

/// WinRT's explicit cursor, not Rust's `Iterator`: `current` starts at element zero,
/// and `get_many` deliberately does not advance (as in `iterator_GetMany`).
#[derive(Debug)]
pub struct VectorIterator<T> {
    view: VectorView<T>,
    index: usize,
}

impl<T> Inspectable for VectorIterator<T> {
    fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult> {
        if is_agile_base_interface(iid) || *iid == self.view.iids.iterator {
            Ok(Interface::Iterator)
        } else {
            Err(E_NOINTERFACE)
        }
    }
}

impl<T> VectorIterator<T> {
    pub fn current(&self) -> Result<Rc<T>, Hresult> {
        self.view.get_at(self.index)
    }

    pub fn has_current(&self) -> bool {
        self.index < self.view.size()
    }

    /// Exhaustion saturates the cursor at the snapshot size.
    pub fn move_next(&mut self) -> bool {
        if self.has_current() {
            self.index += 1;
        }
        self.has_current()
    }

    pub fn get_many(&self, capacity: usize) -> Result<&[Rc<T>], Hresult> {
        self.view.get_many(self.index, capacity)
    }
}
