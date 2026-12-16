//! Built-resource test vectors for the msimsg reboot prompt.
//!
//! Reference: Wine 11.22, pin `9f8c4ae4d35c7ff4153267aba9618c026f5f5583`.
//! The build rule in `tools/makedep.c:3193` invokes `wrc -u`. Compiling the verbatim
//! `dlls/msimsg/msimsg.rc` with installed wrc 11.22 and that flag yields the 268-byte
//! UTF-16LE vector below. Static inspection of both installed i386 and x86_64 DLLs
//! finds exactly one resource, type/name/language 10/1703/0409, with identical bytes
//! (SHA-256 `738e4c0624fb3124c9fbc94e411ed2fe43011fa0314b321b190861763453cd53`).
//! The former 134-byte ANSI vector came from compiling without the build's `-u` flag;
//! it is not the DLL's payload. These checks do not launch Wine or validate loader APIs.

use super::*;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn oracle_reboot_prompt_rows() {
    let entry = reboot_prompt_resource();

    // row 01 type_id = 10
    assert_eq!(entry.type_id, 10);
    assert_eq!(RT_RCDATA, 10);

    // row 02 name_id = 1703
    assert_eq!(entry.name_id, 1703);
    assert_eq!(REBOOT_PROMPT_ID, 1703);

    // row 03 lang_id = 0x0409
    assert_eq!(entry.lang_id, 0x0409);

    // row 04 LANG_ENGLISH = 0x09
    assert_eq!(LANG_ENGLISH, 0x09);

    // row 05 SUBLANG_DEFAULT = 0x01
    assert_eq!(SUBLANG_DEFAULT, 0x01);

    // row 06 MAKELANGID(LANG_ENGLISH, SUBLANG_DEFAULT) = 0x0409
    assert_eq!(make_lang_id(LANG_ENGLISH, SUBLANG_DEFAULT), 0x0409);

    // row 07 data_size = 268 bytes
    assert_eq!(entry.data.len(), 268);

    // row 08 text_len = 132 UTF-16 words (also 132 bytes in the ASCII source text)
    assert_eq!(REBOOT_PROMPT.encode_utf16().count(), 132);
    assert_eq!(REBOOT_PROMPT.len(), 132);

    // row 09 first explicit NUL word at byte offset 264
    assert_eq!(&entry.data[264..266], &[0, 0]);

    // row 10 second explicit NUL word at byte offset 266; no implicit third word
    assert_eq!(&entry.data[266..], &[0, 0]);

    // row 11 first eight text words, UTF-16LE without a BOM
    assert_eq!(hex(&entry.data[..16]), "59006f00750020006d00750073007400");

    // row 12 literal placeholder at text offset 67, resource byte offset 134
    assert_eq!(REBOOT_PROMPT.find("[2]"), Some(67));
    assert_eq!(&entry.data[134..140], &[0x5b, 0, 0x32, 0, 0x5d, 0]);

    // row 13 final text word = 0x002e
    assert_eq!(&entry.data[262..264], &[0x2e, 0]);

    // row 14 source text (not the encoded resource bytes)
    assert_eq!(
        REBOOT_PROMPT,
        "You must simulate a Windows reboot to complete the installation of [2]. Click Yes to do this now or No if you want to restart later."
    );

    // row 15 full built payload, including exactly two trailing NUL words
    assert_eq!(
        hex(&entry.data),
        concat!(
            "59006f00750020006d007500730074002000730069006d0075006c0061007400",
            "6500200061002000570069006e0064006f007700730020007200650062006f00",
            "6f007400200074006f00200063006f006d0070006c0065007400650020007400",
            "68006500200069006e007300740061006c006c006100740069006f006e002000",
            "6f00660020005b0032005d002e00200043006c00690063006b00200059006500",
            "7300200074006f00200064006f002000740068006900730020006e006f007700",
            "20006f00720020004e006f00200069006600200079006f007500200077006100",
            "6e007400200074006f002000720065007300740061007200740020006c006100",
            "7400650072002e0000000000",
        )
    );
}
