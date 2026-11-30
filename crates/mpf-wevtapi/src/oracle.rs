/// Expected output of the headless Wine probe for deterministic `wevtapi` returns and the
/// `EvtGetChannelConfigProperty` log-path result. The values are gathered from the Rust models of
/// `EvtOpenSession`, `EvtOpenChannelConfig`, `EvtNextChannelPath`, `EvtSetChannelConfigProperty`,
/// `EvtClose`, `EvtNext`, and `EvtGetChannelConfigProperty`.
pub fn oracle_expected_output() -> String {
    const LAST_ERROR_SENTINEL: u32 = 0x1234_5678;
    const VARIANT_COUNT_SENTINEL: u32 = 0xdead_beef;

    let mut short_used = 0;
    let (short, _) = crate::get_channel_config_property_with_count(
        crate::LOG_FILE_PATH_PROPERTY,
        0,
        false,
        &mut short_used,
        VARIANT_COUNT_SENTINEL,
    );
    let mut used = 0;
    let (property, variant) = crate::get_channel_config_property_with_count(
        crate::LOG_FILE_PATH_PROPERTY,
        short_used,
        true,
        &mut used,
        VARIANT_COUNT_SENTINEL,
    );
    let variant = variant.expect("the probe uses the required property buffer size");
    let path_units = variant
        .string_val
        .strip_suffix(&[0])
        .unwrap_or(&variant.string_val);
    let path = String::from_utf16_lossy(path_units);

    let next = crate::evt_next();
    let untouched_channel_path_error = LAST_ERROR_SENTINEL;
    let untouched_property_error = property.last_error.unwrap_or(LAST_ERROR_SENTINEL);
    let short_error = short.last_error.expect("short property buffer fails");

    [
        format!(
            "open_session_null={}",
            (crate::evt_open_session() == crate::NULL_HANDLE) as u8
        ),
        format!(
            "open_channel_config={:08X}",
            crate::evt_open_channel_config()
        ),
        format!(
            "next_channel_path_ret={}",
            crate::evt_next_channel_path() as u8
        ),
        format!("next_channel_path_error={untouched_channel_path_error:08X}"),
        format!(
            "set_channel_config_property_ret={}",
            crate::evt_set_channel_config_property() as u8
        ),
        format!("close_ret={}", crate::evt_close() as u8),
        format!("next_ret={}", next.ret as u8),
        format!(
            "next_error={:08X}",
            next.last_error.expect("EvtNext sets last error")
        ),
        format!("channel_property_short_ret={}", short.ret as u8),
        format!("channel_property_short_error={short_error:08X}"),
        format!("channel_property_required={short_used}"),
        format!("channel_property_ret={}", property.ret as u8),
        format!("channel_property_success_error={untouched_property_error:08X}"),
        format!("channel_property_count={:08X}", variant.count),
        format!("channel_property_type={}", variant.variant_type),
        format!("channel_property_used={used}"),
        format!("channel_property_path={path}"),
    ]
    .join("\n")
}
