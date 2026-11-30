//! `DirectInput8Create` and `IDirectInput8::Initialize` control flow from
//! `dlls/dinput/dinput.c`, compiled into `dinput8.dll` by `dlls/dinput8/Makefile.in`.

use crate::guid::{Guid, IID_IDIRECT_INPUT8_A, IID_IDIRECT_INPUT8_W, IID_IUNKNOWN};
use crate::hresult::{
    Hresult, DIERR_BETADIRECTINPUTVERSION, DIERR_INVALIDPARAM, DIERR_NOINTERFACE,
    DIERR_NOTINITIALIZED, DIERR_OLDDIRECTINPUTVERSION, E_POINTER, S_OK,
};

/// The `DIRECTINPUT_VERSION` used to build Wine's `dinput8.dll`.
pub const DIRECTINPUT_VERSION: u32 = 0x0800;

/// The status returned by `IDirectInput8::Initialize` for the supplied ABI inputs.
///
/// The `hinstance_present` boolean represents the non-NULL check on `HINSTANCE`; no host
/// handle state is otherwise consulted by this validation path.
pub fn direct_input8_initialize_result(hinstance_present: bool, version: u32) -> Hresult {
    if !hinstance_present {
        DIERR_INVALIDPARAM
    } else if version == 0 {
        DIERR_NOTINITIALIZED
    } else if version < DIRECTINPUT_VERSION {
        DIERR_BETADIRECTINPUTVERSION
    } else if version > DIRECTINPUT_VERSION {
        DIERR_OLDDIRECTINPUTVERSION
    } else {
        S_OK
    }
}

/// Models `DirectInput8Create` without constructing a COM object or making an OS call.
///
/// `create` allocates the internal `IUnknown`, `query_interface` represents its QI call and
/// fills the caller's output, `initialize` represents `IDirectInput8::Initialize`, and
/// `release` accounts for the internal reference releases in the C entry point. Output behavior
/// deliberately follows the C ordering: a NULL output is rejected first; unsupported IIDs clear
/// the output; allocation failure leaves it untouched; and failed QI/Initialize behavior is
/// determined by the corresponding COM call (Initialize failure is explicitly cleared). The C
/// path drops the temporary unknown once after QI and a second time on aggregation or failed
/// Initialize; the output reference keeps the object alive between those calls.
// Keep the five ABI inputs alongside the four injected COM operations for transparent call ordering.
#[allow(clippy::too_many_arguments)]
pub fn direct_input8_create<T, U>(
    hinstance_present: bool,
    version: u32,
    iid: &Guid,
    out: Option<&mut Option<T>>,
    outer_unknown: bool,
    create: impl FnOnce() -> Result<U, Hresult>,
    query_interface: impl FnOnce(&U, &Guid, &mut Option<T>) -> Hresult,
    initialize: impl FnOnce(&U, bool, u32) -> Hresult,
    mut release: impl FnMut(&U),
) -> Hresult {
    let Some(out) = out else {
        return E_POINTER;
    };

    if !is_supported_interface(iid) {
        *out = None;
        return DIERR_NOINTERFACE;
    }

    let unknown = match create() {
        Ok(unknown) => unknown,
        Err(hr) => return hr,
    };

    let hr = query_interface(&unknown, iid, out);
    release(&unknown);
    if (hr as i32) < 0 {
        return hr;
    }

    // Wine evaluates `outer || FAILED(Initialize(...))`. A non-NULL outer therefore returns
    // the successful QI HRESULT and clears the QI output without calling Initialize.
    if outer_unknown {
        release(&unknown);
        *out = None;
        return hr;
    }

    let hr = initialize(&unknown, hinstance_present, version);
    if (hr as i32) < 0 {
        release(&unknown);
        *out = None;
        return hr;
    }

    S_OK
}

/// Whether DirectInput8Create admits this IID before allocating an object.
pub fn is_supported_interface(iid: &Guid) -> bool {
    *iid == IID_IDIRECT_INPUT8_A || *iid == IID_IDIRECT_INPUT8_W || *iid == IID_IUNKNOWN
}
