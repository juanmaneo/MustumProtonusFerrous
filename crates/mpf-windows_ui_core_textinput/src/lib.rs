//! Safe, portable behavior of Wine's `dlls/windows.ui.core.textinput`.
//!
//! Ported:
//! - `main.c`: UTF-16 activation-class dispatch, factory/interface identification,
//!   current-view construction, empty occlusions, primary-view success results, dummy
//!   event tokens, and all remaining method-stub HRESULTs.
//! - `services.c`: manager construction, interface identification, `FullTrust`, and
//!   stub results (including the factory's successful but output-less activation).
//! - `vector.c`: mutable collections, identity-based lookup, immutable snapshots,
//!   bounds checks, bulk reads, and the iterator state machine.
//! - The constant `DllGetClassObject` result and `DllCanUnloadNow`'s `S_FALSE`
//!   supplied by `libs/winecrt0/dll_canunload.c` for the spec export.
//!
//! Skipped:
//! - COM ABI/vtables, reference-count plumbing and the atomic lifetime machinery in
//!   `weakref.c`; supported interface IDs are identified without creating COM pointers.
//! - Windows registration, HSTRING allocation, threading/apartment rules, and OS I/O.
//!   No real input UI, callbacks, language object or edit context is invented for stubs.
//! - Allocation-failure paths and C allocation-capacity policy.
//!
//! Divergences:
//! - Safe references/return values replace output pointers. `Result::Ok` means `S_OK`;
//!   errors carry the original HRESULT. Status-only stubs have no output value, just
//!   as their C bodies leave output pointers untouched. Ignored handlers are omitted.
//! - Collections use `Rc<T>` identity instead of `IInspectable *` identity; null
//!   elements cannot be inserted. Returned handles keep elements alive without COM.
//! - Invalid `InsertAt` indices return `E_BOUNDS` instead of C's unchecked `memmove`
//!   (undefined behavior). Rust allocation/length limits replace C's UINT32 overflow.
//! - `GetMany` returns a slice rather than writing a caller buffer; no unused output
//!   slots are touched. Snapshots retain element identity, not deep copies.
//! - Collection indices/sizes use `usize`; enum-taking stubs accept raw `i32` so
//!   unknown values still produce `E_NOTIMPL`, rather than added validation.
//!
//! Reference quirks retained: class names end at the first NUL; `GetMany` with a start
//! index at or past the size returns `E_BOUNDS` even for a zero-sized request (so an
//! exhausted iterator or empty collection always fails); iterator `GetMany` does not
//! advance; `RemoveAtEnd` on an empty vector succeeds; `add_*` event tokens are always
//! `0xdeadbeef`; `CoreTextServicesManagerStatics::activate_instance` returns `S_OK`
//! without producing an instance, while `CoreInputViewStatics`' returns `E_NOTIMPL`.

#![forbid(unsafe_code)]

pub mod com;
mod input_view;
mod services;
mod vector;

pub use com::*;
pub use input_view::{CoreInputView, CoreInputViewStatics};
pub use services::{CoreTextServicesManager, CoreTextServicesManagerStatics};
pub use vector::{Vector, VectorIids, VectorIterator, VectorView, OCCLUSION_IIDS};

pub const MODULE: &str = "windows.ui.core.textinput.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 5;

pub const CORE_INPUT_VIEW_CLASS: &str = "Windows.UI.ViewManagement.Core.CoreInputView";
pub const CORE_TEXT_SERVICES_MANAGER_CLASS: &str = "Windows.UI.Text.Core.CoreTextServicesManager";

/// All IInspectable metadata stubs except the manager's trust level return E_NOTIMPL.
/// Implementations also model interface identification, not COM pointer ownership.
pub trait Inspectable {
    fn query_interface(&self, iid: &Guid) -> Result<Interface, Hresult>;

    fn get_iids(&self) -> Hresult {
        E_NOTIMPL
    }

    fn get_runtime_class_name(&self) -> Hresult {
        E_NOTIMPL
    }

    fn get_trust_level(&self) -> Result<TrustLevel, Hresult> {
        Err(E_NOTIMPL)
    }
}

/// The two static activation factories recognized in `main.c`.
#[derive(Debug, PartialEq, Eq)]
pub enum ActivationFactory {
    CoreInputView(CoreInputViewStatics),
    CoreTextServicesManager(CoreTextServicesManagerStatics),
}

/// `DllGetActivationFactory`. An empty slice represents a NULL/empty HSTRING.
/// The comparison uses raw UTF-16 and stops at NUL, matching `wcscmp`.
pub fn dll_get_activation_factory(class_id: &[u16]) -> Result<ActivationFactory, Hresult> {
    let name = class_id.iter().copied().take_while(|&c| c != 0);
    if name.clone().eq(CORE_INPUT_VIEW_CLASS.encode_utf16()) {
        Ok(ActivationFactory::CoreInputView(CoreInputViewStatics))
    } else if name.eq(CORE_TEXT_SERVICES_MANAGER_CLASS.encode_utf16()) {
        Ok(ActivationFactory::CoreTextServicesManager(
            CoreTextServicesManagerStatics,
        ))
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// `main.c::DllGetClassObject` ignores both GUIDs and leaves its output untouched.
pub fn dll_get_class_object() -> Hresult {
    CLASS_E_CLASSNOTAVAILABLE
}

/// Default `libs/winecrt0/dll_canunload.c` implementation linked for the spec export.
pub fn dll_can_unload_now() -> Hresult {
    S_FALSE
}

#[cfg(test)]
mod edge_checks;
