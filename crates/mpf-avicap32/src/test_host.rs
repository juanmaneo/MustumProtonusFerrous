//! Recording fake of the Win32 host used by the window and module check modules.

use std::cell::RefCell;

use crate::{CaptureWindowArgs, CaptureWindowRequest, Hwnd, ModuleHost, WindowClass, WindowHost};

pub(crate) struct RecordingHost {
    pub(crate) calls: RefCell<Vec<String>>,
    pub(crate) created: RefCell<Vec<CaptureWindowRequest>>,
    pub(crate) register: Result<(), u32>,
    pub(crate) unregister: Result<(), u32>,
    pub(crate) window_result: Hwnd,
    pub(crate) proc_result: isize,
}

impl Default for RecordingHost {
    fn default() -> Self {
        Self {
            calls: RefCell::new(Vec::new()),
            created: RefCell::new(Vec::new()),
            register: Ok(()),
            unregister: Ok(()),
            window_result: 0,
            proc_result: 0,
        }
    }
}

impl WindowHost for RecordingHost {
    fn register_class(&self, class: &WindowClass, instance: usize) -> Result<(), u32> {
        self.calls
            .borrow_mut()
            .push(format!("register {} {instance:#x}", class.name));
        self.register
    }

    fn unregister_class(&self, class_name: &str, instance: usize) -> Result<(), u32> {
        self.calls
            .borrow_mut()
            .push(format!("unregister {class_name} {instance:#x}"));
        self.unregister
    }

    fn create_window(&self, request: &CaptureWindowRequest) -> Hwnd {
        self.created.borrow_mut().push(request.clone());
        self.window_result
    }

    fn def_window_proc(&self, hwnd: Hwnd, message: u32, wparam: usize, lparam: isize) -> isize {
        self.calls.borrow_mut().push(format!(
            "def_window_proc {hwnd:#x} {message:#x} {wparam:#x} {lparam:#x}"
        ));
        self.proc_result
    }
}

impl ModuleHost for RecordingHost {
    fn disable_thread_library_calls(&self, instance: usize) {
        self.calls
            .borrow_mut()
            .push(format!("disable_thread_library_calls {instance:#x}"));
    }

    fn init_unix_call(&self) {
        self.calls.borrow_mut().push("init_unix_call".to_owned());
    }
}

pub(crate) fn sample_args() -> CaptureWindowArgs {
    CaptureWindowArgs {
        style: 0x5000_0000,
        x: 1,
        y: -2,
        width: 640,
        height: 480,
        parent: 0xabc,
        id: 99,
    }
}
