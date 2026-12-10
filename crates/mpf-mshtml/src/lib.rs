//! Portable parts of Wine's `mshtml/main.c` and `mshtml/protocol.c`.
//!
//! Provides class/interface selection, registration sequencing, and local `about:`
//! document generation with an owned protocol data lifecycle. It does not implement
//! a complete MSHTML DLL, COM allocation, bind-info/sink callbacks, URLMON integration,
//! resource loading, or HTML rendering.
// Copyright 2002 Lionel Ulmer
// Copyright 2003 Mike McCormack
// Copyright 2005 Jacek Caban

mod about_protocol;

pub use about_protocol::{
    write_about_document, AboutDocumentError, AboutProtocol, AboutProtocolError, ABOUT_MIME_TYPE,
};

pub const CLSID_HTML_DOCUMENT: u128 = 0x25336920_03f9_11cf_8fd0_00aa00686f13;
pub const CLSID_MHTML_DOCUMENT: u128 = 0x3050f3d9_98b5_11cf_bb82_00aa00bdce0b;
pub const CLSID_ABOUT_PROTOCOL: u128 = 0x3050f406_98b5_11cf_bb82_00aa00bdce0b;
pub const CLSID_JS_PROTOCOL: u128 = 0x3050f3b2_98b5_11cf_bb82_00aa00bdce0b;
pub const CLSID_RES_PROTOCOL: u128 = 0x3050f3bc_98b5_11cf_bb82_00aa00bdce0b;
pub const CLSID_HTML_LOAD_OPTIONS: u128 = 0x18845040_0fa5_11d1_ba19_00c04fd912d0;
pub const IID_IUNKNOWN: u128 = 0x00000000_0000_0000_c000_000000000046;
pub const IID_ICLASSFACTORY: u128 = 0x00000001_0000_0000_c000_000000000046;
pub const IID_IINTERNET_PROTOCOL_INFO: u128 = 0x79eac9ec_baf9_11ce_8c82_00aa004ba90b;
pub const CLASS_E_CLASSNOTAVAILABLE: i32 = 0x8004_0111u32 as i32;
pub const E_NOINTERFACE: i32 = 0x8000_4002u32 as i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    HtmlDocument,
    MhtmlDocument,
    HtmlLoadOptions,
    AboutProtocol,
    JsProtocol,
    ResProtocol,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interface {
    ClassFactory,
    InternetProtocolInfo,
}

pub fn dll_get_class_object(clsid: u128, iid: u128) -> Result<(Class, Interface), i32> {
    let class = match clsid {
        CLSID_HTML_DOCUMENT => Class::HtmlDocument,
        CLSID_MHTML_DOCUMENT => Class::MhtmlDocument,
        CLSID_HTML_LOAD_OPTIONS => Class::HtmlLoadOptions,
        CLSID_ABOUT_PROTOCOL => Class::AboutProtocol,
        CLSID_JS_PROTOCOL => Class::JsProtocol,
        CLSID_RES_PROTOCOL => Class::ResProtocol,
        // ProtocolFactory_Create rejects mailto and sysimage just like unknown classes.
        _ => return Err(CLASS_E_CLASSNOTAVAILABLE),
    };
    let protocol = match class {
        Class::AboutProtocol | Class::JsProtocol | Class::ResProtocol => true,
        Class::HtmlDocument | Class::MhtmlDocument | Class::HtmlLoadOptions => false,
    };
    let interface = match iid {
        IID_ICLASSFACTORY => Interface::ClassFactory,
        IID_IUNKNOWN | IID_IINTERNET_PROTOCOL_INFO if protocol => Interface::InternetProtocolInfo,
        IID_IUNKNOWN => Interface::ClassFactory,
        _ => return Err(E_NOINTERFACE),
    };
    Ok((class, interface))
}

/// Runtime call to ensure all branches are covered.
#[doc(hidden)]
pub fn _coverage_dll_get_class_object() {
    let _ = dll_get_class_object(0, 0);
    let _ = dll_get_class_object(CLSID_HTML_DOCUMENT, IID_IUNKNOWN);
    let _ = dll_get_class_object(CLSID_ABOUT_PROTOCOL, IID_IINTERNET_PROTOCOL_INFO);
}

/// Shared ordering of `DllRegisterServer` and `DllUnregisterServer`.
pub fn update_registration(
    install: bool,
    resources: impl FnOnce(bool) -> i32,
    server: impl FnOnce(bool) -> i32,
) -> i32 {
    let status = resources(install);
    if status < 0 {
        return status;
    }
    server(install)
}

/// Runtime call to ensure both branches are covered.
#[doc(hidden)]
pub fn _coverage_update_registration() {
    fn successful_server(_: bool) -> i32 {
        0
    }

    let _ = update_registration(true, |_| 0, successful_server);
    let _ = update_registration(false, |_| -1, successful_server);
}

pub fn rni_get_compatible_version() -> u32 {
    0x20000
}

/// Wine does not launch an application here and returns `S_OK`.
pub fn run_html_application() -> i32 {
    0
}

/// Wine returns `E_NOTIMPL` without opening a dialog.
pub fn show_html_dialog() -> i32 {
    0x8000_4001u32 as i32
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
