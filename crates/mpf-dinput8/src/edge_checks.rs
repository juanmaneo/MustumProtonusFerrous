//! Edge checks for DirectInput 8 output, aggregation, and class-factory ordering.

use super::*;
use std::cell::Cell;

pub(super) struct DirectCreateScenario {
    pub(super) allocation_error: Option<Hresult>,
    pub(super) query_result: Hresult,
    pub(super) query_output: Option<&'static str>,
    pub(super) initialize_result: Option<Hresult>,
    pub(super) allocations: Cell<usize>,
    pub(super) queries: Cell<usize>,
    pub(super) initializations: Cell<usize>,
    pub(super) releases: Cell<usize>,
}

impl DirectCreateScenario {
    pub(super) fn successful() -> Self {
        Self {
            allocation_error: None,
            query_result: S_OK,
            query_output: Some("interface"),
            initialize_result: None,
            allocations: Cell::new(0),
            queries: Cell::new(0),
            initializations: Cell::new(0),
            releases: Cell::new(0),
        }
    }
}

pub(super) fn direct_input8_create_with_scenario(
    hinstance_present: bool,
    version: u32,
    iid: &Guid,
    out: Option<&mut Option<&'static str>>,
    outer_unknown: bool,
    scenario: &DirectCreateScenario,
) -> Hresult {
    direct_input8_create(
        hinstance_present,
        version,
        iid,
        out,
        outer_unknown,
        || {
            scenario.allocations.set(scenario.allocations.get() + 1);
            match scenario.allocation_error {
                Some(hr) => Err(hr),
                None => Ok(scenario),
            }
        },
        |_, _, out| {
            scenario.queries.set(scenario.queries.get() + 1);
            *out = scenario.query_output;
            scenario.query_result
        },
        |_, has_instance, version| {
            scenario
                .initializations
                .set(scenario.initializations.get() + 1);
            scenario
                .initialize_result
                .unwrap_or_else(|| direct_input8_initialize_result(has_instance, version))
        },
        |_| scenario.releases.set(scenario.releases.get() + 1),
    )
}

pub(super) struct FactoryCreateScenario {
    pub(super) allocation_error: Option<Hresult>,
    pub(super) query_result: Hresult,
    pub(super) query_output: Option<&'static str>,
    pub(super) allocations: Cell<usize>,
    pub(super) queries: Cell<usize>,
    pub(super) releases: Cell<usize>,
}

impl FactoryCreateScenario {
    fn successful() -> Self {
        Self {
            allocation_error: None,
            query_result: S_OK,
            query_output: Some("interface"),
            allocations: Cell::new(0),
            queries: Cell::new(0),
            releases: Cell::new(0),
        }
    }
}

fn class_factory_create_instance_with_scenario(
    outer_unknown: bool,
    out: Option<&mut Option<&'static str>>,
    scenario: &FactoryCreateScenario,
) -> Hresult {
    class_factory_create_instance(
        outer_unknown,
        out,
        || {
            scenario.allocations.set(scenario.allocations.get() + 1);
            match scenario.allocation_error {
                Some(hr) => Err(hr),
                None => Ok(scenario),
            }
        },
        |_, out| {
            scenario.queries.set(scenario.queries.get() + 1);
            *out = scenario.query_output;
            scenario.query_result
        },
        |_| scenario.releases.set(scenario.releases.get() + 1),
    )
}

fn guid_near_misses(guid: Guid) -> [Guid; 3] {
    let mut data2 = guid;
    data2.data2 = data2.data2.wrapping_add(1);
    let mut data3 = guid;
    data3.data3 = data3.data3.wrapping_add(1);
    let mut data4 = guid;
    data4.data4[0] ^= 1;
    [data2, data3, data4]
}

#[test]
fn create_aggregation_quirk_queries_then_releases_but_skips_initialize() {
    // Wine returns the successful QI code, clears ppv, and skips Initialize for a non-NULL outer.
    let scenario = DirectCreateScenario::successful();
    let mut out = None;
    let hr = direct_input8_create_with_scenario(
        true,
        DIRECTINPUT_VERSION,
        &IID_IDIRECT_INPUT8_W,
        Some(&mut out),
        true,
        &scenario,
    );
    assert_eq!(hr, S_OK);
    assert!(out.is_none());
    assert_eq!(scenario.queries.get(), 1);
    assert_eq!(scenario.initializations.get(), 0);
    assert_eq!(scenario.releases.get(), 2);
}

#[test]
fn create_initialize_failure_clears_output_and_releases_internal_unknown() {
    let scenario = DirectCreateScenario::successful();
    let mut out = None;
    let hr = direct_input8_create_with_scenario(
        true,
        0x07ff,
        &IID_IDIRECT_INPUT8_A,
        Some(&mut out),
        false,
        &scenario,
    );
    assert_eq!(hr, DIERR_BETADIRECTINPUTVERSION);
    assert!(out.is_none());
    assert_eq!(scenario.initializations.get(), 1);
    assert_eq!(scenario.releases.get(), 2);
}

#[test]
fn create_allocation_failure_does_not_rewrite_the_out_parameter() {
    // The C entry point returns immediately when dinput_create fails, before QI or a ppv write.
    let scenario = DirectCreateScenario {
        allocation_error: Some(0x8007_000e),
        ..DirectCreateScenario::successful()
    };
    let mut out = Some("sentinel");
    let hr = direct_input8_create_with_scenario(
        true,
        DIRECTINPUT_VERSION,
        &IID_IDIRECT_INPUT8_A,
        Some(&mut out),
        false,
        &scenario,
    );
    assert_eq!(hr, 0x8007_000e);
    assert_eq!(out, Some("sentinel"));
    assert_eq!(scenario.queries.get(), 0);
    assert_eq!(scenario.releases.get(), 0);
}

#[test]
fn failed_query_interface_releases_unknown_and_skips_initialize() {
    let scenario = DirectCreateScenario {
        query_result: E_NOINTERFACE,
        query_output: None,
        ..DirectCreateScenario::successful()
    };
    let mut out = Some("sentinel");
    let hr = direct_input8_create_with_scenario(
        true,
        DIRECTINPUT_VERSION,
        &IID_IDIRECT_INPUT8_W,
        Some(&mut out),
        false,
        &scenario,
    );
    assert_eq!(hr, E_NOINTERFACE);
    assert!(out.is_none());
    assert_eq!(scenario.releases.get(), 1);
    assert_eq!(scenario.initializations.get(), 0);
}

#[test]
fn class_factory_create_instance_preserves_c_aggregation_and_lock_behavior() {
    let scenario = FactoryCreateScenario::successful();
    let mut out = Some("sentinel");
    let hr = class_factory_create_instance_with_scenario(true, Some(&mut out), &scenario);
    assert_eq!(hr, CLASS_E_NOAGGREGATION);
    assert_eq!(out, Some("sentinel"));
    assert_eq!(scenario.allocations.get(), 0);
    assert_eq!(scenario.releases.get(), 0);
    assert_eq!(class_factory_lock_server(true), S_OK);
    assert_eq!(class_factory_lock_server(false), S_OK);
}

#[test]
fn class_object_reports_null_output_and_checks_class_id_first() {
    assert_eq!(
        dll_get_class_object(&CLSID_DIRECT_INPUT8, &IID_ICLASS_FACTORY, None,),
        E_POINTER
    );
    assert_eq!(
        dll_get_class_object(&CLSID_DIRECT_INPUT_DEVICE, &IID_ICLASS_FACTORY, None),
        CLASS_E_CLASSNOTAVAILABLE
    );
}

#[test]
fn class_object_returns_the_factory_for_iunknown() {
    let mut out = None;
    assert_eq!(
        dll_get_class_object(&CLSID_DIRECT_INPUT8, &IID_IUNKNOWN, Some(&mut out)),
        S_OK
    );
    assert!(std::ptr::eq(
        out.expect("IUnknown should receive the factory"),
        &DIRECT_INPUT8_CLASS_FACTORY
    ));
}

#[test]
fn class_object_returns_the_factory_for_iclass_factory() {
    let mut out = None;
    assert_eq!(
        dll_get_class_object(&CLSID_DIRECT_INPUT8, &IID_ICLASS_FACTORY, Some(&mut out)),
        S_OK
    );
    assert!(std::ptr::eq(
        out.expect("IClassFactory should receive the factory"),
        &DIRECT_INPUT8_CLASS_FACTORY
    ));
}

#[test]
fn class_object_rejects_guid_near_misses_without_touching_class_output() {
    for clsid in guid_near_misses(CLSID_DIRECT_INPUT8) {
        let mut out = Some(&DIRECT_INPUT8_CLASS_FACTORY);
        assert_eq!(
            dll_get_class_object(&clsid, &IID_ICLASS_FACTORY, Some(&mut out)),
            CLASS_E_CLASSNOTAVAILABLE
        );
        assert!(std::ptr::eq(
            out.expect("unrecognized CLSID must not write ppv"),
            &DIRECT_INPUT8_CLASS_FACTORY
        ));
    }

    for iid in guid_near_misses(IID_IUNKNOWN)
        .into_iter()
        .chain(guid_near_misses(IID_ICLASS_FACTORY))
    {
        let mut out = Some(&DIRECT_INPUT8_CLASS_FACTORY);
        assert_eq!(
            dll_get_class_object(&CLSID_DIRECT_INPUT8, &iid, Some(&mut out)),
            E_NOINTERFACE
        );
        assert!(out.is_none(), "unsupported IID must clear ppv");
    }
}

#[test]
fn class_factory_value_traits_describe_the_factory_identity() {
    assert_eq!(ClassFactory, DIRECT_INPUT8_CLASS_FACTORY);
    assert_eq!(format!("{:?}", DIRECT_INPUT8_CLASS_FACTORY), "ClassFactory");
}

#[test]
fn class_factory_create_instance_queries_and_releases_on_success() {
    let scenario = FactoryCreateScenario::successful();
    let mut out = None;
    let hr = class_factory_create_instance_with_scenario(false, Some(&mut out), &scenario);
    assert_eq!(hr, S_OK);
    assert_eq!(out, Some("interface"));
    assert_eq!(scenario.allocations.get(), 1);
    assert_eq!(scenario.queries.get(), 1);
    assert_eq!(scenario.releases.get(), 1);
}

#[test]
fn class_factory_create_instance_releases_after_query_failure() {
    let mut scenario = FactoryCreateScenario::successful();
    scenario.query_result = E_NOINTERFACE;
    scenario.query_output = None;
    let mut out = Some("sentinel");
    let hr = class_factory_create_instance_with_scenario(false, Some(&mut out), &scenario);
    assert_eq!(hr, E_NOINTERFACE);
    assert!(out.is_none());
    assert_eq!(scenario.releases.get(), 1);
}

#[test]
fn class_factory_create_instance_releases_after_null_output_or_failed_allocation() {
    let scenario = FactoryCreateScenario::successful();
    let hr = class_factory_create_instance_with_scenario(
        false,
        None::<&mut Option<&'static str>>,
        &scenario,
    );
    assert_eq!(hr, E_POINTER);
    assert_eq!(scenario.releases.get(), 1);

    let failed_allocation = FactoryCreateScenario {
        allocation_error: Some(0x8007_000e),
        ..FactoryCreateScenario::successful()
    };
    let mut out = Some("sentinel");
    let hr = class_factory_create_instance_with_scenario(false, Some(&mut out), &failed_allocation);
    assert_eq!(hr, 0x8007_000e);
    assert_eq!(out, Some("sentinel"));
    assert_eq!(failed_allocation.allocations.get(), 1);
    assert_eq!(failed_allocation.releases.get(), 0);
}

#[test]
fn supported_interface_predicate_rejects_guid_near_misses() {
    for iid in [IID_IDIRECT_INPUT8_A, IID_IDIRECT_INPUT8_W, IID_IUNKNOWN]
        .into_iter()
        .flat_map(guid_near_misses)
    {
        assert!(!is_supported_interface(&iid));
    }
}

#[test]
fn direct_input_create_rejects_unsupported_iid_and_clears_output() {
    let unsupported_iid = Guid {
        data1: 0,
        data2: 0,
        data3: 0,
        data4: [0; 8],
    };
    let scenario = DirectCreateScenario::successful();
    let mut out = Some("sentinel");
    let hr = direct_input8_create_with_scenario(
        true,
        DIRECTINPUT_VERSION,
        &unsupported_iid,
        Some(&mut out),
        false,
        &scenario,
    );
    assert_eq!(hr, DIERR_NOINTERFACE);
    assert!(out.is_none());
    assert_eq!(scenario.allocations.get(), 0);
}

#[test]
fn direct_input_create_initialization_rejects_a_missing_instance() {
    let scenario = DirectCreateScenario::successful();
    let mut out = None;
    let hr = direct_input8_create_with_scenario(
        false,
        DIRECTINPUT_VERSION,
        &IID_IDIRECT_INPUT8_A,
        Some(&mut out),
        false,
        &scenario,
    );
    assert_eq!(hr, DIERR_INVALIDPARAM);
    assert!(out.is_none());
    assert_eq!(scenario.releases.get(), 2);
}

#[test]
fn direct_input_create_keeps_successful_nonzero_com_results() {
    let scenario = DirectCreateScenario {
        query_result: 1,
        initialize_result: Some(1),
        ..DirectCreateScenario::successful()
    };
    let mut out = None;
    let hr = direct_input8_create_with_scenario(
        true,
        DIRECTINPUT_VERSION,
        &IID_IUNKNOWN,
        Some(&mut out),
        false,
        &scenario,
    );
    assert_eq!(hr, S_OK);
    assert_eq!(out, Some("interface"));
    assert_eq!(scenario.initializations.get(), 1);
}

#[test]
fn guid_has_windows_layout() {
    assert_eq!(std::mem::size_of::<Guid>(), 16);
    assert_eq!(std::mem::align_of::<Guid>(), 4);
}
