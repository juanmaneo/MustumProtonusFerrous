pub const XAPOFX1_VER: u32 = 1;
pub const XAUDIO2_VER: u32 = 2;

pub const S_OK: u32 = 0;
pub const S_FALSE: u32 = 1;
pub const E_NOTIMPL: u32 = 0x8000_4001;
pub const E_NOINTERFACE: u32 = 0x8000_4002;
pub const E_INVALIDARG: u32 = 0x8007_0057;
pub const CLASS_E_NOAGGREGATION: u32 = 0x8004_0110;

pub fn failed(hr: u32) -> bool {
    (hr as i32) < 0
}

#[derive(PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

pub fn is_equal_guid(a: &Guid, b: &Guid) -> bool {
    a == b
}

pub const CLSID_FX_EQ27: Guid = Guid {
    data1: 0xa90b_c001,
    data2: 0xe897,
    data3: 0xe897,
    data4: [0x74, 0x39, 0x43, 0x55, 0x00, 0x00, 0x00, 0x00],
};
pub const CLSID_FX_EQ: Guid = Guid {
    data1: 0xf5e0_1117,
    data2: 0xd6c4,
    data3: 0x485a,
    data4: [0xa3, 0xf5, 0x69, 0x51, 0x96, 0xf3, 0xdb, 0xfa],
};
pub const CLSID_FX_MASTERING_LIMITER27: Guid = Guid {
    data1: 0xa90b_c001,
    data2: 0xe897,
    data3: 0xe897,
    data4: [0x74, 0x39, 0x43, 0x55, 0x00, 0x00, 0x00, 0x01],
};
pub const CLSID_FX_MASTERING_LIMITER: Guid = Guid {
    data1: 0xc413_7916,
    data2: 0x2be1,
    data3: 0x46fd,
    data4: [0x85, 0x99, 0x44, 0x15, 0x36, 0xf4, 0x98, 0x56],
};
pub const CLSID_FX_REVERB27: Guid = Guid {
    data1: 0xa90b_c001,
    data2: 0xe897,
    data3: 0xe897,
    data4: [0x74, 0x39, 0x43, 0x55, 0x00, 0x00, 0x00, 0x02],
};
pub const CLSID_FX_REVERB: Guid = Guid {
    data1: 0x7d9a_ca56,
    data2: 0xcb68,
    data3: 0x4807,
    data4: [0xb6, 0x32, 0xb1, 0x37, 0x35, 0x2e, 0x85, 0x96],
};
pub const CLSID_FX_ECHO27: Guid = Guid {
    data1: 0xa90b_c001,
    data2: 0xe897,
    data3: 0xe897,
    data4: [0x74, 0x39, 0x43, 0x55, 0x00, 0x00, 0x00, 0x03],
};
pub const CLSID_FX_ECHO: Guid = Guid {
    data1: 0x5039_d740,
    data2: 0xf736,
    data3: 0x449a,
    data4: [0x84, 0xd3, 0xa5, 0x62, 0x02, 0x55, 0x7b, 0x87],
};

pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
pub const IID_IXAPO: Guid = Guid {
    data1: 0xa410_b984,
    data2: 0x9839,
    data3: 0x4819,
    data4: [0xa0, 0xbe, 0x28, 0x56, 0xae, 0x6b, 0x3a, 0xdb],
};
pub const IID_IXAPO_PARAMETERS: Guid = Guid {
    data1: 0x26d9_5c66,
    data2: 0x80f2,
    data3: 0x499a,
    data4: [0xad, 0x54, 0x5a, 0xe7, 0xf0, 0x1c, 0x6d, 0x98],
};
pub const IID_IXAPO27: Guid = Guid {
    data1: 0xa90b_c001,
    data2: 0xe897,
    data3: 0xe897,
    data4: [0x55, 0xe4, 0x9e, 0x47, 0x00, 0x00, 0x00, 0x00],
};
pub const IID_IXAPO27_PARAMETERS: Guid = Guid {
    data1: 0xa90b_c001,
    data2: 0xe897,
    data3: 0xe897,
    data4: [0x55, 0xe4, 0x9e, 0x47, 0x00, 0x00, 0x00, 0x01],
};

#[derive(PartialEq, Eq)]
pub enum FxClass {
    Reverb,
    Eq,
    Echo,
    MasteringLimiter,
}

#[derive(PartialEq, Eq)]
pub enum CreateFxTarget {
    BuiltIn(FxClass),
    ExternalCoCreate,
}

#[derive(PartialEq, Eq)]
pub enum XapoInterface {
    Xapo,
    Parameters,
}

/// Port of the CLSID resolution in `CreateFX` (`xapofx.c`).
pub fn resolve_fx_class(clsid: &Guid) -> CreateFxTarget {
    if is_equal_guid(clsid, &CLSID_FX_REVERB27) || is_equal_guid(clsid, &CLSID_FX_REVERB) {
        CreateFxTarget::BuiltIn(FxClass::Reverb)
    } else if is_equal_guid(clsid, &CLSID_FX_EQ27) || is_equal_guid(clsid, &CLSID_FX_EQ) {
        CreateFxTarget::BuiltIn(FxClass::Eq)
    } else if is_equal_guid(clsid, &CLSID_FX_ECHO27) || is_equal_guid(clsid, &CLSID_FX_ECHO) {
        CreateFxTarget::BuiltIn(FxClass::Echo)
    } else if is_equal_guid(clsid, &CLSID_FX_MASTERING_LIMITER27)
        || is_equal_guid(clsid, &CLSID_FX_MASTERING_LIMITER)
    {
        CreateFxTarget::BuiltIn(FxClass::MasteringLimiter)
    } else {
        CreateFxTarget::ExternalCoCreate
    }
}

pub fn aggregation_gate(has_outer: bool) -> Result<(), u32> {
    if has_outer {
        Err(CLASS_E_NOAGGREGATION)
    } else {
        Ok(())
    }
}

/// Port of `xapocf_CreateInstance` (`xapo.c`) when `XAPOFX1_VER` is defined.
pub fn xapo_create_instance_class(clsid: &Guid, has_outer: bool) -> Result<FxClass, u32> {
    aggregation_gate(has_outer)?;
    if is_equal_guid(clsid, &CLSID_FX_REVERB) {
        Ok(FxClass::Reverb)
    } else if is_equal_guid(clsid, &CLSID_FX_EQ) {
        Ok(FxClass::Eq)
    } else if is_equal_guid(clsid, &CLSID_FX_ECHO) {
        Ok(FxClass::Echo)
    } else if is_equal_guid(clsid, &CLSID_FX_MASTERING_LIMITER) {
        Ok(FxClass::MasteringLimiter)
    } else {
        Err(E_INVALIDARG)
    }
}

pub fn xapo_cf_lock_server(_dolock: bool) -> u32 {
    S_OK
}

pub fn xapo_query_interface(riid: &Guid) -> Result<XapoInterface, u32> {
    if is_equal_guid(riid, &IID_IUNKNOWN)
        || is_equal_guid(riid, &IID_IXAPO)
        || is_equal_guid(riid, &IID_IXAPO27)
    {
        Ok(XapoInterface::Xapo)
    } else if is_equal_guid(riid, &IID_IXAPO_PARAMETERS)
        || is_equal_guid(riid, &IID_IXAPO27_PARAMETERS)
    {
        Ok(XapoInterface::Parameters)
    } else {
        Err(E_NOINTERFACE)
    }
}

pub fn calc_input_frames(_output_frames: u32) -> u32 {
    0
}

pub fn calc_output_frames(_input_frames: u32) -> u32 {
    0
}

pub fn get_registration_properties_status(hr: u32) -> u32 {
    if failed(hr) {
        hr
    } else {
        0
    }
}
