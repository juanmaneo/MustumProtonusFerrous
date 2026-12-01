//! Portable activation-class dispatch from Wine's `dlls/windows.ui.xaml/main.c`.
//!
//! Wine recognizes `Windows.UI.ColorHelper` and returns its `IActivationFactory`;
//! unknown class names produce `CLASS_E_CLASSNOTAVAILABLE`.
pub const MODULE: &str = "windows.ui.xaml.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 15;
pub const STUB_DECLARATIONS: usize = 12;
pub const BUILD_INPUTS: usize = 3;

pub const COLOR_HELPER_CLASS: &str = "Windows.UI.ColorHelper";

/// `HRESULT`, represented by its 32-bit bit pattern.
pub type Hresult = u32;

pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111;

/// The static activation factory exposed for `Windows.UI.ColorHelper`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationFactory {
    ColorHelper,
}

/// Maps a WinRT runtime class name to its activation factory.
///
/// `None` represents a NULL `HSTRING`. Wine's `wcscmp` comparison is
/// case-sensitive and stops at the first UTF-16 NUL. This models class dispatch,
/// not COM pointer ownership or the factory's `QueryInterface` implementation.
pub fn dll_get_activation_factory(class_id: Option<&[u16]>) -> Result<ActivationFactory, Hresult> {
    let class_name = class_id
        .unwrap_or_default()
        .iter()
        .copied()
        .take_while(|&unit| unit != 0);

    if class_name.eq(COLOR_HELPER_CLASS.encode_utf16()) {
        Ok(ActivationFactory::ColorHelper)
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class_id(name: &str) -> Vec<u16> {
        name.encode_utf16().collect()
    }

    #[test]
    fn maps_color_helper_to_its_static_activation_factory() {
        // Wine's dlls/windows.ui.xaml/tests/xaml.c requests this IActivationFactory.
        let id = class_id(COLOR_HELPER_CLASS);
        assert_eq!(
            dll_get_activation_factory(Some(&id)),
            Ok(ActivationFactory::ColorHelper)
        );
    }

    #[test]
    fn unknown_and_null_class_ids_are_not_available() {
        // Wine's DllGetActivationFactory returns CLASS_E_CLASSNOTAVAILABLE when unmatched.
        let unknown = class_id("Windows.UI.Xaml.UnknownClass");
        assert_eq!(
            dll_get_activation_factory(Some(&unknown)),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
        assert_eq!(
            dll_get_activation_factory(None),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
    }

    #[test]
    fn class_dispatch_matches_wcs_compare_boundaries() {
        let case_mismatch = class_id("windows.UI.ColorHelper");
        assert_eq!(
            dll_get_activation_factory(Some(&case_mismatch)),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );

        let nul_terminated = class_id("Windows.UI.ColorHelper\0ignored suffix");
        assert_eq!(
            dll_get_activation_factory(Some(&nul_terminated)),
            Ok(ActivationFactory::ColorHelper)
        );
    }

    #[test]
    fn reference_contract() {
        assert_eq!(MODULE, "windows.ui.xaml.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (15, 12, 3)
        );
    }
}
