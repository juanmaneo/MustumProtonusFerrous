use std::sync::{Arc, Mutex};

use mpf_windows_devices_enumeration::aqs::{parse_query, property_description, Value};
use mpf_windows_devices_enumeration::events::EventSource;
use mpf_windows_devices_enumeration::watcher::{
    DeviceInformationKind, DeviceObjectType, DeviceQuery, DeviceWatcher, QueryState,
    WatcherEventArgs, WatcherEventKind, WatcherStatus,
};
use mpf_windows_devices_enumeration::{E_ILLEGAL_METHOD_CALL, E_INVALIDARG, S_OK};

fn query(filter: &str, all_whitespace: bool) -> DeviceQuery {
    DeviceQuery {
        kind: DeviceInformationKind::DeviceInterface,
        object_type: DeviceObjectType::DeviceInterfaceDisplay,
        filter: filter.to_owned(),
        filters: Vec::new(),
        property_keys: Vec::new(),
        all_whitespace,
    }
}

#[test]
fn aqs_string_comparison_resolves_known_property_and_value() {
    let filters = parse_query("System.ItemNameDisplay:=\"abc\"")
        .expect("simple string comparison should compile");
    let desc = property_description("System.ItemNameDisplay").expect("property should exist");
    assert_eq!(filters.len(), 1);
    assert_eq!(filters[0].key, Some(desc.key));
    assert_eq!(filters[0].value, Value::String("abc".to_owned()));
}

#[test]
fn aqs_empty_query_compiles_to_no_filters() {
    assert_eq!(parse_query(""), Ok(Vec::new()));
}

#[test]
fn aqs_unknown_property_is_rejected_with_invalid_argument() {
    assert_eq!(
        parse_query("No.Such.Property:=1").map(|_| ()),
        Err(E_INVALIDARG),
        "an unknown property name must not compile"
    );
}

#[test]
fn aqs_unterminated_expression_is_rejected_with_invalid_argument() {
    assert_eq!(
        parse_query("System.ItemNameDisplay:").map(|_| ()),
        Err(E_INVALIDARG),
        "a comparison without a right-hand value must not compile"
    );
}

#[test]
fn event_source_notifies_handlers_in_registration_order_until_removed() {
    let log = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let mut source: EventSource<(), u8> = EventSource::default();
    assert!(source.is_empty());

    let first = Arc::clone(&log);
    let token = source.add(move |_, _| first.lock().expect("log lock").push("first"));
    let second = Arc::clone(&log);
    source.add(move |_, arg: &u8| {
        assert_eq!(*arg, 7, "handler should receive the notified argument");
        second.lock().expect("log lock").push("second");
    });
    assert_eq!(source.len(), 2);

    source.notify(&(), &7);
    assert_eq!(*log.lock().expect("log lock"), ["first", "second"]);

    assert_eq!(source.remove(token), S_OK);
    assert_eq!(source.remove(token), S_OK, "removing twice is not an error");
    source.notify(&(), &7);
    assert_eq!(
        *log.lock().expect("log lock"),
        ["first", "second", "second"],
        "a removed handler must not run again"
    );

    source.clear();
    assert!(source.is_empty());
}

#[test]
fn watcher_lifecycle_rejects_invalid_transitions_and_emits_events() {
    let seen = Arc::new(Mutex::new(Vec::<(WatcherEventKind, Option<String>)>::new()));
    let mut watcher = DeviceWatcher::new(query("", false));
    assert_eq!(watcher.status(), WatcherStatus::Created);
    assert_eq!(watcher.stop(), E_ILLEGAL_METHOD_CALL);

    let sink = Arc::clone(&seen);
    watcher.add_added(move |_: &DeviceWatcher, args: &WatcherEventArgs| {
        sink.lock()
            .expect("seen lock")
            .push((args.kind, args.device_id.clone()));
    });
    assert_eq!(watcher.added_handler_count(), 1);

    assert_eq!(watcher.start(), S_OK);
    assert_eq!(watcher.start(), E_ILLEGAL_METHOD_CALL);
    watcher.device_added("dev-1");
    assert_eq!(
        *seen.lock().expect("seen lock"),
        [(WatcherEventKind::Added, Some("dev-1".to_owned()))]
    );

    watcher.query_state_changed(QueryState::EnumerationCompleted);
    assert_eq!(watcher.status(), WatcherStatus::EnumerationCompleted);
    assert_eq!(watcher.stop(), S_OK);
    assert_eq!(watcher.status(), WatcherStatus::Stopping);
    watcher.query_state_changed(QueryState::Closed);
    assert_eq!(watcher.status(), WatcherStatus::Stopped);
}

#[test]
fn watcher_rejects_whitespace_only_query_on_start() {
    let mut watcher = DeviceWatcher::new(query("   ", true));
    assert_eq!(watcher.start(), E_INVALIDARG);
    assert_eq!(watcher.status(), WatcherStatus::Created);
}

#[test]
fn watcher_removed_handler_stops_receiving_added_events() {
    let count = Arc::new(Mutex::new(0usize));
    let mut watcher = DeviceWatcher::new(query("", false));
    let sink = Arc::clone(&count);
    let token = watcher.add_added(move |_: &DeviceWatcher, _: &WatcherEventArgs| {
        *sink.lock().expect("count lock") += 1;
    });
    watcher.device_added("a");
    assert_eq!(watcher.remove_added(token), S_OK);
    watcher.device_added("b");
    assert_eq!(*count.lock().expect("count lock"), 1);
    assert_eq!(watcher.added_handler_count(), 0);
}
