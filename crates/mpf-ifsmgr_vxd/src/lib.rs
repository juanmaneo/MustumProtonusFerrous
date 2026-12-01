//! Portable data-handling subset of Wine's `dlls/ifsmgr.vxd/ifsmgr.c` and
//! `ifsmgr.vxd.spec` (Wine 11.22).
//!
//! `DeviceIoControl` handles control codes 100 and 101 by translating the
//! `win32apireq` register fields to/from an x86 context and invoking the
//! corresponding 16-bit interrupt. [`device_io_control`] models that behavior
//! with an injected interrupt handler. The OS-specific
//! `__wine_call_int_handler16` implementation, pointer/length validation,
//! logging, and actual Win32 ABI are not modeled.
//!
//! The source returns `FALSE` for codes 102, 103, and all other control codes;
//! this port represents that outcome as `None`.

/// `IFS_IOCTL_21` from `ifsmgr.c`.
pub const IFS_IOCTL_21: u32 = 100;
/// `IFS_IOCTL_2F` from `ifsmgr.c`.
pub const IFS_IOCTL_2F: u32 = 101;
/// `IFS_IOCTL_GET_RES`, explicitly not implemented by Wine.
pub const IFS_IOCTL_GET_RES: u32 = 102;
/// `IFS_IOCTL_GET_NETPRO_NAME_A`, explicitly not implemented by Wine.
pub const IFS_IOCTL_GET_NETPRO_NAME_A: u32 = 103;

/// The sole named export in `ifsmgr.vxd.spec`.
pub const EXPORTS: [&str; 1] = ["DeviceIoControl"];

/// The i386 `CONTEXT_INTEGER | CONTEXT_CONTROL` flags assigned by Wine.
pub const CONTEXT_INTEGER_CONTROL: u32 = 0x0001_0003;

/// `struct win32apireq` from `ifsmgr.c`.
///
/// Wine's VxD ABI uses 32-bit `unsigned long` fields. The structure's C layout
/// is therefore 36 bytes: eight 32-bit words followed by two 16-bit words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(C)]
pub struct Win32ApiRequest {
    pub proid: u32,
    pub eax: u32,
    pub ebx: u32,
    pub ecx: u32,
    pub edx: u32,
    pub esi: u32,
    pub edi: u32,
    pub ebp: u32,
    pub error: u16,
    pub pad: u16,
}

/// The context fields read or written by the two conversion helpers in
/// `ifsmgr.c`. Wine zeroes the full native `CONTEXT`; this portable view keeps
/// the flags and registers that the helpers expose to the interrupt handler.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InterruptContext {
    pub context_flags: u32,
    pub eax: u32,
    pub ebx: u32,
    pub ecx: u32,
    pub edx: u32,
    pub esi: u32,
    pub edi: u32,
    pub ebp: u32,
}

/// Converts `win32apireq` to the integer/control portion of a zeroed x86
/// `CONTEXT`, as `win32apieq_2_CONTEXT` does. The request's `proid`, `error`,
/// and `pad` fields are ignored by Wine.
#[must_use]
pub const fn request_to_context(request: &Win32ApiRequest) -> InterruptContext {
    InterruptContext {
        context_flags: CONTEXT_INTEGER_CONTROL,
        eax: request.eax,
        ebx: request.ebx,
        ecx: request.ecx,
        edx: request.edx,
        esi: request.esi,
        edi: request.edi,
        ebp: request.ebp,
    }
}

/// Converts the register portion of a context back to `win32apireq`, as
/// `CONTEXT_2_win32apieq` does. Wine zeroes the output structure, so `proid`,
/// `error`, and `pad` are zero in the result.
#[must_use]
pub const fn context_to_request(context: &InterruptContext) -> Win32ApiRequest {
    Win32ApiRequest {
        proid: 0,
        eax: context.eax,
        ebx: context.ebx,
        ecx: context.ecx,
        edx: context.edx,
        esi: context.esi,
        edi: context.edi,
        ebp: context.ebp,
        error: 0,
        pad: 0,
    }
}

/// Dispatches the two implemented `DeviceIoControl` codes through an interrupt
/// handler and writes the translated result to `output`. Returns `true` for
/// control codes 100/101 and `false` for unsupported codes. On failure, the
/// output request is left unchanged, matching the C switch's early returns.
///
/// The callback stands in for Wine's platform-specific
/// `__wine_call_int_handler16`; it receives interrupt `0x21` for
/// [`IFS_IOCTL_21`] or `0x2f` for [`IFS_IOCTL_2F`] and may mutate the context.
/// As in Wine, this models the switch/context behavior only—not native pointer
/// validity, buffer lengths, or the Win32 call ABI.
pub fn device_io_control_into(
    control_code: u32,
    input: &Win32ApiRequest,
    output: &mut Win32ApiRequest,
    interrupt_handler: impl FnOnce(u8, &mut InterruptContext),
) -> bool {
    let interrupt = match control_code {
        IFS_IOCTL_21 => 0x21,
        IFS_IOCTL_2F => 0x2f,
        _ => return false,
    };

    let mut context = request_to_context(input);
    interrupt_handler(interrupt, &mut context);
    *output = context_to_request(&context);
    true
}

/// Dispatches the two implemented `DeviceIoControl` codes and returns the
/// translated output request. `None` corresponds to Wine returning `FALSE`
/// for an unsupported code. Use [`device_io_control_into`] when the caller's
/// existing output value must be preserved on failure.
#[must_use]
pub fn device_io_control(
    control_code: u32,
    input: &Win32ApiRequest,
    interrupt_handler: impl FnOnce(u8, &mut InterruptContext),
) -> Option<Win32ApiRequest> {
    let mut output = Win32ApiRequest::default();
    device_io_control_into(control_code, input, &mut output, interrupt_handler).then_some(output)
}

#[cfg(test)]
mod source_checks;
