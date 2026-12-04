//! Source-derived checks for Wine's deterministic state and status behavior.

use crate::{
    dll_main, notify_map_view_of_section, update_processor_information, SystemCpuInformation,
    DLL_PROCESS_ATTACH, PROCESSOR_ARCHITECTURE_AMD64, STATUS_SUCCESS,
};

#[test]
fn processor_information_sets_identity_and_preserves_other_fields() {
    let mut info = SystemCpuInformation {
        processor_architecture: 0,
        processor_level: 0,
        processor_revision: 0,
        maximum_processors: 8,
        processor_feature_bits: 0x1234_5678,
    };

    update_processor_information(&mut info);

    assert_eq!(info.processor_architecture, PROCESSOR_ARCHITECTURE_AMD64);
    assert_eq!(info.processor_level, 21);
    assert_eq!(info.processor_revision, 1);
    assert_eq!(info.maximum_processors, 8);
    assert_eq!(info.processor_feature_bits, 0x1234_5678);
}

#[test]
fn dll_main_invokes_disable_callouts_only_on_process_attach() {
    let mut attached_instance = None;
    assert!(dll_main(0x1234, DLL_PROCESS_ATTACH, |instance| {
        attached_instance = Some(instance);
    }));
    assert_eq!(attached_instance, Some(0x1234));

    let mut callback_called = false;
    assert!(dll_main(0x5678, 0, |_| callback_called = true));
    assert!(!callback_called);
}

#[test]
fn map_view_notification_returns_success_without_using_arguments() {
    assert_eq!(
        notify_map_view_of_section(
            usize::MAX,
            usize::MAX,
            usize::MAX,
            usize::MAX,
            u32::MAX,
            u32::MAX,
        ),
        STATUS_SUCCESS
    );
}
