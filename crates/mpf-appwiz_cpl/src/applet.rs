//! Value replies from `CPlApplet`, independent of window handles and the Win32 ABI.

const ICO_MAIN: i32 = 1;
const IDS_CPL_TITLE: i32 = 1;
const IDS_CPL_DESC: i32 = 2;

/// The fields populated by `CPL_INQUIRE`; this is not an ABI structure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CplInfo {
    pub id_icon: i32,
    pub id_name: i32,
    pub id_info: i32,
    pub data: isize,
}

/// `CPL_GETCOUNT`: Wine exposes a single applet.
pub fn cpl_getcount() -> i32 {
    1
}

/// `CPL_INQUIRE`: resource identifiers and applet data.
pub fn cpl_inquire() -> CplInfo {
    CplInfo {
        id_icon: ICO_MAIN,
        id_name: IDS_CPL_TITLE,
        id_info: IDS_CPL_DESC,
        data: 0,
    }
}
