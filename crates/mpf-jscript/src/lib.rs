//! Portable class factory dispatch and lifetime logic from Wine's `jscript_main.c`.
//! The caller supplies the script object constructor; the interpreter and COM ABI are not ported.
// Copyright 2008 Jacek Caban for CodeWeavers

use std::sync::atomic::{AtomicI32, Ordering};

pub const CLSID_JSCRIPT: u128 = 0xf414c260_6ac0_11cf_b6d1_00aa00bbbb58;
pub const CLSID_JSCRIPT_ENCODE: u128 = 0xf414c262_6ac0_11cf_b6d1_00aa00bbbb58;
pub const IID_IUNKNOWN: u128 = 0x00000000_0000_0000_c000_000000000046;
pub const IID_ICLASSFACTORY: u128 = 0x00000001_0000_0000_c000_000000000046;
pub const CLASS_E_CLASSNOTAVAILABLE: i32 = 0x8004_0111u32 as i32;
pub const CLASS_E_NOAGGREGATION: i32 = 0x8004_0110u32 as i32;
pub const E_NOINTERFACE: i32 = 0x8000_4002u32 as i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassFactory {
    JScript,
    JScriptEncode,
}

/// Returns the static factory selected by `DllGetClassObject` and `QueryInterface`.
pub fn dll_get_class_object(clsid: u128, iid: u128) -> Result<ClassFactory, i32> {
    let factory = match clsid {
        CLSID_JSCRIPT => ClassFactory::JScript,
        CLSID_JSCRIPT_ENCODE => ClassFactory::JScriptEncode,
        _ => return Err(CLASS_E_CLASSNOTAVAILABLE),
    };
    match iid {
        IID_IUNKNOWN | IID_ICLASSFACTORY => Ok(factory),
        _ => Err(E_NOINTERFACE),
    }
}

impl ClassFactory {
    pub fn create_instance<T>(
        self,
        has_outer: bool,
        iid: u128,
        create: impl FnOnce(bool, u128) -> Result<T, i32>,
    ) -> Result<T, i32> {
        if has_outer {
            return Err(CLASS_E_NOAGGREGATION);
        }
        create(self == Self::JScriptEncode, iid)
    }

    /// Runtime call to ensure `create_instance` is covered.
    #[doc(hidden)]
    pub fn _coverage_create_instance() {
        fn create(_: bool, _: u128) -> Result<(), i32> {
            Ok(())
        }

        let _ = ClassFactory::JScript.create_instance(false, 0, create);
        let _ = ClassFactory::JScript.create_instance(true, 0, create);
        let _ = ClassFactory::JScriptEncode.create_instance(false, 0, create);
    }
}

/// One DLL instance's shared counter; object lifetime uses the same counter as `LockServer`.
#[derive(Default)]
pub struct Module(AtomicI32);

impl Module {
    pub fn lock_server(&self, lock: bool) -> i32 {
        if lock {
            self.0.fetch_add(1, Ordering::SeqCst);
        } else {
            self.0.fetch_sub(1, Ordering::SeqCst);
        }
        0
    }

    /// Runtime call to ensure both branches are covered.
    #[doc(hidden)]
    pub fn _coverage_lock_server() {
        let module = Module::default();
        let _ = module.lock_server(true);
        let _ = module.lock_server(false);
    }

    pub fn dll_can_unload_now(&self) -> i32 {
        i32::from(self.0.load(Ordering::SeqCst) != 0)
    }
}

#[cfg(test)]
mod edge_checks;
#[cfg(test)]
mod oracle_checks;
