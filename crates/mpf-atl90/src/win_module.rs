use crate::register::{Hresult, S_OK};
use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

/// `E_INVALIDARG` from `include/winerror.h`.
pub const E_INVALIDARG: Hresult = 0x8007_0057_u32 as Hresult;

/// Portable state for Wine's `_ATL_WIN_MODULE` create-window data list.
///
/// Thread IDs are supplied by the caller to stand in for `GetCurrentThreadId`, keeping the list
/// behavior deterministic and independent of platform thread-ID APIs.
#[derive(Default)]
pub struct AtlWinModule {
    create_wnd_list: Mutex<VecDeque<CreateWndData>>,
}

impl AtlWinModule {
    fn lock_create_wnd_list(
        &self,
    ) -> Result<std::sync::MutexGuard<'_, VecDeque<CreateWndData>>, PoisonError<()>> {
        self.create_wnd_list
            .lock()
            .map_err(|_| PoisonError::new(()))
    }
}

struct CreateWndData {
    object: usize,
    thread_id: u32,
}

/// Implements `AtlWinModuleInit`'s exact-size check and list initialization.
///
/// `expected_size` stands in for Wine's `sizeof(*winmod)`, which depends on the target ABI and
/// ATL's version-specific `_ATL_WIN_MODULE` definition. Wine returns `E_INVALIDARG` without
/// changing the module when `cb_size` does not match.
///
/// # Errors
/// Returns the lock's poison error if another thread panicked while holding the module lock.
pub fn atl_win_module_init(
    module: &AtlWinModule,
    cb_size: usize,
    expected_size: usize,
) -> Result<Hresult, PoisonError<()>> {
    if cb_size != expected_size {
        return Ok(E_INVALIDARG);
    }

    let mut list = module.lock_create_wnd_list()?;
    list.clear();
    Ok(S_OK)
}

/// Adds data at the head of the pending create-window list, as
/// `AtlWinModuleAddCreateWndData` does.
///
/// # Errors
/// Returns the lock's poison error if another thread panicked while holding the module lock.
pub fn atl_win_module_add_create_wnd_data(
    module: &AtlWinModule,
    thread_id: u32,
    object: usize,
) -> Result<(), PoisonError<()>> {
    let mut list = module.lock_create_wnd_list()?;
    list.push_front(CreateWndData { object, thread_id });
    Ok(())
}

/// Removes and returns the newest pending object belonging to `thread_id`.
///
/// Entries for other threads are left in the list. This models
/// `AtlWinModuleExtractCreateWndData` without relying on a Windows thread ID API.
///
/// # Errors
/// Returns the lock's poison error if another thread panicked while holding the module lock.
pub fn atl_win_module_extract_create_wnd_data(
    module: &AtlWinModule,
    thread_id: u32,
) -> Result<Option<usize>, PoisonError<()>> {
    let mut list = module.lock_create_wnd_list()?;
    let Some(index) = list.iter().position(|data| data.thread_id == thread_id) else {
        return Ok(None);
    };
    Ok(list.remove(index).map(|data| data.object))
}
