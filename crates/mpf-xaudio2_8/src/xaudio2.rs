pub const XAUDIO2_VER: u32 = 8;

pub const S_OK: u32 = 0;
pub const S_FALSE: u32 = 1;
pub const E_NOTIMPL: u32 = 0x8000_4001;
pub const E_NOINTERFACE: u32 = 0x8000_4002;
pub const E_INVALIDARG: u32 = 0x8007_0057;
pub const CLASS_E_NOAGGREGATION: u32 = 0x8004_0110;
pub const CLASS_E_CLASSNOTAVAILABLE: u32 = 0x8004_0111;
pub const XAUDIO2_E_INVALID_CALL: u32 = 0x8896_0001;

/// Port of the `FAILED` macro: a negative HRESULT.
pub fn failed(hr: u32) -> bool {
    (hr as i32) < 0
}

/// A COM GUID with the Windows field layout.
#[derive(PartialEq, Eq)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

/// Port of `IsEqualGUID`: all sixteen bytes must match.
pub fn is_equal_guid(a: &Guid, b: &Guid) -> bool {
    a == b
}

pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
pub const IID_IXAUDIO2: Guid = Guid {
    data1: 0x60d8_dac8,
    data2: 0x5aa1,
    data3: 0x4e8e,
    data4: [0xb5, 0x97, 0x2f, 0x5e, 0x28, 0x83, 0xd4, 0x84],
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

/// Port of the CLSID mapping in `CreateFX` (`xapofx.c`).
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

/// Port of the `pOuter` gate shared by the XAudio2 and XAPO factories.
pub fn aggregation_gate(has_outer: bool) -> Result<(), u32> {
    if has_outer {
        Err(CLASS_E_NOAGGREGATION)
    } else {
        Ok(())
    }
}

/// Port of `XAudio2CF_CreateInstance` up to object construction.
pub fn xaudio2_create_instance_gate(has_outer: bool) -> Result<(), u32> {
    aggregation_gate(has_outer)
}

/// Port of the `XAUDIO2_VER >= 8` class dispatch in `xapocf_CreateInstance`.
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

/// Port of the `FIXME` stub `XAudio2CF_LockServer`.
pub fn xaudio2_cf_lock_server(_dolock: bool) -> u32 {
    S_OK
}

/// Port of the `FIXME` stub `xapocf_LockServer`.
pub fn xapo_cf_lock_server(_dolock: bool) -> u32 {
    S_OK
}

/// Port of `XAPOFX_QueryInterface`, returning the interface represented by the output pointer.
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

/// Port of `IXAudio2Impl_QueryInterface`: only `IUnknown` and this version's `IXAudio2` are served.
pub fn xaudio2_query_interface(riid: &Guid) -> Result<(), u32> {
    if is_equal_guid(riid, &IID_IUNKNOWN) || is_equal_guid(riid, &IID_IXAUDIO2) {
        Ok(())
    } else {
        Err(E_NOINTERFACE)
    }
}

/// Port of `XAPOFX_CalcInputFrames`: the frame count is ignored and 0 is returned.
pub fn calc_input_frames(_output_frames: u32) -> u32 {
    0
}

/// Port of `XAPOFX_CalcOutputFrames`: the frame count is ignored and 0 is returned.
pub fn calc_output_frames(_input_frames: u32) -> u32 {
    0
}

/// Port of the return value of `XAPO_GetRegistrationProperties`.
pub fn get_registration_properties_status(hr: u32) -> u32 {
    if failed(hr) {
        hr
    } else {
        0
    }
}

/// Whether `CreateFX` calls `IXAPO_Initialize` for the provided initialization data.
pub fn should_initialize_fx(has_initdata: bool, initdata_bytes: u32) -> bool {
    has_initdata && initdata_bytes > 0
}

/// Port of the portable engine callback table and mastering-voice latch in `xaudio_dll.c`.
///
/// A callback is represented by its pointer value; `None` models a NULL callback slot.
#[derive(Default)]
pub struct Engine {
    callbacks: Vec<Option<usize>>,
    mastering_in_use: bool,
}

impl Engine {
    pub fn callbacks(&self) -> &[Option<usize>] {
        &self.callbacks
    }

    pub fn mastering_in_use(&self) -> bool {
        self.mastering_in_use
    }

    /// Reuses the first NULL or matching callback slot, otherwise appending one.
    pub fn register_for_callbacks(&mut self, callback: Option<usize>) -> u32 {
        for slot in self.callbacks.iter_mut() {
            if slot.is_none() || *slot == callback {
                *slot = callback;
                return S_OK;
            }
        }
        self.callbacks.push(callback);
        S_OK
    }

    /// Removes the first matching callback and shifts later non-NULL callbacks left.
    pub fn unregister_for_callbacks(&mut self, callback: Option<usize>) {
        let n = self.callbacks.len();
        let mut i = self
            .callbacks
            .iter()
            .position(|slot| *slot == callback)
            .unwrap_or(n);
        while i + 1 < n && self.callbacks[i + 1].is_some() {
            self.callbacks[i] = self.callbacks[i + 1];
            i += 1;
        }
        if i < n {
            self.callbacks[i] = None;
        }
    }

    /// The version 8 mastering-voice latch allows only one voice per engine.
    pub fn create_mastering_voice(&mut self) -> u32 {
        if self.mastering_in_use {
            return XAUDIO2_E_INVALID_CALL;
        }
        self.mastering_in_use = true;
        S_OK
    }
}
