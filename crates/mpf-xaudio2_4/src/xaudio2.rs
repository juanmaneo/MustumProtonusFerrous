pub const XAUDIO2_VER: u32 = 4;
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
    data1: 0x0321_9e78,
    data2: 0x5bc3,
    data3: 0x44d1,
    data4: [0xb9, 0x2e, 0xf6, 0x3d, 0x89, 0xcc, 0x65, 0x26],
};
pub const CLSID_AUDIO_VOLUME_METER: Guid = Guid {
    data1: 0xc733_8b95,
    data2: 0x52b8,
    data3: 0x4542,
    data4: [0xaa, 0x79, 0x42, 0xeb, 0x01, 0x6c, 0x8c, 0x1c],
};
pub const CLSID_AUDIO_REVERB: Guid = Guid {
    data1: 0x8bb7_778b,
    data2: 0x645b,
    data3: 0x4475,
    data4: [0x9a, 0x73, 0x1d, 0xe3, 0x17, 0x0b, 0xd3, 0xaf],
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

/// Port of `DllGetClassObject`; the factory's `riid` is ignored by the C constructors.
pub fn class_object(rclsid: &Guid) -> Result<ClassObject, u32> {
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

/// Port of the shared `pOuter` check; true means `pOuter` is non-NULL.
pub fn aggregation_gate(has_outer: bool) -> Result<(), u32> {
    if has_outer {
        Err(CLASS_E_NOAGGREGATION)
    } else {
        Ok(())
    }
}

/// Port of the part of `XAudio2CF_CreateInstance` before the engine is built.
pub fn xaudio2_create_instance_gate(has_outer: bool) -> Result<(), u32> {
    aggregation_gate(has_outer)
}

/// Port of the XAPO class dispatch in `xapocf_CreateInstance` for versions 3 and 4.
pub fn xapo_create_instance_class(clsid: &Guid, has_outer: bool) -> Result<XapoClass, u32> {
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
pub fn xaudio2_cf_lock_server(_dolock: bool) -> u32 {
    S_OK
}

/// Port of the `FIXME` stub `xapocf_LockServer`: the flag is ignored and `S_OK` returned.
pub fn xapo_cf_lock_server(_dolock: bool) -> u32 {
    S_OK
}

#[derive(PartialEq, Eq)]
pub enum XapoInterface {
    Xapo,
    Parameters,
}

/// Port of `XAPOFX_QueryInterface`; returned pointers and reference counts are not modelled.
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

/// Port of `IXAudio2Impl_QueryInterface`: serves only `IUnknown` and `IXAudio2`.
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

/// Callback-table and mastering-voice latch behavior from `IXAudio2Impl`.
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

    /// Reuses the first NULL or duplicate callback slot, otherwise appending a new slot.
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

    /// Removes a callback by shifting following non-NULL entries and clearing the vacated slot.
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

    /// Models the single-mastering-voice latch; the effect chain and FAudio result are omitted.
    pub fn create_mastering_voice(&mut self) -> u32 {
        if self.mastering_in_use {
            return XAUDIO2_E_INVALID_CALL;
        }
        self.mastering_in_use = true;
        S_OK
    }
}
