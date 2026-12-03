//! DLL lifecycle state and export declarations from avicap32_main.c / avicap32.spec.

use crate::{
    cap_create_capture_window_a, cap_create_capture_window_w, check_class_registration,
    check_class_unregistration, CaptureWindowArgs, ClassError, Hwnd, WindowError, WindowHost,
    AVICAP_WINDOW_CLASS, CLASS_NAME,
};

pub const DLL_PROCESS_DETACH: u32 = 0;
pub const DLL_PROCESS_ATTACH: u32 = 1;
pub const DLL_THREAD_ATTACH: u32 = 2;
pub const DLL_THREAD_DETACH: u32 = 3;

/// Loader services that `DllMain` calls before registering the window class.
pub trait ModuleHost {
    fn disable_thread_library_calls(&self, instance: usize);
    fn init_unix_call(&self);
}

/// Per-DLL instance state, with registration diagnostics retained instead of logged.
pub struct AvicapModule<H: WindowHost + ModuleHost> {
    host: H,
    instance: usize,
    class_errors: Vec<ClassError>,
}

impl<H: WindowHost + ModuleHost> AvicapModule<H> {
    pub fn new(host: H) -> Self {
        Self {
            host,
            instance: 0,
            class_errors: Vec::new(),
        }
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn instance(&self) -> usize {
        self.instance
    }

    pub fn class_errors(&self) -> &[ClassError] {
        &self.class_errors
    }

    /// Creates a capture window with the DLL instance recorded at process attach.
    pub fn create_capture_window_w(
        &self,
        window_name: Option<&[u16]>,
        args: CaptureWindowArgs,
    ) -> Hwnd {
        cap_create_capture_window_w(&self.host, self.instance, window_name, args)
    }

    pub fn create_capture_window_a(
        &self,
        window_name: Option<&[u8]>,
        args: CaptureWindowArgs,
    ) -> Result<Hwnd, WindowError> {
        cap_create_capture_window_a(&self.host, self.instance, window_name, args)
    }

    /// Wine always returns TRUE, including after class registration failure.
    /// `reserved` indicates process termination on detach; it suppresses cleanup.
    pub fn dll_main(&mut self, instance: usize, reason: u32, reserved: bool) -> bool {
        match reason {
            DLL_PROCESS_ATTACH => {
                self.host.disable_thread_library_calls(instance);
                self.host.init_unix_call();
                // Wine registers using the old global value (initially zero),
                // then assigns the instance passed to DllMain.
                let result = self
                    .host
                    .register_class(&AVICAP_WINDOW_CLASS, self.instance);
                if let Err(error) = check_class_registration(result) {
                    self.class_errors.push(error);
                }
                self.instance = instance;
            }
            DLL_PROCESS_DETACH if !reserved => {
                let result = self.host.unregister_class(CLASS_NAME, self.instance);
                if let Err(error) = check_class_unregistration(result) {
                    self.class_errors.push(error);
                }
            }
            _ => {}
        }
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportArg {
    Str,
    WStr,
    Long,
    Ptr,
}

/// Spec metadata only; these declarations do not provide a native DLL ABI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub name: &'static str,
    pub args: &'static [ExportArg],
}

pub const EXPORTS: &[Export] = &[
    Export {
        name: "capCreateCaptureWindowA",
        args: &[
            ExportArg::Str,
            ExportArg::Long,
            ExportArg::Long,
            ExportArg::Long,
            ExportArg::Long,
            ExportArg::Long,
            ExportArg::Long,
            ExportArg::Long,
        ],
    },
    Export {
        name: "capCreateCaptureWindowW",
        args: &[
            ExportArg::WStr,
            ExportArg::Long,
            ExportArg::Long,
            ExportArg::Long,
            ExportArg::Long,
            ExportArg::Long,
            ExportArg::Long,
            ExportArg::Long,
        ],
    },
    Export {
        name: "capGetDriverDescriptionA",
        args: &[
            ExportArg::Long,
            ExportArg::Ptr,
            ExportArg::Long,
            ExportArg::Ptr,
            ExportArg::Long,
        ],
    },
    Export {
        name: "capGetDriverDescriptionW",
        args: &[
            ExportArg::Long,
            ExportArg::Ptr,
            ExportArg::Long,
            ExportArg::Ptr,
            ExportArg::Long,
        ],
    },
];
