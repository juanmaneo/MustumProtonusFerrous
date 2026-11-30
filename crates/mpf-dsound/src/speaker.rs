//! The speaker configuration to channel mask mapping from dlls/dsound/primary.c, with the
//! DSSPEAKER and SPEAKER values that it uses.

pub const DSSPEAKER_HEADPHONE: u32 = 1;
pub const DSSPEAKER_MONO: u32 = 2;
pub const DSSPEAKER_QUAD: u32 = 3;
pub const DSSPEAKER_STEREO: u32 = 4;
pub const DSSPEAKER_SURROUND: u32 = 5;
pub const DSSPEAKER_5POINT1_BACK: u32 = 6;
pub const DSSPEAKER_7POINT1_WIDE: u32 = 7;
pub const DSSPEAKER_5POINT1_SURROUND: u32 = 9;
pub const DSSPEAKER_7POINT1_SURROUND: u32 = 8;

pub const SPEAKER_FRONT_LEFT: u32 = 0x0000_0001;
pub const SPEAKER_FRONT_RIGHT: u32 = 0x0000_0002;
pub const SPEAKER_FRONT_CENTER: u32 = 0x0000_0004;
pub const SPEAKER_LOW_FREQUENCY: u32 = 0x0000_0008;
pub const SPEAKER_BACK_LEFT: u32 = 0x0000_0010;
pub const SPEAKER_BACK_RIGHT: u32 = 0x0000_0020;
pub const SPEAKER_FRONT_LEFT_OF_CENTER: u32 = 0x0000_0040;
pub const SPEAKER_FRONT_RIGHT_OF_CENTER: u32 = 0x0000_0080;
pub const SPEAKER_SIDE_LEFT: u32 = 0x0000_0200;
pub const SPEAKER_SIDE_RIGHT: u32 = 0x0000_0400;

/// KSAUDIO_SPEAKER_5POINT1 from ksmedia.h: the six speakers of 5.1 with no side channels.
pub const KSAUDIO_SPEAKER_5POINT1: u32 = SPEAKER_FRONT_LEFT
    | SPEAKER_FRONT_RIGHT
    | SPEAKER_FRONT_CENTER
    | SPEAKER_LOW_FREQUENCY
    | SPEAKER_BACK_LEFT
    | SPEAKER_BACK_RIGHT;

/// The speaker positions computed by DSOUND_ParseSpeakerConfig.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpeakerLayout {
    pub angles: [f32; 8],
    pub channels: [u32; 8],
    pub num_speakers: usize,
    pub lfe_channel: i32,
}

fn degrees_to_radians(degrees: f64) -> f32 {
    (std::f64::consts::PI / 180.0 * degrees) as f32
}

/// Implements DSOUND_ParseSpeakerConfig. The low byte selects the layout. An unknown value
/// leaves the caller's existing device layout untouched, represented here by `None`.
pub fn parse_speaker_config(speaker_config: u32) -> Option<SpeakerLayout> {
    let (angles, channels, num_speakers, lfe_channel) = match speaker_config & 0xff {
        DSSPEAKER_MONO => ([0.0; 8], [0; 8], 1, -1),
        DSSPEAKER_STEREO | DSSPEAKER_HEADPHONE => (
            [-90.0, 90.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [0, 1, 0, 0, 0, 0, 0, 0],
            2,
            -1,
        ),
        DSSPEAKER_QUAD => (
            [-135.0, -45.0, 45.0, 135.0, 0.0, 0.0, 0.0, 0.0],
            [2, 0, 1, 3, 0, 0, 0, 0],
            4,
            -1,
        ),
        DSSPEAKER_5POINT1_BACK => (
            [-135.0, -45.0, 0.0, 45.0, 135.0, 9999.0, 0.0, 0.0],
            [4, 0, 2, 1, 5, 3, 0, 0],
            6,
            3,
        ),
        DSSPEAKER_5POINT1_SURROUND => (
            [-90.0, -30.0, 0.0, 30.0, 90.0, 9999.0, 0.0, 0.0],
            [4, 0, 2, 1, 5, 3, 0, 0],
            6,
            3,
        ),
        DSSPEAKER_7POINT1_WIDE => (
            [-135.0, -45.0, 0.0, 45.0, 135.0, -10.0, 10.0, 9999.0],
            [4, 0, 2, 1, 5, 6, 7, 3],
            8,
            3,
        ),
        DSSPEAKER_7POINT1_SURROUND => (
            [-135.0, -45.0, 0.0, 45.0, 135.0, -90.0, 90.0, 9999.0],
            [4, 0, 2, 1, 5, 6, 7, 3],
            8,
            3,
        ),
        _ => return None,
    };

    let mut layout = SpeakerLayout {
        angles: [0.0; 8],
        channels,
        num_speakers,
        lfe_channel,
    };
    for index in 0..num_speakers {
        layout.angles[index] = if angles[index] == 9999.0 {
            9999.0
        } else {
            degrees_to_radians(angles[index])
        };
    }
    Some(layout)
}

/// speaker_config_to_channel_mask. Only the low byte of the configuration selects the mask,
/// as DSSPEAKER_CONFIG does. Values the switch does not list, such as DSSPEAKER_SURROUND,
/// give front left and front right.
pub fn speaker_config_to_channel_mask(speaker_config: u32) -> u32 {
    match speaker_config & 0xff {
        DSSPEAKER_MONO => SPEAKER_FRONT_LEFT,
        DSSPEAKER_STEREO | DSSPEAKER_HEADPHONE => SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT,
        DSSPEAKER_QUAD => {
            SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT | SPEAKER_BACK_LEFT | SPEAKER_BACK_RIGHT
        }
        DSSPEAKER_5POINT1_BACK => KSAUDIO_SPEAKER_5POINT1,
        DSSPEAKER_7POINT1_SURROUND => {
            KSAUDIO_SPEAKER_5POINT1 | SPEAKER_SIDE_LEFT | SPEAKER_SIDE_RIGHT
        }
        DSSPEAKER_7POINT1_WIDE => {
            KSAUDIO_SPEAKER_5POINT1 | SPEAKER_FRONT_LEFT_OF_CENTER | SPEAKER_FRONT_RIGHT_OF_CENTER
        }
        _ => SPEAKER_FRONT_LEFT | SPEAKER_FRONT_RIGHT,
    }
}
