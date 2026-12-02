//! Public-API equivalents of Wine's dlls/atl/tests/module.c, plus callback ordering.

use crate::{atl_version, Error, Module, ObjectMain};
use std::cell::RefCell;

#[cfg(target_pointer_width = "64")]
const V1_SIZE: u32 = 176;
#[cfg(target_pointer_width = "64")]
const FULL_SIZE: u32 = 240;
#[cfg(target_pointer_width = "32")]
const V1_SIZE: u32 = 100;
#[cfg(target_pointer_width = "32")]
const FULL_SIZE: u32 = 132;

thread_local! {
    static EVENTS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

fn term_event(value: usize) {
    EVENTS.with(|events| events.borrow_mut().push(value));
}

fn first_main(starting: bool) {
    assert!(starting);
    term_event(1);
}

fn second_main(starting: bool) {
    assert!(starting);
    term_event(2);
}

fn take_events() -> Vec<usize> {
    EVENTS.with(|events| std::mem::take(&mut *events.borrow_mut()))
}

#[test]
fn struct_sizes_match_wines_test_struct_size() {
    for size in 0..512 {
        let accepted = size == V1_SIZE
            || size == FULL_SIZE
            || (cfg!(target_pointer_width = "64") && size == FULL_SIZE + 8);
        let result = Module::init(size, &[]);
        assert_eq!(result.is_ok(), accepted, "size {size}");
        if let Err(error) = result {
            assert_eq!(error, Error::InvalidArg);
            assert_eq!(error.hresult(), 0x8007_0057);
        }
    }
}

#[test]
fn object_mains_run_in_order_only_for_new_structures() {
    let mains: &[Option<ObjectMain>] = &[Some(first_main), None, Some(second_main)];
    take_events();
    assert!(Module::init(0, mains).is_err());
    assert!(Module::init(V1_SIZE, mains).is_ok());
    assert!(take_events().is_empty());
    let mut module = Module::init(FULL_SIZE, mains).expect("full module");
    assert_eq!(take_events(), [1, 2]);
    module.term();
    assert!(
        take_events().is_empty(),
        "Wine does not call object mains with FALSE"
    );
    if cfg!(target_pointer_width = "64") {
        assert!(Module::init(FULL_SIZE + 8, mains).is_ok());
        assert_eq!(take_events(), [1, 2]);
    }
}

#[test]
fn term_callbacks_are_lifo_and_keep_pointer_width_values() {
    take_events();
    let mut module = Module::init(FULL_SIZE, &[]).expect("full module");
    module.add_term_func(term_event, 17);
    module.add_term_func(term_event, usize::MAX - 36);
    assert!(take_events().is_empty());
    module.term();
    assert_eq!(take_events(), [usize::MAX - 36, 17]);
    // Safe ownership replaces Wine's dangling term-list pointer after termination.
    module.term();
    assert!(take_events().is_empty());
    module.add_term_func(term_event, 23);
    module.term();
    assert_eq!(take_events(), [23]);
}

#[test]
fn old_modules_ignore_term_callbacks() {
    take_events();
    let mut module = Module::init(V1_SIZE, &[]).expect("old module");
    module.add_term_func(term_event, 23);
    module.term();
    assert!(take_events().is_empty());
}

#[test]
fn window_data_extracts_newest_record_for_the_requested_thread() {
    for size in [V1_SIZE, FULL_SIZE] {
        let mut module = Module::init(size, &[]).expect("module");
        assert_eq!(module.extract_create_wnd_data(7), None);
        module.add_create_wnd_data(7, 0xdead0001);
        module.add_create_wnd_data(9, 0xdead0002);
        module.add_create_wnd_data(7, 0xdead0003);
        assert_eq!(module.extract_create_wnd_data(42), None);
        assert_eq!(module.extract_create_wnd_data(7), Some(0xdead0003));
        assert_eq!(module.extract_create_wnd_data(7), Some(0xdead0001));
        assert_eq!(module.extract_create_wnd_data(7), None);
        assert_eq!(module.extract_create_wnd_data(9), Some(0xdead0002));
        assert_eq!(module.extract_create_wnd_data(9), None);
        module.add_create_wnd_data(0, 0);
        assert_eq!(module.extract_create_wnd_data(0), Some(0));
        assert_eq!(module.extract_create_wnd_data(0), None);
    }
}

#[test]
fn dropping_a_module_does_not_implicitly_call_term() {
    take_events();
    let mut module = Module::init(FULL_SIZE, &[]).expect("module");
    module.add_term_func(term_event, 42);
    drop(module);
    assert!(take_events().is_empty());
}

#[test]
fn version_is_atl_30_as_selected_by_wines_makefile() {
    assert_eq!(atl_version(), 0x0300);
}
