/// Connection quality information corresponding to Wine's `QOCINFO`.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QocInfo {
    /// Size of the structure in bytes.
    pub size: u32,
    /// Connection flags.
    pub flags: u32,
    /// Incoming speed.
    pub in_speed: u32,
    /// Outgoing speed.
    pub out_speed: u32,
}

/// Returns `true` without changing the optional quality information, as Wine does.
pub fn is_destination_reachable_a(_destination: Option<&[u8]>, _qoc: Option<&mut QocInfo>) -> bool {
    true
}

/// Returns `true` without changing the optional quality information, as Wine does.
pub fn is_destination_reachable_w(
    _destination: Option<&[u16]>,
    _qoc: Option<&mut QocInfo>,
) -> bool {
    true
}
