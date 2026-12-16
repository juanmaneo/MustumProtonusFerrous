/// `RT_RCDATA`, the type of the reboot prompt: `MAKEINTRESOURCE(10)` in `include/winuser.h`.
pub const RT_RCDATA: u16 = 10;

/// The name id of the reboot prompt in `msimsg.rc`: `1703 RCDATA`.
pub const REBOOT_PROMPT_ID: u16 = 1703;

/// `LANG_ENGLISH` from `include/winnt.rh`.
pub const LANG_ENGLISH: u16 = 0x09;

/// `SUBLANG_DEFAULT` from `include/winnt.rh`.
pub const SUBLANG_DEFAULT: u16 = 0x01;

/// `MAKELANGID(p, s)` from `include/winnt.h`. The C macro works in `WORD`, so bits shifted past
/// 16 are dropped and `primary` is not masked; `u16` arithmetic gives the same result.
pub const fn make_lang_id(primary: u16, sublang: u16) -> u16 {
    (sublang << 10) | primary
}

/// The language of the reboot prompt: `LANGUAGE LANG_ENGLISH, SUBLANG_DEFAULT` in `msimsg.rc`.
pub const REBOOT_PROMPT_LANG_ID: u16 = make_lang_id(LANG_ENGLISH, SUBLANG_DEFAULT);

/// The source text of the reboot prompt, without the two explicit `\0` escapes in
/// `msimsg.rc`. The `[2]` placeholder is kept as written. The built resource encodes this
/// text as UTF-16LE, not as the UTF-8 bytes of this Rust string.
pub const REBOOT_PROMPT: &str = "You must simulate a Windows reboot to complete the installation of [2]. Click Yes to do this now or No if you want to restart later.";

/// A resource as the resource compiler lays it out: its type and name ids, its language id, and
/// its data bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResourceEntry {
    pub type_id: u16,
    pub name_id: u16,
    pub lang_id: u16,
    pub data: Vec<u8>,
}

/// The built data of `1703 RCDATA { "...\0\0" }`. Wine's build passes `-u` to `wrc`,
/// converting the string to UTF-16LE, including the two explicit NUL words. There is no
/// BOM or implicit terminator: 132 text words plus two NUL words give 268 bytes.
pub fn reboot_prompt_rcdata() -> Vec<u8> {
    REBOOT_PROMPT
        .encode_utf16()
        .chain([0, 0])
        .flat_map(u16::to_le_bytes)
        .collect()
}

/// The `1703 RCDATA` entry that `msimsg.rc` defines.
pub fn reboot_prompt_resource() -> ResourceEntry {
    ResourceEntry {
        type_id: RT_RCDATA,
        name_id: REBOOT_PROMPT_ID,
        lang_id: REBOOT_PROMPT_LANG_ID,
        data: reboot_prompt_rcdata(),
    }
}
