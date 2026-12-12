//! Port of the portable logic in Wine's `dlls/fntcache/main.c` and `fntcache.spec`.
//!
//! Ported:
//! - `service_handler` (control code to `SERVICE_STATUS` and stop-event request):
//!   [`service_handler`], [`HandlerResult`], [`ServiceStatus`]
//! - `ServiceMain` status sequence and stop-event failure behavior: [`service_main`], [`service_main_with_event`], [`ServiceMainRun`]
//! - `SERVICE_*` and `NO_ERROR` constants from `winsvc.h`, `winnt.h` and `winerror.h`
//! - Export binding for every `fntcache.spec` entry, including private ordinals and generated stubs:
//!   [`SPEC_EXPORTS`], [`SPEC_EXPORT_TABLE`], [`export_by_name`], [`export_by_ordinal`]
//!
//! Service state/control behavior is modeled without host OS calls; event creation, registration, and
//! delivered controls are explicit inputs, while status writes and event signaling are returned as results.
//! `service_handle` and `stop_event` statics are passed explicitly; Wine's trace logging and debug-channel
//! declaration are omitted. `main.c` never closes the stop event handle, so there is no handle lifetime to model.

mod control;
mod exports;
mod service;

pub use control::{
    service_handler, HandlerResult, ServiceStatus, NO_ERROR, SERVICE_ACCEPT_SHUTDOWN,
    SERVICE_ACCEPT_STOP, SERVICE_CONTROL_SHUTDOWN, SERVICE_CONTROL_STOP, SERVICE_RUNNING,
    SERVICE_STOPPED, SERVICE_STOP_PENDING, SERVICE_WIN32,
};
pub use exports::{
    defined_in_main_c, export_by_name, export_by_ordinal, generated_stub_result, ExportBehavior,
    SpecExport, SPEC_EXPORTS, SPEC_EXPORT_TABLE,
};
pub use service::{service_main, service_main_with_event, ServiceMainRun};

#[cfg(test)]
mod oracle_checks;

#[cfg(test)]
mod edge_checks;
