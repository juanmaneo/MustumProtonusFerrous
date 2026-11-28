/// The 16 words passed to `WOWCallback16Ex` in Pascal-stack order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallbackWords(pub [u16; 16]);

impl core::ops::Deref for CallbackWords {
    type Target = [u16; 16];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

/// Returns the low and high words of a 32-bit value, in that order.
pub const fn split_words(value: u32) -> [u16; 2] {
    [value as u16, (value >> 16) as u16]
}

/// The arguments `WDML_InvokeCallback16` receives from the Win32 side.
///
/// `data1` is already the value passed on to the Win16 callback: for `XTYP_CONNECT` and
/// `XTYP_WILDCONNECT` the C wrapper first maps a converted conversation context and passes its
/// segmented address, and for every other type it passes the original value through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CallbackArgs {
    pub ty: u32,
    pub format: u32,
    pub conv: u32,
    pub hsz1: u32,
    pub hsz2: u32,
    pub data: u32,
    pub data1: u32,
    pub data2: u32,
}

/// Builds the callback stack payload in the exact order used by `WDML_InvokeCallback16`:
/// `data2`, `data1`, `data`, `hsz2`, `hsz1`, `conv`, `format`, `ty`, each split low word first.
pub fn callback_words(args: CallbackArgs) -> CallbackWords {
    let [ty_lo, ty_hi] = split_words(args.ty);
    let [format_lo, format_hi] = split_words(args.format);
    let [conv_lo, conv_hi] = split_words(args.conv);
    let [hsz1_lo, hsz1_hi] = split_words(args.hsz1);
    let [hsz2_lo, hsz2_hi] = split_words(args.hsz2);
    let [data_lo, data_hi] = split_words(args.data);
    let [data1_lo, data1_hi] = split_words(args.data1);
    let [data2_lo, data2_hi] = split_words(args.data2);
    CallbackWords([
        data2_lo, data2_hi, data1_lo, data1_hi, data_lo, data_hi, hsz2_lo, hsz2_hi, hsz1_lo,
        hsz1_hi, conv_lo, conv_hi, format_lo, format_hi, ty_lo, ty_hi,
    ])
}
