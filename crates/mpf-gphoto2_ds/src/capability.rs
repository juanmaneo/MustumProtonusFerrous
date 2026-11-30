//! Portable `GPHOTO2_SaneCapability` behavior from `capability.c`.

use crate::{
    TWCC_BADVALUE, TWCC_CAPBADOPERATION, TWCC_CAPUNSUPPORTED, TWCC_SUCCESS, TWON_DONTCARE16,
    TWON_ONEVALUE, TWPF_CHOCOLATE, TWPF_VANILLA, TWPT_RGB, TWSX_NATIVE, TWUN_INCHES, TWUN_PIXELS,
};

pub const MSG_GET: u16 = 0x0001;
pub const MSG_GETCURRENT: u16 = 0x0002;
pub const MSG_GETDEFAULT: u16 = 0x0003;
pub const MSG_SET: u16 = 0x0006;
pub const MSG_RESET: u16 = 0x0007;

pub const CAP_XFERCOUNT: u16 = 0x0001;
pub const ICAP_COMPRESSION: u16 = 0x0100;
pub const ICAP_PIXELTYPE: u16 = 0x0101;
pub const ICAP_UNITS: u16 = 0x0102;
pub const ICAP_XFERMECH: u16 = 0x0103;
pub const ICAP_IMAGEFILEFORMAT: u16 = 0x110c;
pub const ICAP_TILES: u16 = 0x111b;
pub const ICAP_PIXELFLAVOR: u16 = 0x111f;
pub const ICAP_BITDEPTH: u16 = 0x112b;

pub const TWON_ENUMERATION: u16 = 4;
pub const TWTY_UINT16: u16 = 4;
pub const TWTY_UINT32: u16 = 5;

/// `TW_CAPABILITY.ConType` and the relevant input container payload.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Container {
    /// A zero ConType, with no value supplied by the caller.
    None,
    OneValue {
        item_type: u16,
        item: u32,
    },
    Enumeration16 {
        values: Vec<u16>,
        current_index: u32,
        default_index: u32,
    },
    Other(u16),
}

impl Container {
    pub fn con_type(&self) -> u16 {
        match self {
            Self::None => 0,
            Self::OneValue { .. } => TWON_ONEVALUE,
            Self::Enumeration16 { .. } => TWON_ENUMERATION,
            Self::Other(value) => *value,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityAction {
    Get,
    Set,
    GetCurrent,
    GetDefault,
    Reset,
    Other(u16),
}

impl CapabilityAction {
    pub const fn from_message(message: u16) -> Self {
        match message {
            MSG_GET => Self::Get,
            MSG_SET => Self::Set,
            MSG_GETCURRENT => Self::GetCurrent,
            MSG_GETDEFAULT => Self::GetDefault,
            MSG_RESET => Self::Reset,
            other => Self::Other(other),
        }
    }

    pub const fn message(self) -> u16 {
        match self {
            Self::Get => MSG_GET,
            Self::Set => MSG_SET,
            Self::GetCurrent => MSG_GETCURRENT,
            Self::GetDefault => MSG_GETDEFAULT,
            Self::Reset => MSG_RESET,
            Self::Other(value) => value,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityInput {
    pub cap: u16,
    pub action: CapabilityAction,
    pub container: Container,
    pub output: Option<CapabilityOutput>,
}

impl CapabilityInput {
    pub fn new(cap: u16, action: CapabilityAction, container: Container) -> Self {
        Self {
            cap,
            action,
            container,
            output: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapabilityOutput {
    OneValue {
        item_type: u16,
        item: u32,
    },
    Enumeration16 {
        values: Vec<u16>,
        current_index: u32,
        default_index: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CapabilityResult {
    /// Condition code returned by `GPHOTO2_SaneCapability`.
    pub condition_code: u16,
    pub output: Option<CapabilityOutput>,
    pub transfer_mechanism: u32,
    pub pixel_type: u16,
    pub pixel_flavor: u16,
}

fn one16(value: u16) -> CapabilityOutput {
    CapabilityOutput::OneValue {
        item_type: TWTY_UINT16,
        item: value as u32,
    }
}

fn one32(value: u32) -> CapabilityOutput {
    CapabilityOutput::OneValue {
        item_type: TWTY_UINT32,
        item: value,
    }
}

fn input_value(container: &Container) -> Option<u32> {
    match container {
        Container::OneValue { item, .. } => Some(*item),
        _ => None,
    }
}

/// Applies one `GPHOTO2_SaneCapability` action, including its non-standard
/// success/no-op behavior for unsupported containers and resets.
pub fn capability(
    cap: u16,
    action: CapabilityAction,
    container: Container,
    transfer_mechanism: u32,
    pixel_type: u16,
    pixel_flavor: u16,
) -> CapabilityResult {
    let mut result = CapabilityResult {
        condition_code: TWCC_SUCCESS,
        output: None,
        transfer_mechanism,
        pixel_type,
        pixel_flavor,
    };

    let unsupported = unsupported_capability(cap);
    if unsupported {
        result.condition_code = TWCC_CAPUNSUPPORTED;
        return result;
    }

    match cap {
        CAP_XFERCOUNT | ICAP_COMPRESSION => {}
        ICAP_XFERMECH => match action {
            CapabilityAction::Get => result.output = Some(one32(transfer_mechanism)),
            CapabilityAction::Set => {
                if let Some(value) = input_value(&container) {
                    result.transfer_mechanism = value;
                }
            }
            CapabilityAction::GetCurrent => result.output = Some(one32(transfer_mechanism)),
            CapabilityAction::GetDefault => result.output = Some(one32(TWSX_NATIVE)),
            CapabilityAction::Reset => result.transfer_mechanism = TWSX_NATIVE,
            CapabilityAction::Other(_) => {}
        },
        ICAP_PIXELTYPE => match action {
            CapabilityAction::Get => {
                if matches!(container.con_type(), TWON_DONTCARE16 | TWON_ONEVALUE) {
                    result.output = Some(one16(pixel_type));
                } else {
                    result.condition_code = TWCC_CAPBADOPERATION;
                }
            }
            CapabilityAction::Set => {
                if let Some(value) = input_value(&container) {
                    result.pixel_type = value as u16;
                }
                // Enumerations are read for tracing in C, but don't change the
                // current pixel type and still return TWCC_SUCCESS.
            }
            CapabilityAction::GetCurrent => result.output = Some(one16(pixel_type)),
            CapabilityAction::GetDefault => result.output = Some(one16(TWPT_RGB)),
            CapabilityAction::Reset => result.pixel_type = TWPT_RGB,
            CapabilityAction::Other(_) => {}
        },
        ICAP_PIXELFLAVOR => match action {
            CapabilityAction::Get => match container.con_type() {
                TWON_DONTCARE16 | TWON_ONEVALUE => result.output = Some(one16(TWPF_CHOCOLATE)),
                0 => {
                    result.output = Some(CapabilityOutput::Enumeration16 {
                        values: vec![TWPF_CHOCOLATE, TWPF_VANILLA],
                        current_index: 1,
                        default_index: 1,
                    });
                }
                _ => result.condition_code = TWCC_BADVALUE,
            },
            CapabilityAction::Set => {
                if let Some(value) = input_value(&container) {
                    result.pixel_flavor = value as u16;
                }
            }
            CapabilityAction::GetCurrent => result.output = Some(one16(pixel_flavor)),
            CapabilityAction::GetDefault => result.output = Some(one16(TWPF_CHOCOLATE)),
            // Wine's reset case is an empty `break`; it preserves the value.
            CapabilityAction::Reset | CapabilityAction::Other(_) => {}
        },
        ICAP_BITDEPTH => match action {
            CapabilityAction::Get => {
                if matches!(container.con_type(), TWON_DONTCARE16 | TWON_ONEVALUE) {
                    result.output = Some(one16(24));
                }
            }
            CapabilityAction::Set => match input_value(&container) {
                Some(value) if value as u16 != 24 => result.condition_code = TWCC_BADVALUE,
                Some(_) => {}
                None if matches!(container, Container::Enumeration16 { .. }) => {}
                None => {}
            },
            CapabilityAction::GetCurrent | CapabilityAction::GetDefault => {
                result.output = Some(one16(24))
            }
            CapabilityAction::Reset | CapabilityAction::Other(_) => {}
        },
        ICAP_UNITS => match action {
            CapabilityAction::Get => {
                if matches!(container.con_type(), TWON_DONTCARE16 | TWON_ONEVALUE) {
                    result.output = Some(one16(TWUN_PIXELS));
                }
            }
            CapabilityAction::Set => {}
            CapabilityAction::GetCurrent => result.output = Some(one16(TWUN_INCHES)),
            CapabilityAction::GetDefault => result.output = Some(one16(TWUN_PIXELS)),
            CapabilityAction::Reset | CapabilityAction::Other(_) => {}
        },
        _ => result.condition_code = TWRC_FAILURE_AS_CONDITION,
    }
    result
}

// GPHOTO2_SaneCapability returns TWRC_FAILURE for an unknown Cap, not a TWCC.
const TWRC_FAILURE_AS_CONDITION: u16 = 1;

fn unsupported_capability(cap: u16) -> bool {
    // Directly transcribed from the unsupported-capability switch in capability.c.
    const UNSUPPORTED: &[u16] = &[
        0x1022, 0x1018, 0x1019, 0x1201, 0x1202, 0x1150, 0x1151, 0x1134, 0x1152, 0x1136, 0x101a,
        0x101b, 0x101c, 0x1010, 0x101d, 0x101e, 0x1137, 0x1138, 0x1139, 0x113a, 0x113b, 0x113c,
        0x113d, 0x1006, 0x1005, 0x1106, 0x1108, 0x1120, 0x1126, 0x1128, 0x1127, 0x112a, 0x100f,
        0x101f, 0x1024, 0x1105, 0x1146, 0x1147, 0x110d, 0x111e, 0x1148, 0x1149, 0x1112, 0x1111,
        0x113e, 0x1026, 0x1027, 0x1028, 0x1029, 0x102a, 0x102b, 0x1000, 0x1001, 0x1004, 0x1100,
        0x1101, 0x1103, 0x110a, 0x1110, 0x1121, 0x1113, 0x1124, 0x1125, 0x112c, 0x111c, 0x1104,
        0x1109, 0x1123, 0x102c, 0x1114, 0x111a, 0x1122, 0x1007, 0x1008, 0x102d, 0x1002, 0x1003,
        0x102e, 0x1009, 0x102f, 0x100d, 0x1030, 0x100a, 0x113f, 0x1140, 0x1141, 0x1142, 0x1143,
        0x1144, 0x1145, 0x1032, 0x1033, 0x1034, 0x1116, 0x1118, 0x1117, 0x1119, 0x112d, 0x1021,
        0x1014, 0x100b, 0x110c, 0x111b,
    ];
    UNSUPPORTED.contains(&cap)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::TWSX_MEMORY;

    #[test]
    fn capability_unknown_returns_failure_code_as_condition() {
        assert_eq!(
            capability(0xffff, CapabilityAction::Get, Container::None, 2, 2, 0).condition_code,
            1
        );
    }

    #[test]
    fn capability_container_type_values_match_twain() {
        assert_eq!(TWON_ONEVALUE, 5);
        assert_eq!(TWON_ENUMERATION, 4);
        assert_eq!(TWTY_UINT16, 4);
        assert_eq!(TWTY_UINT32, 5);
        assert_eq!(Container::None.con_type(), 0);
        assert_eq!(
            Container::OneValue {
                item_type: TWTY_UINT16,
                item: 1
            }
            .con_type(),
            TWON_ONEVALUE
        );
        assert_eq!(
            Container::Enumeration16 {
                values: vec![],
                current_index: 0,
                default_index: 0
            }
            .con_type(),
            TWON_ENUMERATION
        );
        assert_eq!(Container::Other(17).con_type(), 17);
    }

    #[test]
    fn action_message_round_trips_known_and_unknown_messages() {
        for message in [
            MSG_GET,
            MSG_SET,
            MSG_GETCURRENT,
            MSG_GETDEFAULT,
            MSG_RESET,
            0xeeee,
        ] {
            assert_eq!(CapabilityAction::from_message(message).message(), message);
        }
    }

    #[test]
    fn unsupported_and_recognized_noop_capabilities_are_distinct() {
        let unsupported = capability(
            0x1022,
            CapabilityAction::Get,
            Container::None,
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(unsupported.condition_code, TWCC_CAPUNSUPPORTED);
        assert_eq!(unsupported.output, None);

        for cap in [CAP_XFERCOUNT, ICAP_COMPRESSION] {
            let noop = capability(
                cap,
                CapabilityAction::Get,
                Container::None,
                TWSX_MEMORY,
                TWPT_RGB,
                TWPF_CHOCOLATE,
            );
            assert_eq!(noop.condition_code, TWCC_SUCCESS);
            assert_eq!(noop.output, None);
        }
    }

    #[test]
    fn pixel_type_flavor_bit_depth_and_units_cover_valid_gets_and_ignored_sets() {
        let pixel_type_other = capability(
            ICAP_PIXELTYPE,
            CapabilityAction::Other(MSG_GET),
            Container::None,
            TWSX_MEMORY,
            7,
            TWPF_CHOCOLATE,
        );
        assert_eq!(pixel_type_other.pixel_type, 7);
        assert_eq!(pixel_type_other.output, None);

        let flavor_ignored_set = capability(
            ICAP_PIXELFLAVOR,
            CapabilityAction::Set,
            Container::Enumeration16 {
                values: vec![TWPF_CHOCOLATE, TWPF_VANILLA],
                current_index: 1,
                default_index: 0,
            },
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(flavor_ignored_set.pixel_flavor, TWPF_CHOCOLATE);
        assert_eq!(flavor_ignored_set.condition_code, TWCC_SUCCESS);

        for container in [
            Container::OneValue {
                item_type: TWTY_UINT16,
                item: 0,
            },
            Container::Other(TWON_DONTCARE16),
        ] {
            let bit_depth = capability(
                ICAP_BITDEPTH,
                CapabilityAction::Get,
                container.clone(),
                TWSX_MEMORY,
                TWPT_RGB,
                TWPF_CHOCOLATE,
            );
            assert_eq!(bit_depth.output, Some(one16(24)));
            let units = capability(
                ICAP_UNITS,
                CapabilityAction::Get,
                container,
                TWSX_MEMORY,
                TWPT_RGB,
                TWPF_CHOCOLATE,
            );
            assert_eq!(units.output, Some(one16(TWUN_PIXELS)));
        }
    }

    #[test]
    fn transfer_mechanism_set_requires_one_value_and_get_default_is_native() {
        let set = capability(
            ICAP_XFERMECH,
            CapabilityAction::Set,
            Container::OneValue {
                item_type: TWTY_UINT16,
                item: TWSX_MEMORY + 9,
            },
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(set.transfer_mechanism, TWSX_MEMORY + 9);

        let ignored = capability(
            ICAP_XFERMECH,
            CapabilityAction::Set,
            Container::Enumeration16 {
                values: vec![0, 1],
                current_index: 0,
                default_index: 0,
            },
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(ignored.transfer_mechanism, TWSX_MEMORY);

        let default = capability(
            ICAP_XFERMECH,
            CapabilityAction::GetDefault,
            Container::None,
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(default.output, Some(one32(TWSX_NATIVE)));
        let other = capability(
            ICAP_XFERMECH,
            CapabilityAction::Other(MSG_GET),
            Container::None,
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(other.output, None);
    }

    #[test]
    fn pixel_type_get_validates_container_and_set_truncates_to_uint16() {
        let bad_container = capability(
            ICAP_PIXELTYPE,
            CapabilityAction::Get,
            Container::Enumeration16 {
                values: vec![TWPT_RGB],
                current_index: 0,
                default_index: 0,
            },
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(bad_container.condition_code, TWCC_CAPBADOPERATION);
        assert_eq!(bad_container.output, None);

        let set = capability(
            ICAP_PIXELTYPE,
            CapabilityAction::Set,
            Container::OneValue {
                item_type: TWTY_UINT32,
                item: 0x1_0003,
            },
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(set.pixel_type, 3);

        for (action, expected) in [
            (CapabilityAction::GetDefault, TWPT_RGB),
            (CapabilityAction::GetCurrent, TWPT_RGB),
        ] {
            let output = capability(
                ICAP_PIXELTYPE,
                action,
                Container::None,
                TWSX_MEMORY,
                TWPT_RGB,
                TWPF_CHOCOLATE,
            );
            assert_eq!(output.output, Some(one16(expected)));
        }
        assert_eq!(
            capability(
                ICAP_PIXELTYPE,
                CapabilityAction::Reset,
                Container::None,
                TWSX_MEMORY,
                99,
                TWPF_CHOCOLATE,
            )
            .pixel_type,
            TWPT_RGB
        );
    }

    #[test]
    fn pixel_flavor_bad_containers_fail_but_reset_and_other_preserve_value() {
        let bad = capability(
            ICAP_PIXELFLAVOR,
            CapabilityAction::Get,
            Container::Other(17),
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_VANILLA,
        );
        assert_eq!(bad.condition_code, TWCC_BADVALUE);
        assert_eq!(bad.output, None);

        let set = capability(
            ICAP_PIXELFLAVOR,
            CapabilityAction::Set,
            Container::OneValue {
                item_type: TWTY_UINT16,
                item: TWPF_VANILLA as u32,
            },
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(set.pixel_flavor, TWPF_VANILLA);

        for action in [CapabilityAction::Reset, CapabilityAction::Other(MSG_SET)] {
            let result = capability(
                ICAP_PIXELFLAVOR,
                action,
                Container::None,
                TWSX_MEMORY,
                TWPT_RGB,
                TWPF_VANILLA,
            );
            assert_eq!(result.pixel_flavor, TWPF_VANILLA);
        }
    }

    #[test]
    fn bit_depth_and_units_keep_source_specific_container_and_set_rules() {
        let bit_depth_bad_container = capability(
            ICAP_BITDEPTH,
            CapabilityAction::Get,
            Container::Other(8),
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(bit_depth_bad_container.condition_code, TWCC_SUCCESS);
        assert_eq!(bit_depth_bad_container.output, None);

        let bit_depth_bad_value = capability(
            ICAP_BITDEPTH,
            CapabilityAction::Set,
            Container::OneValue {
                item_type: TWTY_UINT16,
                item: 8,
            },
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(bit_depth_bad_value.condition_code, TWCC_BADVALUE);
        for action in [CapabilityAction::GetCurrent, CapabilityAction::GetDefault] {
            let result = capability(
                ICAP_BITDEPTH,
                action,
                Container::None,
                TWSX_MEMORY,
                TWPT_RGB,
                TWPF_CHOCOLATE,
            );
            assert_eq!(result.output, Some(one16(24)));
        }

        let units = capability(
            ICAP_UNITS,
            CapabilityAction::Get,
            Container::Other(2),
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(units.condition_code, TWCC_SUCCESS);
        assert_eq!(units.output, None);
        let current_units = capability(
            ICAP_UNITS,
            CapabilityAction::GetCurrent,
            Container::None,
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(current_units.output, Some(one16(TWUN_INCHES)));
        let default_units = capability(
            ICAP_UNITS,
            CapabilityAction::GetDefault,
            Container::None,
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(default_units.output, Some(one16(TWUN_PIXELS)));
    }

    #[test]
    fn capability_get_variants_and_container_noops_match_source_rules() {
        let one_value = Container::OneValue {
            item_type: TWTY_UINT16,
            item: 0,
        };
        let transfer = capability(
            ICAP_XFERMECH,
            CapabilityAction::GetCurrent,
            one_value.clone(),
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_VANILLA,
        );
        assert_eq!(transfer.output, Some(one32(TWSX_MEMORY)));

        let pixel_type = capability(
            ICAP_PIXELTYPE,
            CapabilityAction::Get,
            one_value.clone(),
            TWSX_MEMORY,
            7,
            TWPF_VANILLA,
        );
        assert_eq!(pixel_type.output, Some(one16(7)));
        let dont_care_pixel = capability(
            ICAP_PIXELTYPE,
            CapabilityAction::Get,
            Container::Other(TWON_DONTCARE16),
            TWSX_MEMORY,
            7,
            TWPF_VANILLA,
        );
        assert_eq!(dont_care_pixel.output, Some(one16(7)));

        let flavor_one_value = capability(
            ICAP_PIXELFLAVOR,
            CapabilityAction::Get,
            one_value,
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_VANILLA,
        );
        assert_eq!(flavor_one_value.output, Some(one16(TWPF_CHOCOLATE)));
        let flavor_none = capability(
            ICAP_PIXELFLAVOR,
            CapabilityAction::Get,
            Container::None,
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_VANILLA,
        );
        assert!(matches!(
            flavor_none.output,
            Some(CapabilityOutput::Enumeration16 { .. })
        ));
        let pixel_none = capability(
            ICAP_PIXELTYPE,
            CapabilityAction::Get,
            Container::None,
            TWSX_MEMORY,
            7,
            TWPF_VANILLA,
        );
        assert_eq!(pixel_none.output, None);
        assert_eq!(pixel_none.condition_code, TWCC_CAPBADOPERATION);

        let flavor_current = capability(
            ICAP_PIXELFLAVOR,
            CapabilityAction::GetCurrent,
            Container::None,
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_VANILLA,
        );
        assert_eq!(flavor_current.output, Some(one16(TWPF_VANILLA)));
        let flavor_default = capability(
            ICAP_PIXELFLAVOR,
            CapabilityAction::GetDefault,
            Container::None,
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_VANILLA,
        );
        assert_eq!(flavor_default.output, Some(one16(TWPF_CHOCOLATE)));

        let ignored_set = capability(
            ICAP_PIXELTYPE,
            CapabilityAction::Set,
            Container::Enumeration16 {
                values: vec![1, 2],
                current_index: 1,
                default_index: 0,
            },
            TWSX_MEMORY,
            7,
            TWPF_CHOCOLATE,
        );
        assert_eq!(ignored_set.pixel_type, 7);
        assert_eq!(ignored_set.condition_code, TWCC_SUCCESS);
    }

    #[test]
    fn bit_depth_and_units_accept_expected_sets_and_keep_noop_actions() {
        for container in [
            Container::OneValue {
                item_type: TWTY_UINT16,
                item: 24,
            },
            Container::Enumeration16 {
                values: vec![8, 24],
                current_index: 0,
                default_index: 1,
            },
            Container::None,
        ] {
            let result = capability(
                ICAP_BITDEPTH,
                CapabilityAction::Set,
                container,
                TWSX_MEMORY,
                TWPT_RGB,
                TWPF_CHOCOLATE,
            );
            assert_eq!(result.condition_code, TWCC_SUCCESS);
        }

        for container in [Container::None, Container::Other(99)] {
            let result = capability(
                ICAP_BITDEPTH,
                CapabilityAction::Get,
                container,
                TWSX_MEMORY,
                TWPT_RGB,
                TWPF_CHOCOLATE,
            );
            assert_eq!(result.output, None);
            assert_eq!(result.condition_code, TWCC_SUCCESS);
        }

        let units_set = capability(
            ICAP_UNITS,
            CapabilityAction::Set,
            Container::OneValue {
                item_type: TWTY_UINT16,
                item: TWUN_INCHES as u32,
            },
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(units_set.condition_code, TWCC_SUCCESS);
        assert_eq!(units_set.output, None);
        assert_eq!(units_set.transfer_mechanism, TWSX_MEMORY);

        let compression = capability(
            ICAP_COMPRESSION,
            CapabilityAction::Other(0xbeef),
            Container::Other(3),
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_CHOCOLATE,
        );
        assert_eq!(compression.condition_code, TWCC_SUCCESS);

        for (cap, action) in [
            (ICAP_BITDEPTH, CapabilityAction::Reset),
            (ICAP_BITDEPTH, CapabilityAction::Other(0xffff)),
            (ICAP_UNITS, CapabilityAction::Reset),
            (ICAP_UNITS, CapabilityAction::Other(0xffff)),
        ] {
            let result = capability(
                cap,
                action,
                Container::None,
                TWSX_MEMORY,
                TWPT_RGB,
                TWPF_CHOCOLATE,
            );
            assert_eq!(result.condition_code, TWCC_SUCCESS);
            assert_eq!(result.output, None);
        }

        let flavor_twain_enumeration = capability(
            ICAP_PIXELFLAVOR,
            CapabilityAction::Get,
            Container::Enumeration16 {
                values: vec![TWPF_CHOCOLATE, TWPF_VANILLA],
                current_index: 1,
                default_index: 1,
            },
            TWSX_MEMORY,
            TWPT_RGB,
            TWPF_VANILLA,
        );
        assert_eq!(flavor_twain_enumeration.condition_code, TWCC_BADVALUE);
        assert_eq!(flavor_twain_enumeration.output, None);
    }
}
