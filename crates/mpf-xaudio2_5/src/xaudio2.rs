pub const XAUDIO2_VER: u32 = 5;
pub const XAUDIO2_MAX_LOOP_COUNT: u32 = 254;
pub const XAUDIO2_LOOP_INFINITE: u32 = 255;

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

pub const CLSID_XAUDIO2: Guid = Guid {
    data1: 0x4c9b_6dde,
    data2: 0x6809,
    data3: 0x46e6,
    data4: [0xa2, 0x78, 0x9b, 0x6a, 0x97, 0x58, 0x86, 0x70],
};
pub const CLSID_AUDIO_VOLUME_METER: Guid = Guid {
    data1: 0x2139_e6da,
    data2: 0xc341,
    data3: 0x4774,
    data4: [0x9a, 0xc3, 0xb4, 0xe0, 0x26, 0x34, 0x7f, 0x64],
};
pub const CLSID_AUDIO_REVERB: Guid = Guid {
    data1: 0xd06d_f0d0,
    data2: 0x8518,
    data3: 0x441e,
    data4: [0x82, 0x2f, 0x54, 0x51, 0xd5, 0xc5, 0x95, 0xb8],
};
pub const CLSID_FX_REVERB: Guid = Guid {
    data1: 0x7d9a_ca56,
    data2: 0xcb68,
    data3: 0x4807,
    data4: [0xb6, 0x32, 0xb1, 0x37, 0x35, 0x2e, 0x85, 0x96],
};

pub const IID_IUNKNOWN: Guid = Guid {
    data1: 0,
    data2: 0,
    data3: 0,
    data4: [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
};
pub const IID_IXAUDIO2: Guid = Guid {
    data1: 0x8bcf_1f58,
    data2: 0x9fe7,
    data3: 0x4583,
    data4: [0x8a, 0xc6, 0xe2, 0xad, 0xc4, 0x65, 0xc8, 0xbb],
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

pub type HRESULT = u32;
pub const S_OK: HRESULT = 0;
pub const S_FALSE: HRESULT = 1;
pub const E_NOTIMPL: HRESULT = 0x8000_4001;
pub const E_NOINTERFACE: HRESULT = 0x8000_4002;
pub const E_INVALIDARG: HRESULT = 0x8007_0057;
pub const CLASS_E_NOAGGREGATION: HRESULT = 0x8004_0110;
pub const CLASS_E_CLASSNOTAVAILABLE: HRESULT = 0x8004_0111;
pub const XAUDIO2_E_INVALID_CALL: HRESULT = 0x8896_0001;

/// Port of the `FAILED` macro: a negative HRESULT.
pub fn failed(hr: HRESULT) -> bool {
    (hr as i32) < 0
}

#[derive(PartialEq, Eq)]
pub enum XapoClass {
    VolumeMeter,
    Reverb,
}

#[derive(PartialEq, Eq)]
pub enum ClassObject {
    XAudio2,
    Xapo(XapoClass),
}

/// Port of `DllGetClassObject`. The factory constructors ignore the requested interface ID.
pub fn class_object(rclsid: &Guid) -> Result<ClassObject, HRESULT> {
    if is_equal_guid(rclsid, &CLSID_XAUDIO2) {
        Ok(ClassObject::XAudio2)
    } else if is_equal_guid(rclsid, &CLSID_AUDIO_VOLUME_METER) {
        Ok(ClassObject::Xapo(XapoClass::VolumeMeter))
    } else if is_equal_guid(rclsid, &CLSID_AUDIO_REVERB) {
        Ok(ClassObject::Xapo(XapoClass::Reverb))
    } else {
        Err(CLASS_E_CLASSNOTAVAILABLE)
    }
}

/// Port of the `pOuter` check shared by the XAudio2 and XAPO class factories.
pub fn aggregation_gate(has_outer: bool) -> Result<(), HRESULT> {
    if has_outer {
        Err(CLASS_E_NOAGGREGATION)
    } else {
        Ok(())
    }
}

/// Port of the part of `XAudio2CF_CreateInstance` that runs before engine construction.
pub fn xaudio2_create_instance_gate(has_outer: bool) -> Result<(), HRESULT> {
    aggregation_gate(has_outer)
}

/// Port of the class dispatch in `xapocf_CreateInstance` for XAUDIO2_VER 5.
pub fn xapo_create_instance_class(clsid: &Guid, has_outer: bool) -> Result<XapoClass, HRESULT> {
    aggregation_gate(has_outer)?;
    if is_equal_guid(clsid, &CLSID_AUDIO_VOLUME_METER) {
        Ok(XapoClass::VolumeMeter)
    } else if is_equal_guid(clsid, &CLSID_AUDIO_REVERB) {
        Ok(XapoClass::Reverb)
    } else {
        Err(E_INVALIDARG)
    }
}

/// Port of the `FIXME` stub `XAudio2CF_LockServer`: the flag is ignored and `S_OK` returned.
pub fn xaudio2_cf_lock_server(_dolock: bool) -> HRESULT {
    S_OK
}

/// Port of the `FIXME` stub `xapocf_LockServer`: the flag is ignored and `S_OK` returned.
pub fn xapo_cf_lock_server(_dolock: bool) -> HRESULT {
    S_OK
}

#[derive(PartialEq, Eq)]
pub enum XapoInterface {
    Xapo,
    Parameters,
}

/// Port of `XAPOFX_QueryInterface`. The reference-count increment is not modelled.
pub fn xapo_query_interface(riid: &Guid) -> Result<XapoInterface, HRESULT> {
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

/// Port of `IXAudio2Impl_QueryInterface`: only `IUnknown` and `IXAudio2` are served.
pub fn xaudio2_query_interface(riid: &Guid) -> Result<(), HRESULT> {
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
pub fn get_registration_properties_status(hr: HRESULT) -> HRESULT {
    if failed(hr) {
        hr
    } else {
        0
    }
}

/// Callback table and mastering-voice latch from `IXAudio2Impl`.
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

    /// Reuses the first NULL or identical callback slot; otherwise appends one.
    pub fn register_for_callbacks(&mut self, callback: Option<usize>) -> HRESULT {
        for slot in self.callbacks.iter_mut() {
            if slot.is_none() || *slot == callback {
                *slot = callback;
                return S_OK;
            }
        }
        self.callbacks.push(callback);
        S_OK
    }

    /// Removes the first matching callback and shifts following non-NULL slots left.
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

    /// Sets the in-use latch once; subsequent mastering-voice creations fail.
    pub fn create_mastering_voice(&mut self) -> HRESULT {
        if self.mastering_in_use {
            return XAUDIO2_E_INVALID_CALL;
        }
        self.mastering_in_use = true;
        S_OK
    }
}
