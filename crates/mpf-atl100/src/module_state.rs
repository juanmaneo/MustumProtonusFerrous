use crate::object_map::{Hresult, S_OK};
use std::sync::Mutex;

/// One `_ATL_TERMFUNC_ELEM` callback and its opaque `dw` argument.
#[derive(Clone, Copy)]
struct TermFunc {
    callback: fn(usize),
    dw: usize,
}

/// The ATL100 portions of `_ATL_MODULE` and `_ATL_WIN_MODULE` with OS synchronization abstracted.
///
/// ATL100 is newer than ATL 3.0, so `AtlModuleAddTermFunc` always adds a callback regardless of
/// the module's version-1 structure size. Term functions are prepended and called in that LIFO
/// order by `AtlCallTermFunc`.
#[derive(Default)]
pub struct AtlModule {
    term_funcs: Vec<TermFunc>,
    create_wnd_data: Mutex<Vec<CreateWndData>>,
}

impl AtlModule {
    /// `AtlModuleAddTermFunc` in ATL100. The source allocates a list node and prepends it.
    pub fn add_term_func(&mut self, callback: fn(usize), dw: usize) -> Hresult {
        self.term_funcs.insert(0, TermFunc { callback, dw });
        S_OK
    }

    /// `AtlCallTermFunc`: call each pending callback in list order, then empty the list.
    pub fn call_term_funcs(&mut self) {
        for term_func in self.term_funcs.drain(..) {
            (term_func.callback)(term_func.dw);
        }
    }

    /// `AtlWinModuleAddCreateWndData`: stamps the current thread/object and prepends the record.
    pub fn add_create_wnd_data(&self, mut data: CreateWndData, thread_id: u32, this: usize) {
        data.this_object = this;
        data.thread_id = thread_id;
        self.create_wnd_data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(0, data);
    }

    /// `AtlWinModuleExtractCreateWndData`: remove and return the first record for this thread.
    pub fn extract_create_wnd_data(&self, thread_id: u32) -> Option<usize> {
        let mut list = self
            .create_wnd_data
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let index = list.iter().position(|data| data.thread_id == thread_id)?;
        Some(list.remove(index).this_object)
    }

    /// Number of callbacks currently pending, for callers that need an observable state check.
    pub fn pending_term_funcs(&self) -> usize {
        self.term_funcs.len()
    }
}

/// The fields used from Wine's `_AtlCreateWndData`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CreateWndData {
    pub this_object: usize,
    pub thread_id: u32,
}
