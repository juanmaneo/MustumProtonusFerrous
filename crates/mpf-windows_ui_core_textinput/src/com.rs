//! COM/WinRT plumbing shared by the ported objects: `HRESULT` values, GUIDs and IIDs, the
//! interface tag that stands in for `*out`, and the WinRT value types the methods take.

/// `HRESULT`, as a signed 32-bit value so that `FAILED` is a sign test.
pub type Hresult = i32;

pub const S_OK: Hresult = 0;
pub const S_FALSE: Hresult = 1;
pub const E_BOUNDS: Hresult = 0x8000_000Bu32 as i32;
pub const E_NOTIMPL: Hresult = 0x8000_4001u32 as i32;
pub const E_NOINTERFACE: Hresult = 0x8000_4002u32 as i32;
pub const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111u32 as i32;

/// `SUCCEEDED(hr)`.
pub fn succeeded(hr: Hresult) -> bool {
    hr >= 0
}

/// `FAILED(hr)`.
pub fn failed(hr: Hresult) -> bool {
    hr < 0
}

/// The interface a successful `QueryInterface` returns, in place of `*out`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interface {
    /// `IActivationFactory` of either static object.
    ActivationFactory,
    CoreInputViewStatics,
    CoreInputView,
    CoreInputView2,
    CoreInputView3,
    CoreInputView4,
    WeakReferenceSource,
    WeakReference,
    CoreTextServicesManagerStatics,
    CoreTextServicesManager,
    /// `IVector<T>`.
    Vector,
    /// `IVectorView<T>`.
    VectorView,
    /// `IIterable<T>`, from either the vector or the view.
    Iterable,
    /// `IIterator<T>`.
    Iterator,
}

/// `GUID`. Compared by value, as `IsEqualGUID` does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0x0000_0000,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

pub const IID_IINSPECTABLE: Guid = Guid {
    data1: 0xAF86_E2E0,
    data2: 0xB12D,
    data3: 0x4C6A,
    data4: [0x9C, 0x5A, 0xD7, 0xAA, 0x65, 0x10, 0x1E, 0x90],
};

pub const IID_IAGILEOBJECT: Guid = Guid {
    data1: 0x94EA_2B94,
    data2: 0xE9CC,
    data3: 0x49E0,
    data4: [0xC0, 0xFF, 0xEE, 0x64, 0xCA, 0x8F, 0x5B, 0x90],
};

pub const IID_IACTIVATIONFACTORY: Guid = Guid {
    data1: 0x0000_0035,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `include/weakreference.idl`.
pub const IID_IWEAKREFERENCE: Guid = Guid {
    data1: 0x0000_0037,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `include/weakreference.idl`.
pub const IID_IWEAKREFERENCESOURCE: Guid = Guid {
    data1: 0x0000_0038,
    data2: 0x0000,
    data3: 0x0000,
    data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};

/// `include/windows.ui.viewmanagement.core.idl`.
pub const IID_ICOREINPUTVIEW: Guid = Guid {
    data1: 0xC770_CD7A,
    data2: 0x7001,
    data3: 0x4C32,
    data4: [0xBF, 0x94, 0x25, 0xC1, 0xF5, 0x54, 0xCB, 0xF1],
};

pub const IID_ICOREINPUTVIEW2: Guid = Guid {
    data1: 0x0ED7_26C1,
    data2: 0xE09A,
    data3: 0x4AE8,
    data4: [0xAE, 0xDF, 0xDF, 0xA4, 0x85, 0x7D, 0x1A, 0x01],
};

pub const IID_ICOREINPUTVIEW3: Guid = Guid {
    data1: 0xBC94_1653,
    data2: 0x3AB9,
    data3: 0x4849,
    data4: [0x8F, 0x58, 0x46, 0xE7, 0xF0, 0x35, 0x3C, 0xFC],
};

pub const IID_ICOREINPUTVIEW4: Guid = Guid {
    data1: 0x0028_63D6,
    data2: 0xD9EF,
    data3: 0x57EB,
    data4: [0x8C, 0xEF, 0x77, 0xF6, 0xCE, 0x1B, 0x7E, 0xE7],
};

pub const IID_ICOREINPUTVIEWSTATICS: Guid = Guid {
    data1: 0x7D9B_97CD,
    data2: 0xEDBE,
    data3: 0x49CF,
    data4: [0xA5, 0x4F, 0x33, 0x7D, 0xE0, 0x52, 0x90, 0x7F],
};

/// The default interface of the `CoreInputViewOcclusion` runtime class; it is the element
/// type of the occlusion collections and only enters this crate through their IIDs.
pub const IID_ICOREINPUTVIEWOCCLUSION: Guid = Guid {
    data1: 0xCC36_CE06,
    data2: 0x3865,
    data3: 0x4177,
    data4: [0xB5, 0xF5, 0x8B, 0x65, 0xE0, 0xB9, 0xCE, 0x84],
};

/// `include/windows.ui.text.core.idl`.
pub const IID_ICORETEXTSERVICESMANAGER: Guid = Guid {
    data1: 0xC250_7D83,
    data2: 0x6E0A,
    data3: 0x4A8A,
    data4: [0xBD, 0xF8, 0x19, 0x48, 0x87, 0x48, 0x54, 0xBA],
};

pub const IID_ICORETEXTSERVICESMANAGERSTATICS: Guid = Guid {
    data1: 0x1520_A388,
    data2: 0xE2CF,
    data3: 0x4D65,
    data4: [0xAE, 0xB9, 0xB3, 0x2D, 0x86, 0xFE, 0x39, 0xB9],
};

// The parameterized collection IIDs below are the ones widl generates for
// `IVector<CoreInputViewOcclusion *>` and friends (`tools/widl/typetree.c`,
// `compute_interface_signature_uuid`): a version-5 SHA-1 UUID of the WinRT pinterface
// namespace `{11f47ad5-7b73-42c0-abae-878b1e16adee}` and the signature
// `pinterface({<generic iid>};rc(Windows.UI.ViewManagement.Core.CoreInputViewOcclusion;{cc36ce06-3865-4177-b5f5-8b65e0b9ce84}))`.

/// `IID_IVector_CoreInputViewOcclusion`.
pub const IID_IVECTOR_COREINPUTVIEWOCCLUSION: Guid = Guid {
    data1: 0x496A_BEFC,
    data2: 0x24AF,
    data3: 0x5E94,
    data4: [0xB8, 0x57, 0xB0, 0xF2, 0x4D, 0xB2, 0x3E, 0xF6],
};

/// `IID_IVectorView_CoreInputViewOcclusion`.
pub const IID_IVECTORVIEW_COREINPUTVIEWOCCLUSION: Guid = Guid {
    data1: 0xE096_3578,
    data2: 0xA246,
    data3: 0x5680,
    data4: [0x86, 0xD1, 0x27, 0x51, 0x94, 0x23, 0xE2, 0x12],
};

/// `IID_IIterable_CoreInputViewOcclusion`.
pub const IID_IITERABLE_COREINPUTVIEWOCCLUSION: Guid = Guid {
    data1: 0x0A11_958B,
    data2: 0x63DA,
    data3: 0x5566,
    data4: [0x91, 0x3A, 0x18, 0x05, 0x50, 0xDA, 0xD2, 0x6A],
};

/// `IID_IIterator_CoreInputViewOcclusion`.
pub const IID_IITERATOR_COREINPUTVIEWOCCLUSION: Guid = Guid {
    data1: 0x5BB5_7354,
    data2: 0x4F40,
    data3: 0x5EF3,
    data4: [0xA5, 0xD1, 0x6A, 0x60, 0x49, 0xF9, 0x05, 0xA1],
};

/// `IUnknown`, `IInspectable` or `IAgileObject`: the IIDs every agile object in this DLL
/// answers with its default interface.
pub fn is_agile_base_interface(iid: &Guid) -> bool {
    *iid == IID_IUNKNOWN || *iid == IID_IINSPECTABLE || *iid == IID_IAGILEOBJECT
}

/// `TrustLevel` (`include/inspectable.idl`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum TrustLevel {
    BaseTrust = 0,
    PartialTrust = 1,
    FullTrust = 2,
}

/// `EventRegistrationToken`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct EventRegistrationToken {
    pub value: i64,
}

/// The token every implemented `add_*` event method hands out: `token->value = 0xdeadbeef`.
pub const DUMMY_EVENT_TOKEN: EventRegistrationToken = EventRegistrationToken { value: 0xdead_beef };

/// `Windows.Foundation.Rect`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

/// `CoreInputViewKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum CoreInputViewKind {
    Default = 0,
    Keyboard = 1,
    Handwriting = 2,
    Emoji = 3,
    Symbols = 4,
}

/// `CoreInputViewOcclusionKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum CoreInputViewOcclusionKind {
    Docked = 0,
    Floating = 1,
    Overlay = 2,
}

/// `CoreInputViewXYFocusTransferDirection`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum CoreInputViewXYFocusTransferDirection {
    Up = 0,
    Right = 1,
    Down = 2,
    Left = 3,
}

/// The element type of the occlusion collections: the two properties of
/// `ICoreInputViewOcclusion`. The reference never creates one (it has no occlusion
/// implementation), so every collection it hands out is empty.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoreInputViewOcclusion {
    pub occluding_rect: Rect,
    pub occlusion_kind: CoreInputViewOcclusionKind,
}
