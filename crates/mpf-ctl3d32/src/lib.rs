//! Safe Rust model of Wine 11.22's `dlls/ctl3d32/ctl3d32.c` and
//! `dlls/ctl3d32/ctl3d32.spec` behavior.
//!
//! Ported:
//! - The `CTL3D_is_auto_subclass` flag transitions and getter: [`Ctl3d`].
//! - `Ctl3dGetVer` (`MAKEWORD(31, 2)`), fixed-result/no-op exports, and six
//!   zero-returning window procedures: [`get_ver`], functions in [`fixed`] and [`window_proc`].
//! - `Ctl3dDlgFramePaint` forwarding to an injected safe callback representing
//!   `DefWindowProcA`: [`ctl3d_dlg_frame_paint`].
//! - The named export table, ordinals, `stdcall` argument counts, and the
//!   `Ctl3dSetStyle` stub: [`EXPORTS`], [`export`], [`ctl3d_set_style`].
//! - The exception record produced for `Ctl3dSetStyle`: [`StubException`].
//!
//! Not modeled as native Windows behavior:
//! - `Ctl3dSetStyle` returns a safe description of the noncontinuable Wine stub
//!   exception; it does not raise the exception or emulate process termination.
//! - The C flag is process-wide; [`Ctl3d`] keeps the same state per Rust instance.
//! - The crate does not build a DLL or provide the native x86 `stdcall` ABI. The
//!   `DefWindowProcA` dependency is supplied by the caller through a safe callback.

/// The `CTL3D_is_auto_subclass` flag. Wine keeps it in a process-wide static;
/// this type holds the same single bit per instance, and it defaults to FALSE.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ctl3d {
    auto_subclass: bool,
}

impl Ctl3d {
    /// `Ctl3dAutoSubclass`. Sets the flag and returns TRUE. `hinst` is ignored.
    pub fn auto_subclass(&mut self, _hinst: usize) -> bool {
        self.auto_subclass = true;
        true
    }

    /// `Ctl3dAutoSubclassEx`. Sets the flag and returns TRUE. `hinst` and `ty` are ignored.
    pub fn auto_subclass_ex(&mut self, _hinst: usize, _ty: u32) -> bool {
        self.auto_subclass = true;
        true
    }

    /// `Ctl3dUnAutoSubclass`. Clears the flag and returns FALSE (bug-compatible).
    pub fn un_auto_subclass(&mut self) -> bool {
        self.auto_subclass = false;
        false
    }

    /// `Ctl3dUnregister`. Clears the flag and returns TRUE. `hinst` is ignored.
    pub fn unregister(&mut self, _hinst: usize) -> bool {
        self.auto_subclass = false;
        true
    }

    /// `Ctl3dIsAutoSubclass`.
    pub fn is_auto_subclass(&self) -> bool {
        self.auto_subclass
    }
}

/// `Ctl3dGetVer`: `MAKEWORD(31, 2)`, so the low byte is 31 and the high byte is 2.
pub fn get_ver() -> u16 {
    u16::from_le_bytes([31, 2])
}

mod exports;
mod fixed;
mod stub;
mod window_proc;

pub use exports::{export, Export, ExportKind, EXPORTS};

pub use fixed::{
    ctl3d_color_change, ctl3d_ctl_color, ctl3d_ctl_color_ex, ctl3d_dlg_frame_paint, ctl3d_enabled,
    ctl3d_register, ctl3d_subclass_ctl, ctl3d_subclass_ctl_ex, ctl3d_subclass_dlg,
    ctl3d_subclass_dlg_ex, ctl3d_unsubclass_ctl, ctl3d_win_ini_change,
};
pub use stub::{
    ctl3d_set_style, wine_spec_unimplemented_stub, StubException, EXCEPTION_NONCONTINUABLE,
    EXCEPTION_WINE_STUB,
};
pub use window_proc::{
    btn_wnd_proc3d, combo_wnd_proc3d, ctl3d_dlg_proc, edit_wnd_proc3d, list_wnd_proc3d,
    static_wnd_proc3d,
};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;

#[cfg(test)]
mod source_checks;
