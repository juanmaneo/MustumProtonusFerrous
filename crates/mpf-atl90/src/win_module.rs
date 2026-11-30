use std::collections::VecDeque;
use std::sync::Mutex;

/// Portable state for Wine's `_ATL_WIN_MODULE` create-window data list.
///
/// Thread IDs are supplied by the caller to stand in for `GetCurrentThreadId`, keeping the list
/// behavior deterministic and independent of platform thread-ID APIs.
#[derive(Default)]
pub struct AtlWinModule {
    create_wnd_list: Mutex<VecDeque<CreateWndData>>,
}

struct CreateWndData {
    object: usize,
    thread_id: u32,
}

/// Adds data at the head of the pending create-window list, as
/// `AtlWinModuleAddCreateWndData` does.
pub fn atl_win_module_add_create_wnd_data(module: &AtlWinModule, thread_id: u32, object: usize) {
    module
        .create_wnd_list
        .lock()
        .expect("ATL window module list lock poisoned")
        .push_front(CreateWndData { object, thread_id });
}

/// Removes and returns the newest pending object belonging to `thread_id`.
///
/// Entries for other threads are left in the list. This models
/// `AtlWinModuleExtractCreateWndData` without relying on a Windows thread ID API.
pub fn atl_win_module_extract_create_wnd_data(
    module: &AtlWinModule,
    thread_id: u32,
) -> Option<usize> {
    let mut list = module
        .create_wnd_list
        .lock()
        .expect("ATL window module list lock poisoned");
    let index = list.iter().position(|data| data.thread_id == thread_id)?;
    list.remove(index).map(|data| data.object)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_window_data_is_lifo_and_extracted_by_thread() {
        // Based on Wine's dlls/atl/tests/module.c:test_winmodule. Its third add becomes the head;
        // extraction skips a middle entry with a different thread ID and leaves it available.
        let module = AtlWinModule::default();
        atl_win_module_add_create_wnd_data(&module, 1, 0xdead_0001);
        atl_win_module_add_create_wnd_data(&module, 2, 0xdead_0002);
        atl_win_module_add_create_wnd_data(&module, 1, 0xdead_0003);

        assert_eq!(
            atl_win_module_extract_create_wnd_data(&module, 1),
            Some(0xdead_0003)
        );
        assert_eq!(
            atl_win_module_extract_create_wnd_data(&module, 1),
            Some(0xdead_0001)
        );
        assert_eq!(atl_win_module_extract_create_wnd_data(&module, 1), None);
        assert_eq!(
            atl_win_module_extract_create_wnd_data(&module, 2),
            Some(0xdead_0002)
        );
        assert_eq!(atl_win_module_extract_create_wnd_data(&module, 2), None);
    }
}
