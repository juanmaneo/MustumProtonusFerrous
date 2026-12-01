//! Portable behavior from Wine's `dlls/windows.security.authentication.onlineid/main.c`.
//!
//! The activation-factory lookup is modeled without COM plumbing: its returned tags stand in
//! for Wine's singleton factory pointers.

pub const MODULE: &str = "windows.security.authentication.onlineid.dll";
pub const IMPORTS: &str = "combase";
pub const EXPORT_DECLARATIONS: usize = 3;
pub const STUB_DECLARATIONS: usize = 0;
pub const BUILD_INPUTS: usize = 4;

/// `Windows.Security.Authentication.OnlineId.OnlineIdSystemAuthenticator`.
pub const RUNTIME_CLASS_ONLINE_ID_SYSTEM_AUTHENTICATOR: &str =
    "Windows.Security.Authentication.OnlineId.OnlineIdSystemAuthenticator";
/// `Windows.Security.Authentication.OnlineId.OnlineIdServiceTicketRequest`.
pub const RUNTIME_CLASS_ONLINE_ID_SERVICE_TICKET_REQUEST: &str =
    "Windows.Security.Authentication.OnlineId.OnlineIdServiceTicketRequest";

/// `HRESULT`, represented as a signed 32-bit value.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111_u32 as i32;

/// Factory pointers selected by Wine's `DllGetActivationFactory`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationFactory {
    OnlineIdSystemAuthenticator,
    OnlineIdServiceTicketRequest,
}

/// Implements Wine's `DllGetActivationFactory` class-name dispatch.
///
/// The class name is compared as UTF-16, ordinally and case-sensitively, stopping at its first
/// NUL code unit like `wcscmp`. `None` models a NULL HSTRING. The output is cleared before
/// lookup, including when the class is unavailable.
pub fn dll_get_activation_factory(
    class_id: Option<&[u16]>,
    factory: &mut Option<ActivationFactory>,
) -> Hresult {
    *factory = None;
    let class_id = class_id.unwrap_or(&[]);
    let found = if wide_eq(class_id, RUNTIME_CLASS_ONLINE_ID_SYSTEM_AUTHENTICATOR) {
        Some(ActivationFactory::OnlineIdSystemAuthenticator)
    } else if wide_eq(class_id, RUNTIME_CLASS_ONLINE_ID_SERVICE_TICKET_REQUEST) {
        Some(ActivationFactory::OnlineIdServiceTicketRequest)
    } else {
        None
    };
    *factory = found;
    if found.is_some() {
        S_OK
    } else {
        CLASS_E_CLASSNOTAVAILABLE
    }
}

fn wide_eq(buffer: &[u16], expected: &str) -> bool {
    let end = buffer
        .iter()
        .position(|&unit| unit == 0)
        .unwrap_or(buffer.len());
    buffer[..end].iter().copied().eq(expected.encode_utf16())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().collect()
    }

    #[test]
    fn reference_build_contract() {
        assert_eq!(MODULE, "windows.security.authentication.onlineid.dll");
        assert_eq!(IMPORTS, "combase");
        assert_eq!(
            (EXPORT_DECLARATIONS, STUB_DECLARATIONS, BUILD_INPUTS),
            (3, 0, 4)
        );
    }

    #[test]
    fn activation_factory_maps_the_two_wine_runtime_classes() {
        // main.c dispatches these names; tests/onlineid.c requests an IActivationFactory
        // for each through RoGetActivationFactory.
        for (class_name, expected) in [
            (
                RUNTIME_CLASS_ONLINE_ID_SYSTEM_AUTHENTICATOR,
                ActivationFactory::OnlineIdSystemAuthenticator,
            ),
            (
                RUNTIME_CLASS_ONLINE_ID_SERVICE_TICKET_REQUEST,
                ActivationFactory::OnlineIdServiceTicketRequest,
            ),
        ] {
            let mut factory = None;
            assert_eq!(
                dll_get_activation_factory(Some(&wide(class_name)), &mut factory),
                S_OK,
                "{class_name}"
            );
            assert_eq!(factory, Some(expected), "{class_name}");
        }
    }

    #[test]
    fn activation_factory_rejects_other_names_and_clears_output() {
        for class_name in [
            "",
            "Windows.Security.Authentication.OnlineId",
            "windows.Security.Authentication.OnlineId.OnlineIdSystemAuthenticator",
            "Windows.Security.Authentication.OnlineId.OnlineIdServiceTicketRequest ",
        ] {
            let mut factory = Some(ActivationFactory::OnlineIdSystemAuthenticator);
            assert_eq!(
                dll_get_activation_factory(Some(&wide(class_name)), &mut factory),
                CLASS_E_CLASSNOTAVAILABLE,
                "{class_name:?}"
            );
            assert_eq!(factory, None, "{class_name:?}");
        }

        let mut factory = Some(ActivationFactory::OnlineIdServiceTicketRequest);
        assert_eq!(
            dll_get_activation_factory(None, &mut factory),
            CLASS_E_CLASSNOTAVAILABLE
        );
        assert_eq!(factory, None);
    }

    #[test]
    fn activation_factory_comparison_stops_at_nul_but_is_case_sensitive() {
        let mut terminated = wide(RUNTIME_CLASS_ONLINE_ID_SYSTEM_AUTHENTICATOR);
        terminated.extend(wide("\0ignored"));
        let mut factory = None;
        assert_eq!(
            dll_get_activation_factory(Some(&terminated), &mut factory),
            S_OK
        );
        assert_eq!(
            factory,
            Some(ActivationFactory::OnlineIdSystemAuthenticator)
        );

        assert_eq!(
            dll_get_activation_factory(
                Some(&wide(
                    "Windows.Security.Authentication.OnlineId.OnlineIdSystemAuthenticatorX"
                )),
                &mut factory,
            ),
            CLASS_E_CLASSNOTAVAILABLE
        );
        assert_eq!(factory, None);
    }
}
