use crate::{Hresult, E_INVALIDARG, S_OK};

/// `_ATL_VER_110` from Wine's `include/atlbase.h`.
pub const ATL_VER_110: u32 = 0x0b00;
pub const E_NOTIMPL: Hresult = 0x8000_4001_u32 as Hresult;

/// `AtlGetVersion` ignores its reserved argument and returns the compile-time ATL version.
pub fn atl_get_version(_reserved: usize) -> u32 {
    ATL_VER_110
}

/// `AtlSetPerUserRegistration` is an explicit `E_NOTIMPL` FIXME in Wine 11.22.
pub fn atl_set_per_user_registration(_enabled: bool) -> Hresult {
    E_NOTIMPL
}

/// `AtlGetPerUserRegistration` always writes FALSE and succeeds.
pub fn atl_get_per_user_registration(enabled: &mut bool) -> Hresult {
    *enabled = false;
    S_OK
}

/// `_ATL_TERMFUNC` in Wine's ATL headers.
pub type TermCallback = fn(usize);

/// A portable representation of one `_ATL_TERMFUNC_ELEM`.
#[derive(Clone, Copy)]
struct TermFuncEntry {
    callback: TermCallback,
    data: usize,
}

/// `AtlModuleAddTermFunc` / `AtlCallTermFunc` behavior for an ATL 110 module.
///
/// ATL 110 is greater than `_ATL_VER_30`, so add always prepends an entry. `call` invokes entries
/// newest-first, frees them as it walks, then leaves the list empty.
#[derive(Default)]
pub struct TermFunc {
    entries: Vec<TermFuncEntry>,
}

impl TermFunc {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

pub fn atl_module_add_term_func(
    module: &mut TermFunc,
    callback: TermCallback,
    data: usize,
) -> Hresult {
    module.entries.insert(0, TermFuncEntry { callback, data });
    S_OK
}

pub fn atl_call_term_func(module: &mut TermFunc) {
    while !module.entries.is_empty() {
        let entry = module.entries.remove(0);
        (entry.callback)(entry.data);
    }
}

/// The fields used by `_AtlCreateWndData` and the ATL 110 window-module list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CreateWndData {
    pub this_pointer: usize,
    pub thread_id: u32,
}

/// A portable version of `_ATL_WIN_MODULE::m_pCreateWndList`.
#[derive(Default)]
pub struct WinModule {
    create_window_data: Vec<CreateWndData>,
}

impl WinModule {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pending_create_window_data(&self) -> usize {
        self.create_window_data.len()
    }
}

/// `AtlWinModuleInit` validates `cbSize` against the caller's ABI-specific `sizeof` value and
/// initializes the create-window list. Supplying the expected size keeps native struct layout
/// differences out of this portable model.
pub fn atl_win_module_init(
    module: &mut WinModule,
    cb_size: usize,
    expected_size: usize,
) -> Hresult {
    if cb_size != expected_size {
        return E_INVALIDARG;
    }

    module.create_window_data.clear();
    S_OK
}

/// `AtlWinModuleAddCreateWndData`: records the current thread and prepends to the list.
pub fn atl_win_module_add_create_wnd_data(
    module: &mut WinModule,
    mut data: CreateWndData,
    this_pointer: usize,
    current_thread_id: u32,
) {
    data.this_pointer = this_pointer;
    data.thread_id = current_thread_id;
    module.create_window_data.insert(0, data);
}

/// `AtlWinModuleExtractCreateWndData`: removes and returns the first item belonging to the current
/// thread. Other threads' entries remain linked in their original relative order.
pub fn atl_win_module_extract_create_wnd_data(
    module: &mut WinModule,
    current_thread_id: u32,
) -> Option<usize> {
    let index = module
        .create_window_data
        .iter()
        .position(|entry| entry.thread_id == current_thread_id)?;
    Some(module.create_window_data.remove(index).this_pointer)
}
