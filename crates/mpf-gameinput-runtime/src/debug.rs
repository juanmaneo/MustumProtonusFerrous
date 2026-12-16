use core::arch::global_asm;
use core::ffi::c_void;

#[cfg(target_arch = "x86_64")]
global_asm!(include_str!("debug_x86_64.S"));
#[cfg(target_arch = "x86")]
global_asm!(include_str!("debug_x86.S"));

#[repr(C)]
pub struct GuidValues {
    d1: u32,
    d2: u32,
    d3: u32,
    bytes: [u32; 8],
}

struct Buffer<const N: usize> {
    bytes: *mut u8,
    len: usize,
}

impl<const N: usize> Buffer<N> {
    // Write directly into the assembly caller's private buffer. Volatile byte
    // stores keep initialization and formatting from becoming CRT calls.
    unsafe fn new(out: *mut [u8; N]) -> Self {
        let bytes = out.cast::<u8>();
        for index in 0..N {
            unsafe { bytes.add(index).write_volatile(0) };
        }
        Self { bytes, len: 0 }
    }
    fn text(&mut self, text: &[u8]) {
        for &byte in text {
            if self.len == N - 1 {
                break;
            }
            unsafe { self.bytes.add(self.len).write_volatile(byte) };
            self.len += 1;
        }
    }
    fn hex(&mut self, value: u32, digits: usize, upper: bool) {
        let chars = if upper {
            b"0123456789ABCDEF"
        } else {
            b"0123456789abcdef"
        };
        for i in (0..digits).rev() {
            let index = ((value >> (i * 4)) & 15) as usize;
            let digit = unsafe { *chars.as_ptr().add(index) };
            self.text(&[digit]);
        }
    }
    fn pointer(&mut self, value: usize) {
        #[cfg(target_arch = "x86_64")]
        self.hex((value >> 32) as u32, 8, true);
        self.hex(value as u32, 8, true);
    }
    unsafe fn cstr(&mut self, mut value: *const u8) {
        loop {
            let byte = unsafe { *value };
            if byte == 0 {
                break;
            }
            self.text(&[byte]);
            value = unsafe { value.add(1) };
        }
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpf_ginput_format_guid(
    id: *const c_void,
    values: *const GuidValues,
    out: *mut [u8; 64],
) {
    let mut buffer = unsafe { Buffer::<64>::new(out) };
    if id.is_null() {
        buffer.text(b"(null)");
    } else if (id as usize) >> 16 == 0 {
        buffer.text(b"<guid-0x");
        buffer.hex(id as usize as u32, 4, false);
        buffer.text(b">");
    } else {
        let values = unsafe { &*values };
        buffer.text(b"{");
        buffer.hex(values.d1, 8, false);
        buffer.text(b"-");
        buffer.hex(values.d2, 4, false);
        buffer.text(b"-");
        buffer.hex(values.d3, 4, false);
        buffer.text(b"-");
        for (index, byte) in values.bytes.iter().copied().enumerate() {
            if index == 2 {
                buffer.text(b"-");
            }
            buffer.hex(byte, 2, false);
        }
        buffer.text(b"}");
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpf_ginput_format_create(out_value: usize, out: *mut [u8; 64]) {
    let mut buffer = unsafe { Buffer::<64>::new(out) };
    buffer.text(b"out ");
    buffer.pointer(out_value);
    buffer.text(b", stub!\n");
}

#[unsafe(no_mangle)]
pub unsafe extern "C" fn mpf_ginput_format_class(
    clsid: *const u8,
    riid: *const u8,
    out_value: usize,
    out: *mut [u8; 256],
) {
    let mut buffer = unsafe { Buffer::<256>::new(out) };
    buffer.text(b"clsid ");
    unsafe { buffer.cstr(clsid) };
    buffer.text(b", riid ");
    unsafe { buffer.cstr(riid) };
    buffer.text(b", out ");
    buffer.pointer(out_value);
    buffer.text(b" stub!\n");
}
