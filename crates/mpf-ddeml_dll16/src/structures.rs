/// Win16 `CONVCONTEXT16` layout from `ddeml.dll16/ddeml.c`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConvContext16 {
    pub cb: u16,
    pub flags: u16,
    pub country_id: u16,
    pub code_page: i16,
    pub lang_id: u32,
    pub security: u32,
}

/// Win32 `CONVCONTEXT` fields used by the Win16 thunk.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConvContext32 {
    pub cb: u32,
    pub flags: u32,
    pub country_id: u32,
    pub code_page: i32,
    pub lang_id: u32,
    pub security: u32,
}

/// Maps the fields of a 16-bit context to a 32-bit `CONVCONTEXT`.
pub fn map_16_to_32(source: &ConvContext16) -> ConvContext32 {
    ConvContext32 {
        cb: core::mem::size_of::<ConvContext32>() as u32,
        flags: u32::from(source.flags),
        country_id: u32::from(source.country_id),
        code_page: i32::from(source.code_page),
        lang_id: source.lang_id,
        security: source.security,
    }
}

/// Maps a 32-bit `CONVCONTEXT` to the Win16 layout, truncating 32-bit fields as C casts do.
pub fn map_32_to_16(source: &ConvContext32) -> ConvContext16 {
    ConvContext16 {
        cb: core::mem::size_of::<ConvContext16>() as u16,
        flags: source.flags as u16,
        country_id: source.country_id as u16,
        code_page: source.code_page as i16,
        lang_id: source.lang_id,
        security: source.security,
    }
}

/// The Win16 `CONVINFO16` fields copied by `DdeQueryConvInfo16`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConvInfo16 {
    pub cb: u32,
    pub user: u32,
    pub conv_partner: u32,
    pub service_partner: u32,
    pub service_request: u32,
    pub topic: u32,
    pub item: u32,
    pub format: u16,
    pub ty: u16,
    pub status: u16,
    pub conv_state: u16,
    pub last_error: u16,
    pub conv_list: u32,
    pub conv_context: ConvContext16,
}

/// The Win32 fields returned by DDEML and copied into `CONVINFO16`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ConvInfo32 {
    pub user: u32,
    pub conv_partner: u32,
    pub service_partner: u32,
    pub service_request: u32,
    pub topic: u32,
    pub item: u32,
    pub format: u16,
    pub ty: u16,
    pub status: u16,
    pub conv_state: u16,
    pub last_error: u16,
    pub conv_list: u32,
    pub conv_context: ConvContext32,
}

impl ConvInfo16 {
    /// Projects a successful 32-bit query into the Win16 result structure.
    /// The caller-supplied `cb` is retained, matching the C wrapper.
    pub fn from_32(source: &ConvInfo32, cb: u32) -> Self {
        Self {
            cb,
            user: source.user,
            conv_partner: source.conv_partner,
            service_partner: source.service_partner,
            service_request: source.service_request,
            topic: source.topic,
            item: source.item,
            format: source.format,
            ty: source.ty,
            status: source.status,
            conv_state: source.conv_state,
            last_error: source.last_error,
            conv_list: source.conv_list,
            conv_context: map_32_to_16(&source.conv_context),
        }
    }
}
