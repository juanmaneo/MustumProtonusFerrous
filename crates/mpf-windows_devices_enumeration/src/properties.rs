// Wine propsys/propsys_main.c system_properties and include/propkey.h.
use super::{PropertyDescription, PropertyKey, PropertyType};
pub(super) const PROPERTIES: &[PropertyDescription] = &[
    PropertyDescription {
        name: "System.Devices.ContainerId",
        key: PropertyKey {
            guid: 0x8c7ed2063f8a4827b3abae9e1faefc6c,
            pid: 2,
        },
        kind: PropertyType::Guid,
    },
    PropertyDescription {
        name: "System.Devices.InterfaceClassGuid",
        key: PropertyKey {
            guid: 0x026e516eb814414b83cd856d6fef4822,
            pid: 4,
        },
        kind: PropertyType::Guid,
    },
    PropertyDescription {
        name: "System.Devices.DeviceInstanceId",
        key: PropertyKey {
            guid: 0x78c34fc8104a4aca9ea4524d52996e57,
            pid: 256,
        },
        kind: PropertyType::String,
    },
    PropertyDescription {
        name: "System.Devices.InterfaceEnabled",
        key: PropertyKey {
            guid: 0x026e516eb814414b83cd856d6fef4822,
            pid: 3,
        },
        kind: PropertyType::Boolean,
    },
    PropertyDescription {
        name: "System.Devices.ClassGuid",
        key: PropertyKey {
            guid: 0xa45c254edf1c4efd802067d146a850e0,
            pid: 10,
        },
        kind: PropertyType::Guid,
    },
    PropertyDescription {
        name: "System.Devices.CompatibleIds",
        key: PropertyKey {
            guid: 0xa45c254edf1c4efd802067d146a850e0,
            pid: 4,
        },
        kind: PropertyType::Unsupported,
    },
    PropertyDescription {
        name: "System.Devices.DeviceCapabilities",
        key: PropertyKey {
            guid: 0xa45c254edf1c4efd802067d146a850e0,
            pid: 17,
        },
        kind: PropertyType::U16,
    },
    PropertyDescription {
        name: "System.Devices.DeviceHasProblem",
        key: PropertyKey {
            guid: 0x540b947e8b4045bca8a26a0b894cbda2,
            pid: 6,
        },
        kind: PropertyType::Boolean,
    },
    PropertyDescription {
        name: "System.Devices.DeviceManufacturer",
        key: PropertyKey {
            guid: 0xa45c254edf1c4efd802067d146a850e0,
            pid: 13,
        },
        kind: PropertyType::String,
    },
    PropertyDescription {
        name: "System.Devices.HardwareIds",
        key: PropertyKey {
            guid: 0xa45c254edf1c4efd802067d146a850e0,
            pid: 3,
        },
        kind: PropertyType::Unsupported,
    },
    PropertyDescription {
        name: "System.Devices.Parent",
        key: PropertyKey {
            guid: 0x4340a6c593fa4706972c7b648008a5a7,
            pid: 8,
        },
        kind: PropertyType::String,
    },
    PropertyDescription {
        name: "System.ItemNameDisplay",
        key: PropertyKey {
            guid: 0xb725f13047ef101aa5f102608c9eebac,
            pid: 10,
        },
        kind: PropertyType::String,
    },
    PropertyDescription {
        name: "System.Devices.Category",
        key: PropertyKey {
            guid: 0x78c34fc8104a4aca9ea4524d52996e57,
            pid: 91,
        },
        kind: PropertyType::Unsupported,
    },
    PropertyDescription {
        name: "System.Devices.CategoryIds",
        key: PropertyKey {
            guid: 0x78c34fc8104a4aca9ea4524d52996e57,
            pid: 90,
        },
        kind: PropertyType::Unsupported,
    },
    PropertyDescription {
        name: "System.Devices.CategoryPlural",
        key: PropertyKey {
            guid: 0x78c34fc8104a4aca9ea4524d52996e57,
            pid: 92,
        },
        kind: PropertyType::Unsupported,
    },
    PropertyDescription {
        name: "System.Devices.Connected",
        key: PropertyKey {
            guid: 0x78c34fc8104a4aca9ea4524d52996e57,
            pid: 55,
        },
        kind: PropertyType::Boolean,
    },
    PropertyDescription {
        name: "System.Devices.GlyphIcon",
        key: PropertyKey {
            guid: 0x512365830c4a4fe8b81f166aec13f510,
            pid: 123,
        },
        kind: PropertyType::String,
    },
    PropertyDescription {
        name: "System.Devices.DevObjectType",
        key: PropertyKey {
            guid: 0x13673f42a3d649f6b4daae46e0c5237c,
            pid: 2,
        },
        kind: PropertyType::U32,
    },
    PropertyDescription {
        name: "System.DeviceInterface.Bluetooth.DeviceAddress",
        key: PropertyKey {
            guid: 0x2bd67d8b8beb48d587e06cda3428040a,
            pid: 1,
        },
        kind: PropertyType::String,
    },
    PropertyDescription {
        name: "System.Devices.Aep.AepId",
        key: PropertyKey {
            guid: 0x3b2ce0065e614fdebab89b8aac9b26df,
            pid: 8,
        },
        kind: PropertyType::String,
    },
    PropertyDescription {
        name: "System.Devices.Aep.ProtocolId",
        key: PropertyKey {
            guid: 0x3b2ce0065e614fdebab89b8aac9b26df,
            pid: 5,
        },
        kind: PropertyType::Guid,
    },
    PropertyDescription {
        name: "System.Devices.Aep.IsPaired",
        key: PropertyKey {
            guid: 0xa35996ab11cf49358b61a6761081ecdf,
            pid: 16,
        },
        kind: PropertyType::Boolean,
    },
    PropertyDescription {
        name: "System.Devices.Aep.IsConnected",
        key: PropertyKey {
            guid: 0xa35996ab11cf49358b61a6761081ecdf,
            pid: 7,
        },
        kind: PropertyType::Boolean,
    },
    PropertyDescription {
        name: "System.Devices.Aep.Bluetooth.Le.AddressType",
        key: PropertyKey {
            guid: 0x995ef0b07eb34a8bb9ce068bb3f4af69,
            pid: 4,
        },
        kind: PropertyType::U8,
    },
    PropertyDescription {
        name: "System.Devices.Aep.DeviceAddress",
        key: PropertyKey {
            guid: 0xa35996ab11cf49358b61a6761081ecdf,
            pid: 12,
        },
        kind: PropertyType::String,
    },
    PropertyDescription {
        name: "System.Devices.AepContainer.IsPaired",
        key: PropertyKey {
            guid: 0x0bba1ede75664f4790ec25fc567ced2a,
            pid: 4,
        },
        kind: PropertyType::Boolean,
    },
    PropertyDescription {
        name: "System.Devices.AepService.ProtocolId",
        key: PropertyKey {
            guid: 0xc9c141a91b4c4f17a9d1f298538cadb8,
            pid: 5,
        },
        kind: PropertyType::Guid,
    },
    PropertyDescription {
        name: "System.Devices.ModelName",
        key: PropertyKey {
            guid: 0x656a3bb3ecc043fd84774ae0404a96cd,
            pid: 8194,
        },
        kind: PropertyType::String,
    },
    PropertyDescription {
        name: "System.Devices.Manufacturer",
        key: PropertyKey {
            guid: 0x656a3bb3ecc043fd84774ae0404a96cd,
            pid: 8192,
        },
        kind: PropertyType::String,
    },
];
