//! Seeds from Wine's `dlls/atl/tests/module.c`: `test_StructSize`, `test_winmodule` and
//! `test_term`.

use std::sync::atomic::{AtomicUsize, Ordering};

use mpf_atl::{Error, Module};

#[test]
fn init_accepts_only_known_structure_sizes() {
    for size in 0..512u32 {
        let known = size == Module::V1_SIZE
            || size == Module::SIZE
            || (cfg!(target_pointer_width = "64") && size == Module::SIZE + 8);
        let result = Module::init(size, &[]);
        if known {
            assert!(
                result.is_ok(),
                "AtlModuleInit with cbSize {size} should succeed"
            );
        } else {
            assert_eq!(
                result.err(),
                Some(Error::InvalidArg),
                "AtlModuleInit with cbSize {size} should fail with E_INVALIDARG"
            );
        }
    }
}

#[test]
fn create_wnd_data_extracts_newest_record_of_the_calling_thread() {
    let mut module = Module::init(Module::SIZE, &[]).expect("AtlModuleInit with sizeof succeeds");
    const CALLER: u32 = 1;
    const OTHER: u32 = 2;
    module.add_create_wnd_data(CALLER, 0xdead_0001);
    module.add_create_wnd_data(OTHER, 0xdead_0002);
    module.add_create_wnd_data(CALLER, 0xdead_0003);

    assert_eq!(
        module.extract_create_wnd_data(CALLER),
        Some(0xdead_0003),
        "the newest record of the thread should be extracted first"
    );
    assert_eq!(
        module.extract_create_wnd_data(CALLER),
        Some(0xdead_0001),
        "the older record of the same thread should follow"
    );
    assert_eq!(
        module.extract_create_wnd_data(CALLER),
        None,
        "no record should remain for the thread"
    );
    assert_eq!(
        module.extract_create_wnd_data(OTHER),
        Some(0xdead_0002),
        "another thread's record should be preserved"
    );
}

static TERM_CALLS: AtomicUsize = AtomicUsize::new(0);

fn record_term(argument: usize) {
    TERM_CALLS.store(argument, Ordering::SeqCst);
}

#[test]
fn term_calls_callbacks_with_their_argument() {
    let mut module = Module::init(Module::SIZE, &[]).expect("AtlModuleInit with sizeof succeeds");
    let argument = usize::MAX - 36;
    module.add_term_func(record_term, argument);
    module.term();
    assert_eq!(
        TERM_CALLS.load(Ordering::SeqCst),
        argument,
        "AtlModuleTerm should call the registered callback with its argument"
    );
}

static V1_TERM_CALLS: AtomicUsize = AtomicUsize::new(0);

fn record_v1_term(argument: usize) {
    V1_TERM_CALLS.store(argument, Ordering::SeqCst);
}

#[test]
fn v1_module_ignores_term_callbacks() {
    let mut module =
        Module::init(Module::V1_SIZE, &[]).expect("AtlModuleInit with V1 size succeeds");
    module.add_term_func(record_v1_term, 0x23);
    module.term();
    assert_eq!(
        V1_TERM_CALLS.load(Ordering::SeqCst),
        0,
        "a V1 module should not store or call term callbacks"
    );
}
