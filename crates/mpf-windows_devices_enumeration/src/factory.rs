//! Portable activation and `DeviceInformation` statics from Wine's `main.c`.
//!
//! The native API ultimately queries the host device manager. This model preserves the
//! filter/property preparation and async API shape, while enumeration completes with an empty
//! collection because no host device service is available in this portable crate.

use crate::access::{DeviceAccessInformationStatics, DEVICE_ACCESS_INFORMATION_CLASS_NAME};
use crate::aqs::{self, Filter, PropertyDescription, PropertyKey};
use crate::async_info::{AsyncOperation, CallbackResult, Completion, STATUS_PENDING};
use crate::vector::{Vector, VectorIids, VectorView};
use crate::watcher::{DeviceInformationKind, DeviceObjectType, DeviceQuery, DeviceWatcher};
use crate::{HResult, InterfaceId, CLASS_E_CLASSNOTAVAILABLE, E_NOINTERFACE, E_NOTIMPL, S_OK};

pub const DEVICE_INFORMATION_CLASS_NAME: &str = "Windows.Devices.Enumeration.DeviceInformation";

const DEVICE_INTERFACE_ENABLED: &str = "System.Devices.InterfaceEnabled";
const DEVICE_INSTANCE_ID: &str = "System.Devices.DeviceInstanceId";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInformation {
    pub id: String,
}

pub type DeviceInformationCollection = VectorView<DeviceInformation>;
pub type FindAllOperation = AsyncOperation<DeviceInformationCollection, ()>;

#[derive(Debug)]
pub struct FindAllRequest {
    pub filters: Vec<Filter>,
    pub property_keys: Vec<PropertyKey>,
    pub operation: FindAllOperation,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeviceInformationStatics;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaticsInterface {
    ActivationFactory,
    DeviceInformationStatics,
    DeviceInformationStatics2,
    DeviceAccessInformationStatics,
}

impl DeviceInformationStatics {
    pub fn query_interface(&self, iid: InterfaceId) -> Result<StaticsInterface, HResult> {
        if iid.is_base() || iid == InterfaceId::ActivationFactory {
            Ok(StaticsInterface::ActivationFactory)
        } else if iid == InterfaceId::DeviceInformationStatics {
            Ok(StaticsInterface::DeviceInformationStatics)
        } else if iid == InterfaceId::DeviceInformationStatics2 {
            Ok(StaticsInterface::DeviceInformationStatics2)
        } else {
            Err(E_NOINTERFACE)
        }
    }

    pub fn create_watcher(&self) -> Result<DeviceWatcher, HResult> {
        self.create_watcher_with_filter_and_properties("", &[])
    }

    pub fn create_watcher_with_filter(&self, filter: &str) -> Result<DeviceWatcher, HResult> {
        self.create_watcher_with_filter_and_properties(filter, &[])
    }

    /// Implements the legacy statics overload that accepts a filter and property list.
    pub fn create_watcher_with_filter_and_properties(
        &self,
        filter: &str,
        additional_properties: &[String],
    ) -> Result<DeviceWatcher, HResult> {
        self.create_watcher_query(
            filter,
            additional_properties,
            DeviceInformationKind::DeviceInterface,
        )
    }

    /// Wine's `IDeviceInformationStatics2::CreateWatcher` entry point is currently a stub.
    pub fn create_watcher_with_kind_and_properties(
        &self,
        _filter: &str,
        _additional_properties: &[String],
        _kind: DeviceInformationKind,
    ) -> Result<DeviceWatcher, HResult> {
        Err(E_NOTIMPL)
    }

    fn create_watcher_query(
        &self,
        filter: &str,
        additional_properties: &[String],
        kind: DeviceInformationKind,
    ) -> Result<DeviceWatcher, HResult> {
        let all_whitespace = aqs::is_whitespace_query(filter);
        // Wine creates whitespace-only watchers and rejects them only from Start.
        let filters = if all_whitespace {
            Vec::new()
        } else {
            aqs::parse_query(filter)?
        };
        let property_keys = property_keys(kind, additional_properties)?;
        let object_type = DeviceObjectType::from(kind);
        Ok(DeviceWatcher::new(DeviceQuery {
            kind,
            object_type,
            filter: filter.to_owned(),
            filters,
            property_keys,
            all_whitespace,
        }))
    }

    pub fn find_all_async(
        &self,
        filter: &str,
        additional_properties: &[String],
    ) -> Result<(FindAllRequest, Completion<()>), HResult> {
        // Wine resolves properties before parsing the AQS filter.
        let property_keys = property_keys(
            DeviceInformationKind::DeviceInterface,
            additional_properties,
        )?;
        let filters = aqs::parse_query(filter)?;
        let (operation, completion) = AsyncOperation::create(
            InterfaceId::AsyncOperationDeviceInformationCollection,
            empty_collection_callback,
        );
        Ok((
            FindAllRequest {
                filters,
                property_keys,
                operation,
            },
            completion,
        ))
    }

    /// Wine's legacy create-from-ID entry points are still E_NOTIMPL.
    pub fn create_from_id_async(&self, _id: &str) -> HResult {
        E_NOTIMPL
    }

    pub fn create_from_id_async_with_properties(
        &self,
        _id: &str,
        _additional_properties: &[String],
    ) -> HResult {
        E_NOTIMPL
    }
}

fn empty_collection_callback(called_async: bool) -> CallbackResult<DeviceInformationCollection> {
    if !called_async {
        return CallbackResult {
            hr: STATUS_PENDING,
            value: None,
        };
    }
    let vector = Vector::new(VectorIids {
        vector: InterfaceId::VectorInspectable,
        view: InterfaceId::VectorViewDeviceInformation,
        iterable: InterfaceId::IterableDeviceInformation,
        iterator: InterfaceId::IteratorDeviceInformation,
    });
    CallbackResult {
        hr: S_OK,
        value: Some(vector.get_view()),
    }
}

fn property_keys(
    kind: DeviceInformationKind,
    additional_properties: &[String],
) -> Result<Vec<PropertyKey>, HResult> {
    let mut keys = Vec::new();
    if kind == DeviceInformationKind::DeviceInterface {
        add_key(
            &mut keys,
            aqs::property_description(DEVICE_INTERFACE_ENABLED)?.key,
        );
        add_key(
            &mut keys,
            aqs::property_description(DEVICE_INSTANCE_ID)?.key,
        );
    }
    for name in additional_properties {
        let key = if name.starts_with('{') {
            parse_property_key(name)?
        } else {
            aqs::property_description(name)?.key
        };
        add_key(&mut keys, key);
    }
    Ok(keys)
}

fn add_key(keys: &mut Vec<PropertyKey>, key: PropertyKey) {
    if !keys.contains(&key) {
        keys.push(key);
    }
}

fn parse_property_key(text: &str) -> Result<PropertyKey, HResult> {
    let close = text.find('}').ok_or(crate::E_INVALIDARG)?;
    let guid = aqs::parse_guid(&text[..=close])?;
    let pid_text = text[close + 1..]
        .strip_prefix(',')
        .or_else(|| text[close + 1..].strip_prefix(':'))
        .ok_or(crate::E_INVALIDARG)?;
    let pid = pid_text.parse::<u32>().map_err(|_| crate::E_INVALIDARG)?;
    Ok(PropertyKey { guid, pid })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActivationFactory {
    DeviceInformation(DeviceInformationStatics),
    DeviceAccessInformation(DeviceAccessInformationStatics),
}

impl ActivationFactory {
    pub fn query_interface(&self, iid: InterfaceId) -> Result<StaticsInterface, HResult> {
        match self {
            Self::DeviceInformation(statics) => statics.query_interface(iid),
            Self::DeviceAccessInformation(statics) => {
                let interface = statics.query_interface(iid)?;
                Ok(match interface {
                    crate::access::AccessStaticsInterface::ActivationFactory => {
                        StaticsInterface::ActivationFactory
                    }
                    crate::access::AccessStaticsInterface::DeviceAccessInformationStatics => {
                        StaticsInterface::DeviceAccessInformationStatics
                    }
                })
            }
        }
    }
}

/// Wine's `DllGetActivationFactory` dispatches only these two runtime class names.
pub fn get_activation_factory(class_name: &str) -> Result<ActivationFactory, HResult> {
    match class_name {
        DEVICE_INFORMATION_CLASS_NAME => Ok(ActivationFactory::DeviceInformation(
            DeviceInformationStatics,
        )),
        DEVICE_ACCESS_INFORMATION_CLASS_NAME => Ok(ActivationFactory::DeviceAccessInformation(
            DeviceAccessInformationStatics,
        )),
        _ => Err(CLASS_E_CLASSNOTAVAILABLE),
    }
}

/// The factory's unsupported inspectable methods follow Wine's activation-factory stubs.
pub fn activation_factory_get_iids() -> HResult {
    E_NOTIMPL
}

/// Exposes Wine-derived descriptions to callers without weakening canonical-name casing rules.
pub fn property_description(name: &str) -> Result<PropertyDescription, HResult> {
    aqs::property_description(name)
}
