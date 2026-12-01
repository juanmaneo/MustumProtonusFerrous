//! COM values shared by the ported objects: `HRESULT`s, GUIDs and the interface tag that
//! stands in for the `*out` pointer of `QueryInterface`.

/// `HRESULT`, as a signed 32-bit value so that `FAILED` is a sign test.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_NOTIMPL: Hresult = 0x8000_4001u32 as i32;
pub const E_NOINTERFACE: Hresult = 0x8000_4002u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111u32 as i32;

/// `FAILED(hr)`.
#[must_use]
pub fn failed(hr: Hresult) -> bool {
    hr < 0
}

/// The interface a successful `QueryInterface` hands out, in place of `*out`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interface {
    /// `IActivationFactory_iface` of either static factory.
    ActivationFactory,
    /// `IClosedCaptionPropertiesStatics_iface` of `struct captions_statics`.
    ClosedCaptionPropertiesStatics,
    /// `IMediaTranscoder_iface` of `struct media_transcoder`.
    MediaTranscoder,
}

/// `GUID`, compared by value as `IsEqualGUID` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// `00000000-0000-0000-c000-000000000046` (`unknwn.idl`).
pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `af86e2e0-b12d-4c6a-9c5a-d7aa65101e90` (`inspectable.idl`).
pub const IID_IINSPECTABLE: Guid = Guid {
    data1: 0xAF86_E2E0,
    data2: 0xB12D,
    data3: 0x4C6A,
    data4: [0x9C, 0x5A, 0xD7, 0xAA, 0x65, 0x10, 0x1E, 0x90],
};

/// `94ea2b94-e9cc-49e0-c0ff-ee64ca8f5b90` (`objidlbase.idl`).
pub const IID_IAGILEOBJECT: Guid = Guid {
    data1: 0x94EA_2B94,
    data2: 0xE9CC,
    data3: 0x49E0,
    data4: [0xC0, 0xFF, 0xEE, 0x64, 0xCA, 0x8F, 0x5B, 0x90],
};

/// `00000035-0000-0000-c000-000000000046` (`activation.idl`).
pub const IID_IACTIVATIONFACTORY: Guid = Guid {
    data1: 0x0000_0035,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `10aa1f84-cc30-4141-b503-5272289e0c20` (`windows.media.closedcaptioning.idl`).
pub const IID_ICLOSEDCAPTIONPROPERTIESSTATICS: Guid = Guid {
    data1: 0x10AA_1F84,
    data2: 0xCC30,
    data3: 0x4141,
    data4: [0xB5, 0x03, 0x52, 0x72, 0x28, 0x9E, 0x0C, 0x20],
};

/// `190c99d2-a0aa-4d34-86bc-eed1b12c2f5b` (`windows.media.transcoding.idl`).
pub const IID_IMEDIATRANSCODER: Guid = Guid {
    data1: 0x190C_99D2,
    data2: 0xA0AA,
    data3: 0x4D34,
    data4: [0x86, 0xBC, 0xEE, 0xD1, 0xB1, 0x2C, 0x2F, 0x5B],
};

/// `IUnknown`, `IInspectable` or `IActivationFactory`: the IIDs both static factories answer
/// with their factory face (`factory_QueryInterface` in `captions.c` and `transcoder.c`).
pub(crate) fn is_factory_interface(iid: &Guid) -> bool {
    *iid == IID_IUNKNOWN || *iid == IID_IINSPECTABLE || *iid == IID_IACTIVATIONFACTORY
}

/// `InterlockedIncrement` on a `LONG`, returned as the `ULONG` that `AddRef` reports.
pub(crate) fn increment(ref_count: &mut i32) -> u32 {
    *ref_count = ref_count.wrapping_add(1);
    *ref_count as u32
}

/// `InterlockedDecrement` on a `LONG`, returned as the `ULONG` that `Release` reports.
pub(crate) fn decrement(ref_count: &mut i32) -> u32 {
    *ref_count = ref_count.wrapping_sub(1);
    *ref_count as u32
}
