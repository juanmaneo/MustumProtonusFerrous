//! Portable activation behavior from Wine's
//! `dlls/windows.system.profile.systemmanufacturers/main.c`.
//!
//! The SMBIOS serial-number getter is deliberately not modeled: Wine retrieves it through WMI,
//! making its result dependent on the host's firmware and WMI configuration.
pub const MODULE: &str = "windows.system.profile.systemmanufacturers.dll";
pub const IMPORTS: &str = "combase oleaut32";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 2;

/// Runtime class handled by Wine's `DllGetActivationFactory`.
pub const RUNTIME_CLASS_SMBIOS_INFORMATION: &str =
    "Windows.System.Profile.SystemManufacturers.SmbiosInformation";

/// `HRESULT`, represented by its 32-bit bit pattern.
pub type HResult = u32;

pub const S_OK: HResult = 0;
pub const E_NOINTERFACE: HResult = 0x8000_4002;
pub const CLASS_E_CLASSNOTAVAILABLE: HResult = 0x8004_0111;

/// A COM interface identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

pub const IID_IUNKNOWN: Guid = Guid::new(0, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
pub const IID_IINSPECTABLE: Guid = Guid::new(
    0xaf86e2e0,
    0xb12d,
    0x4c6a,
    [0x9c, 0x5a, 0xd7, 0xaa, 0x65, 0x10, 0x1e, 0x90],
);
pub const IID_IAGILE_OBJECT: Guid = Guid::new(
    0x94ea2b94,
    0xe9cc,
    0x49e0,
    [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90],
);
pub const IID_IACTIVATION_FACTORY: Guid = Guid::new(0x35, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
/// From `include/windows.system.profile.systemmanufacturers.idl`.
pub const IID_ISMBIOS_INFORMATION_STATICS: Guid = Guid::new(
    0x080cca7c,
    0x637c,
    0x48c4,
    [0xb7, 0x28, 0xf9, 0x27, 0x38, 0x12, 0xdb, 0x8e],
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FactoryInterface {
    ActivationFactory,
    SmbiosInformationStatics,
}

/// The process-wide factory object returned by Wine for the SMBIOS information class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmbiosFactory;

impl SmbiosFactory {
    /// Mirrors `factory_QueryInterface` in Wine's `main.c`.
    pub fn query_interface(&self, iid: &Guid) -> Result<FactoryInterface, HResult> {
        if *iid == IID_IUNKNOWN
            || *iid == IID_IINSPECTABLE
            || *iid == IID_IAGILE_OBJECT
            || *iid == IID_IACTIVATION_FACTORY
        {
            Ok(FactoryInterface::ActivationFactory)
        } else if *iid == IID_ISMBIOS_INFORMATION_STATICS {
            Ok(FactoryInterface::SmbiosInformationStatics)
        } else {
            Err(E_NOINTERFACE)
        }
    }
}

/// Looks up a WinRT activation factory using Wine's exact class-name comparison.
///
/// Wine calls `wcscmp` on the raw HSTRING buffer, so matching is case-sensitive and text after
/// the first embedded NUL is ignored.
pub fn dll_get_activation_factory(class_name: &str) -> Result<SmbiosFactory, HResult> {
    if class_name.split('\0').next().unwrap_or_default() == RUNTIME_CLASS_SMBIOS_INFORMATION {
        Ok(SmbiosFactory)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.system.profile.systemmanufacturers.dll");
        assert_eq!(IMPORTS, "combase oleaut32");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 2)
        );
    }
}
