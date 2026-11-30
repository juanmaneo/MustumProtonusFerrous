/// `EnumProtocolsA`, exported as a direct forward to `ws2_32.WSAEnumProtocolsA` in
/// `dlls/mswsock/mswsock.spec`.
///
/// Wine has no mswsock C body for this export; the spec forwards all three arguments unchanged and
/// returns the forwarded function's result. The protocol list and protocol-info buffer stay generic
/// here because this crate only models mswsock's forwarding behavior.
pub fn enum_protocols_a<P, B>(
    protocols: P,
    protocol_buffer: B,
    buffer_length: &mut u32,
    call: impl FnOnce(P, B, &mut u32) -> i32,
) -> i32 {
    call(protocols, protocol_buffer, buffer_length)
}

/// `EnumProtocolsW`, exported as a direct forward to `ws2_32.WSAEnumProtocolsW` in
/// `dlls/mswsock/mswsock.spec`.
pub fn enum_protocols_w<P, B>(
    protocols: P,
    protocol_buffer: B,
    buffer_length: &mut u32,
    call: impl FnOnce(P, B, &mut u32) -> i32,
) -> i32 {
    call(protocols, protocol_buffer, buffer_length)
}
