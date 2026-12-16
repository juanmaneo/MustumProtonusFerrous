//! Wine 11.22 include/wine/debug.h and libs/winecrt0/debug.c diagnostic path.
//! Requires Wine ntdll's __wine_dbg_header / __wine_dbg_output exports. Native
//! Windows fallback: disable diagnostics, not Wine's CRT stderr fallback.

// These messages need only MSVCRT %p (fixed-width uppercase, no 0x), %d, and
// Windows %lx (unpadded lowercase 32-bit hex), not GUID or string dereferences.
struct Buffer {
    bytes: [u8; 128],
    len: usize,
}

impl Buffer {
    fn new() -> Self {
        Self {
            bytes: [0; 128],
            len: 0,
        }
    }

    fn text(&mut self, text: &[u8]) {
        for &byte in text {
            if self.len >= self.bytes.len() - 1 {
                break;
            }
            self.bytes[self.len] = byte;
            self.len += 1;
        }
    }

    fn hex(&mut self, value: usize, digits: usize, upper: bool) {
        let chars = if upper {
            b"0123456789ABCDEF"
        } else {
            b"0123456789abcdef"
        };
        for i in (0..digits).rev() {
            self.text(&[chars[(value >> (i * 4)) & 15]]);
        }
    }

    fn pointer(&mut self, value: usize) {
        self.hex(value, core::mem::size_of::<usize>() * 2, true);
    }

    fn decimal(&mut self, value: i32) {
        let mut divisor = 1_000_000_000;
        let mut magnitude = value.unsigned_abs();
        let mut started = false;
        if value < 0 {
            self.text(b"-");
        }
        while divisor != 0 {
            let digit = magnitude / divisor;
            if digit != 0 || started || divisor == 1 {
                self.text(&[b'0' + digit as u8]);
                started = true;
            }
            magnitude %= divisor;
            divisor /= 10;
        }
    }
}

// All OS calls (including lazy resolution), faulting caller-pointer accesses,
// Wine backend calls, and LsaNtStatusToWinError run in standalone assembly, with no Rust frames
// active. Merely using C-unwind under panic=abort would insert abort landing
// pads on this toolchain. These Rust leaves never dereference caller pointers.
//
// kind: 0 = entry FIXME, 1 = free TRACE, 2 = converted open-failure TRACE.
// Safety: out is the assembly logger's private, writable 128-byte stack buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpf_dsrole_format_debug(
    kind: u32,
    a: usize,
    b: i32,
    c: usize,
    out: *mut [u8; 128],
) {
    let mut message = Buffer::new();
    match kind {
        0 => {
            message.text(b"(");
            message.pointer(a);
            message.text(b", ");
            message.decimal(b);
            message.text(b", ");
            message.pointer(c);
            message.text(b") stub\n");
        }
        1 => {
            message.text(b"(");
            message.pointer(a);
            message.text(b")\n");
        }
        _ => {
            message.text(b"LsaOpenPolicyFailed with NT status ");
            let error = a as u32;
            let digits = ((32 - error.leading_zeros()).max(1) as usize).div_ceil(4);
            message.hex(error as usize, digits, false);
            message.text(b"\n");
        }
    }
    // Keep formatting free of foreign calls on i686 too: an ordinary aggregate
    // copy can become out-of-line memcpy, surrounding another call with Rust.
    for index in 0..128 {
        unsafe {
            out.cast::<u8>()
                .add(index)
                .write_volatile(message.bytes[index])
        };
    }
}
