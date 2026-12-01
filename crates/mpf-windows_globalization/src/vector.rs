//! `hstring_vector` (`IVectorView<HSTRING>` and `IIterable<HSTRING>`) and `iterator_hstring`
//! (`IIterator<HSTRING>`) from `main.c`.

use crate::{query_interface, Iid, Inspectable, E_BOUNDS, HRESULT};

/// `struct hstring_vector`: an immutable list of strings.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HStringVector {
    values: Vec<String>,
}

impl HStringVector {
    /// `hstring_vector_create`.
    pub fn new(values: Vec<String>) -> Self {
        Self { values }
    }

    /// The stored strings.
    pub fn values(&self) -> &[String] {
        &self.values
    }

    /// `hstring_vector_GetAt`: `E_BOUNDS` when `index >= count`.
    pub fn get_at(&self, index: u32) -> Result<String, HRESULT> {
        self.values.get(index as usize).cloned().ok_or(E_BOUNDS)
    }

    /// `hstring_vector_get_Size`.
    pub fn size(&self) -> u32 {
        len_u32(self.values.len())
    }

    /// `hstring_vector_IndexOf`: `(index, found)`, by ordinal comparison. The index is 0 when
    /// the element is not found.
    pub fn index_of(&self, element: &str) -> (u32, bool) {
        match self.values.iter().position(|value| value == element) {
            Some(index) => (len_u32(index), true),
            None => (0, false),
        }
    }

    /// `hstring_vector_GetMany`: clears all of `items`, then copies the values from
    /// `start_index` on into them. Returns the number copied; the `HRESULT` is always `S_OK`.
    pub fn get_many(&self, start_index: u32, items: &mut [Option<String>]) -> u32 {
        items.fill(None);
        let source = self.values.get(start_index as usize..).unwrap_or(&[]);
        let mut count = 0;
        for (item, value) in items.iter_mut().zip(source) {
            *item = Some(value.clone());
            count += 1;
        }
        count
    }

    /// `iterable_view_hstring_First`: an iterator at index 0.
    pub fn first(&self) -> HStringIterator<'_> {
        HStringIterator {
            view: self,
            index: 0,
            size: self.size(),
        }
    }
}

/// `IVectorView<HSTRING>` and `IIterable<HSTRING>` share one `QueryInterface`.
impl Inspectable for HStringVector {
    fn query_interface(&self, iid: Iid) -> HRESULT {
        query_interface(iid, &[Iid::VectorViewHString, Iid::IterableHString])
    }
}

/// `struct iterator_hstring`: a cursor over an [`HStringVector`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HStringIterator<'a> {
    view: &'a HStringVector,
    index: u32,
    size: u32,
}

impl HStringIterator<'_> {
    /// The current index.
    pub fn index(&self) -> u32 {
        self.index
    }

    /// `iterator_hstring_get_Current`: `GetAt(index)`, so `E_BOUNDS` past the end.
    pub fn current(&self) -> Result<String, HRESULT> {
        self.view.get_at(self.index)
    }

    /// `iterator_hstring_get_HasCurrent`.
    pub fn has_current(&self) -> bool {
        self.index < self.size
    }

    /// `iterator_hstring_MoveNext`: advances unless already past the end, then reports
    /// `HasCurrent`.
    pub fn move_next(&mut self) -> bool {
        if self.index < self.size {
            self.index += 1;
        }
        self.has_current()
    }

    /// `iterator_hstring_GetMany`: `GetMany(index, ...)` on the view. The iterator does not
    /// advance.
    pub fn get_many(&self, items: &mut [Option<String>]) -> u32 {
        self.view.get_many(self.index, items)
    }
}

impl Inspectable for HStringIterator<'_> {
    fn query_interface(&self, iid: Iid) -> HRESULT {
        query_interface(iid, &[Iid::IteratorHString])
    }
}

fn len_u32(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}
