//! Portable watcher configuration, event delivery, and status transitions from Wine's `main.c`.

use crate::aqs::{Filter, PropertyKey};
use crate::events::{EventRegistrationToken, EventSource};
use crate::{
    HResult, InterfaceId, E_ILLEGAL_METHOD_CALL, E_INVALIDARG, E_NOINTERFACE, E_NOTIMPL, S_OK,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum DeviceInformationKind {
    Unknown = 0,
    DeviceInterface = 1,
    DeviceContainer = 2,
    Device = 3,
    DeviceInterfaceClass = 4,
    AssociationEndpoint = 5,
    AssociationEndpointContainer = 6,
    AssociationEndpointService = 7,
    DevicePanel = 8,
}

impl DeviceInformationKind {
    pub fn from_raw(value: u32) -> Self {
        match value {
            1 => Self::DeviceInterface,
            2 => Self::DeviceContainer,
            3 => Self::Device,
            4 => Self::DeviceInterfaceClass,
            5 => Self::AssociationEndpoint,
            6 => Self::AssociationEndpointContainer,
            7 => Self::AssociationEndpointService,
            8 => Self::DevicePanel,
            _ => Self::Unknown,
        }
    }
}

/// Wine maps the `DeviceInformationKind` ordinal directly through this object-type table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceObjectType {
    Unknown,
    DeviceInterfaceDisplay,
    DeviceContainerDisplay,
    Device,
    DeviceInterfaceClass,
    AssociationEndpoint,
    AssociationEndpointContainer,
    AssociationEndpointService,
    DevicePanel,
}

impl From<DeviceInformationKind> for DeviceObjectType {
    fn from(kind: DeviceInformationKind) -> Self {
        match kind {
            DeviceInformationKind::Unknown => Self::Unknown,
            DeviceInformationKind::DeviceInterface => Self::DeviceInterfaceDisplay,
            DeviceInformationKind::DeviceContainer => Self::DeviceContainerDisplay,
            DeviceInformationKind::Device => Self::Device,
            DeviceInformationKind::DeviceInterfaceClass => Self::DeviceInterfaceClass,
            DeviceInformationKind::AssociationEndpoint => Self::AssociationEndpoint,
            DeviceInformationKind::AssociationEndpointContainer => {
                Self::AssociationEndpointContainer
            }
            DeviceInformationKind::AssociationEndpointService => Self::AssociationEndpointService,
            DeviceInformationKind::DevicePanel => Self::DevicePanel,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceQuery {
    pub kind: DeviceInformationKind,
    pub object_type: DeviceObjectType,
    pub filter: String,
    pub filters: Vec<Filter>,
    pub property_keys: Vec<PropertyKey>,
    pub all_whitespace: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum WatcherStatus {
    Created = 0,
    Started = 1,
    EnumerationCompleted = 2,
    Stopping = 3,
    Stopped = 4,
    Aborted = 5,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryState {
    Closed,
    Aborted,
    EnumerationCompleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatcherEventKind {
    Added,
    EnumerationCompleted,
    Stopped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatcherEventArgs {
    pub kind: WatcherEventKind,
    /// The portable query callback is supplied by the caller; no OS device object is synthesized.
    pub device_id: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatcherInterface {
    DeviceWatcher,
}

pub struct DeviceWatcher {
    query: DeviceQuery,
    status: WatcherStatus,
    added: EventSource<Self, WatcherEventArgs>,
    enumerated: EventSource<Self, WatcherEventArgs>,
    stopped: EventSource<Self, WatcherEventArgs>,
}

impl DeviceWatcher {
    pub fn new(query: DeviceQuery) -> Self {
        Self {
            query,
            status: WatcherStatus::Created,
            added: EventSource::default(),
            enumerated: EventSource::default(),
            stopped: EventSource::default(),
        }
    }

    pub fn query(&self) -> &DeviceQuery {
        &self.query
    }
    pub fn status(&self) -> WatcherStatus {
        self.status
    }

    pub fn query_interface(&self, iid: InterfaceId) -> Result<WatcherInterface, HResult> {
        if iid.is_base() || iid == InterfaceId::DeviceWatcher {
            Ok(WatcherInterface::DeviceWatcher)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    /// An all-whitespace query is accepted by creation, then rejected by `Start`.
    pub fn start(&mut self) -> HResult {
        if self.query.all_whitespace {
            return E_INVALIDARG;
        }
        match self.status {
            WatcherStatus::EnumerationCompleted
            | WatcherStatus::Started
            | WatcherStatus::Stopping => E_ILLEGAL_METHOD_CALL,
            WatcherStatus::Created | WatcherStatus::Stopped | WatcherStatus::Aborted => {
                self.status = WatcherStatus::Started;
                S_OK
            }
        }
    }

    pub fn stop(&mut self) -> HResult {
        match self.status {
            WatcherStatus::Aborted => S_OK,
            WatcherStatus::Created | WatcherStatus::Stopped | WatcherStatus::Stopping => {
                E_ILLEGAL_METHOD_CALL
            }
            WatcherStatus::EnumerationCompleted | WatcherStatus::Started => {
                self.status = WatcherStatus::Stopping;
                S_OK
            }
        }
    }

    /// Injects a result from the OS query callback. Closed emits `Stopped`, enumeration complete
    /// emits `EnumerationCompleted`, and aborted changes status without notifying an event.
    pub fn query_state_changed(&mut self, state: QueryState) {
        match state {
            QueryState::Closed => {
                self.status = WatcherStatus::Stopped;
                let args = WatcherEventArgs {
                    kind: WatcherEventKind::Stopped,
                    device_id: None,
                };
                self.stopped.notify(self, &args);
            }
            QueryState::Aborted => self.status = WatcherStatus::Aborted,
            QueryState::EnumerationCompleted => {
                self.status = WatcherStatus::EnumerationCompleted;
                let args = WatcherEventArgs {
                    kind: WatcherEventKind::EnumerationCompleted,
                    device_id: None,
                };
                self.enumerated.notify(self, &args);
            }
        }
    }

    /// Injects one `DevQueryResultAdd` callback and notifies the registered Added handlers.
    pub fn device_added(&self, device_id: impl Into<String>) {
        let args = WatcherEventArgs {
            kind: WatcherEventKind::Added,
            device_id: Some(device_id.into()),
        };
        self.added.notify(self, &args);
    }

    pub fn add_added(
        &mut self,
        handler: impl Fn(&Self, &WatcherEventArgs) + Send + Sync + 'static,
    ) -> EventRegistrationToken {
        self.added.add(handler)
    }
    pub fn remove_added(&mut self, token: EventRegistrationToken) -> HResult {
        self.added.remove(token)
    }
    pub fn add_enumeration_completed(
        &mut self,
        handler: impl Fn(&Self, &WatcherEventArgs) + Send + Sync + 'static,
    ) -> EventRegistrationToken {
        self.enumerated.add(handler)
    }
    pub fn remove_enumeration_completed(&mut self, token: EventRegistrationToken) -> HResult {
        self.enumerated.remove(token)
    }
    pub fn add_stopped(
        &mut self,
        handler: impl Fn(&Self, &WatcherEventArgs) + Send + Sync + 'static,
    ) -> EventRegistrationToken {
        self.stopped.add(handler)
    }
    pub fn remove_stopped(&mut self, token: EventRegistrationToken) -> HResult {
        self.stopped.remove(token)
    }

    /// Wine's Updated add method is a success-returning stub that leaves its output token unset.
    pub fn add_updated_stub(&self) -> HResult {
        S_OK
    }
    pub fn remove_updated_stub(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn add_removed_stub(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn remove_removed_stub(&self) -> HResult {
        E_NOTIMPL
    }

    pub fn get_iids(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_runtime_class_name(&self) -> HResult {
        E_NOTIMPL
    }
    pub fn get_trust_level(&self) -> HResult {
        E_NOTIMPL
    }

    pub fn added_handler_count(&self) -> usize {
        self.added.len()
    }
    pub fn enumeration_completed_handler_count(&self) -> usize {
        self.enumerated.len()
    }
    pub fn stopped_handler_count(&self) -> usize {
        self.stopped.len()
    }
}
