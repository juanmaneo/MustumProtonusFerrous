/// A Windows GUID, represented by its numeric fields rather than native memory layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// The IUnknown IID from Wine's `include/unknwn.idl`.
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0, 0, 0, 0, 0, 0, 0x46],
};

impl Guid {
    /// StringFromGUID2's uppercase, braced representation (without a trailing NUL).
    pub(crate) fn registry_string(self) -> String {
        let [a, b, c, d, e, f, g, h] = self.data4;
        format!(
            "{{{:08X}-{:04X}-{:04X}-{a:02X}{b:02X}-{c:02X}{d:02X}{e:02X}{f:02X}{g:02X}{h:02X}}}",
            self.data1, self.data2, self.data3
        )
    }
}
