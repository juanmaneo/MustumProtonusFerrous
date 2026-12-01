//! Deterministic effect calculations from `force_feedback.c` and effect wrapper files.

use crate::{HResult, E_FAIL, E_UNEXPECTED, S_FALSE, S_OK};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Envelope {
    pub attack_gain: f32,
    pub release_gain: f32,
    /// WinRT duration ticks (100 ns).
    pub attack_duration: i64,
    pub release_duration: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timed {
    pub duration: i64,
    pub start_delay: i64,
    pub repeat_count: u32,
    pub gain: f32,
    pub envelope: Option<Envelope>,
}

impl Timed {
    /// `SetParametersWithEnvelope` in constant/ramp/periodic effect wrappers.
    pub fn with_envelope(
        envelope: Envelope,
        sustain_duration: i64,
        sustain_gain: f32,
        start_delay: i64,
        repeat_count: u32,
    ) -> Self {
        Self {
            duration: envelope
                .attack_duration
                .wrapping_add(sustain_duration)
                .wrapping_add(envelope.release_duration),
            start_delay,
            repeat_count,
            gain: sustain_gain,
            envelope: Some(envelope),
        }
    }

    /// `SetParameters`: one repetition, unit gain, no delay or envelope.
    pub const fn simple(duration: i64) -> Self {
        Self {
            duration,
            start_delay: 0,
            repeat_count: 1,
            gain: 1.0,
            envelope: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeriodicKind {
    SquareWave,
    SineWave,
    TriangleWave,
    SawtoothWaveUp,
    SawtoothWaveDown,
}

impl PeriodicKind {
    /// `periodic_effect.c`: WineForceFeedbackEffectType = 10 + kind.
    pub const fn type_id(self) -> u32 {
        10 + self as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConditionKind {
    Spring,
    Damper,
    Inertia,
    Friction,
}

impl ConditionKind {
    /// `condition_effect.c`: WineForceFeedbackEffectType = 20 + kind.
    pub const fn type_id(self) -> u32 {
        20 + self as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Parameters {
    Constant {
        direction: Vector3,
        timed: Timed,
    },
    Ramp {
        start: Vector3,
        end: Vector3,
        timed: Timed,
    },
    Periodic {
        kind: PeriodicKind,
        direction: Vector3,
        timed: Timed,
        frequency: f32,
        phase: f32,
        bias: f32,
    },
    Condition {
        kind: ConditionKind,
        direction: Vector3,
        positive_coeff: f32,
        negative_coeff: f32,
        max_positive_magnitude: f32,
        max_negative_magnitude: f32,
        deadzone: f32,
        bias: f32,
    },
}

impl Parameters {
    pub const fn type_id(self) -> u32 {
        match self {
            Self::Constant { .. } => 1,
            Self::Ramp { .. } => 2,
            Self::Periodic { kind, .. } => kind.type_id(),
            Self::Condition { kind, .. } => kind.type_id(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DirectInputEnvelope {
    pub attack_time: u32,
    pub attack_level: u32,
    pub fade_time: u32,
    pub fade_level: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Specific {
    Constant {
        magnitude: i32,
    },
    Ramp {
        start: i32,
        end: i32,
    },
    Periodic {
        magnitude: u32,
        period: u32,
        phase: u32,
        offset: i32,
    },
    Condition {
        positive_coefficient: i32,
        negative_coefficient: i32,
        positive_saturation: u32,
        negative_saturation: u32,
        dead_band: i32,
        offset: i32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    pub gain: u32,
    pub duration: u32,
    pub start_delay: u32,
    pub repeat_count: u32,
    /// DIJOFS_X/Y/Z object offsets, initialized to [0, 4, 8].
    pub axes: [u32; 3],
    /// cAxes = -1 until the device's supported axes are queried.
    pub axis_count: u32,
    pub directions: [i32; 3],
    pub envelope: Option<DirectInputEnvelope>,
    pub specific: Option<Specific>,
    pub loaded: bool,
}

impl Default for Effect {
    fn default() -> Self {
        Self {
            gain: 10000,
            duration: 0,
            start_delay: 0,
            repeat_count: 0,
            axes: [0, 4, 8],
            axis_count: u32::MAX,
            directions: [0; 3],
            envelope: None,
            specific: None,
            loaded: false,
        }
    }
}

fn micros(ticks: i64) -> u32 {
    (ticks / 10).clamp(0, u32::MAX as i64) as u32
}

impl Effect {
    /// `force_feedback.c` effect_impl_put_Parameters; no DirectInput effect is called.
    pub fn set_parameters(&mut self, params: Parameters) {
        let (dir, sign, timed) = match params {
            Parameters::Constant { direction, timed } => (
                direction,
                if direction.x < 0.0 { -1 } else { 1 },
                Some(timed),
            ),
            Parameters::Ramp { start, timed, .. } => {
                (start, if start.x < 0.0 { -1 } else { 1 }, Some(timed))
            }
            Parameters::Periodic {
                direction, timed, ..
            } => (direction, 1, Some(timed)),
            Parameters::Condition { direction, .. } => (direction, -1, None),
        };
        // `effect_reorient_direction`: invert all components, except for condition's -1 sign.
        let reoriented = [
            -dir.x * sign as f32,
            -dir.y * sign as f32,
            -dir.z * sign as f32,
        ];
        // C multiplies in float before promoting to double for sqrt; Y/Z are ignored.
        let magnitude = f64::from(reoriented[0] * reoriented[0]).sqrt();
        self.specific = Some(match params {
            Parameters::Constant { timed, .. } => Specific::Constant {
                magnitude: (f64::from(sign) * (f64::from(timed.gain) * magnitude * 10000.0).round())
                    as i32,
            },
            Parameters::Ramp { end, timed, .. } => Specific::Ramp {
                start: (f64::from(sign) * (f64::from(timed.gain) * magnitude * 10000.0).round())
                    as i32,
                end: (timed.gain * end.x * 10000.0).round() as i32,
            },
            Parameters::Periodic {
                timed,
                frequency,
                phase,
                bias,
                ..
            } => Specific::Periodic {
                magnitude: (timed.gain * 10000.0).round() as u32,
                period: (1_000_000.0 / frequency) as u32,
                phase: (phase * 36000.0).round() as u32,
                offset: (bias * 10000.0).round() as i32,
            },
            Parameters::Condition {
                positive_coeff,
                negative_coeff,
                max_positive_magnitude,
                max_negative_magnitude,
                deadzone,
                bias,
                ..
            } => Specific::Condition {
                positive_coefficient: (f64::from(positive_coeff).atan()
                    / std::f64::consts::FRAC_PI_2
                    * 10000.0)
                    .round() as i32,
                negative_coefficient: (f64::from(negative_coeff).atan()
                    / std::f64::consts::FRAC_PI_2
                    * 10000.0)
                    .round() as i32,
                positive_saturation: (max_positive_magnitude * 10000.0).round() as u32,
                negative_saturation: (max_negative_magnitude * 10000.0).round() as u32,
                dead_band: (deadzone * 10000.0).round() as i32,
                offset: (bias * 10000.0).round() as i32,
            },
        });
        if let Some(timed) = timed {
            self.repeat_count = timed.repeat_count;
            self.duration = micros(timed.duration);
            self.start_delay = micros(timed.start_delay);
            self.envelope = timed.envelope.map(|e| DirectInputEnvelope {
                attack_time: micros(e.attack_duration),
                attack_level: (e.attack_gain * 10000.0).round() as u32,
                fade_time: self.duration.wrapping_sub(micros(e.release_duration)),
                fade_level: (e.release_gain * 10000.0).round() as u32,
            });
        } else {
            self.repeat_count = 1;
            self.duration = u32::MAX;
            self.start_delay = 0;
            self.envelope = None;
        }
        let mut count = 0;
        for (axis, component) in [0, 4, 8].into_iter().zip(reoriented) {
            if self.axes.get(count) == Some(&axis) {
                self.directions[count] = (component * 10000.0).round() as i32;
                count += 1;
            }
        }
    }

    /// `effect_put_Gain` returns S_FALSE when no device effect is loaded.
    pub fn set_gain(&mut self, value: f64) -> HResult {
        self.gain = (value * 10000.0).round() as u32;
        if self.loaded {
            S_OK
        } else {
            S_FALSE
        }
    }

    pub fn gain(&self) -> f64 {
        f64::from(self.gain) / 10000.0
    }

    /// `effect_get_State`: a status-query failure is Faulted; only DIEGES_PLAYING runs.
    pub fn state(&self, status: Result<u32, HResult>) -> EffectState {
        if !self.loaded {
            EffectState::Stopped
        } else {
            match status {
                Err(_) => EffectState::Faulted,
                Ok(1) => EffectState::Running,
                Ok(_) => EffectState::Stopped,
            }
        }
    }

    pub fn start_or_stop(&self) -> HResult {
        if self.loaded {
            S_OK
        } else {
            E_UNEXPECTED
        }
    }

    pub fn unload(&mut self) -> HResult {
        if self.loaded {
            self.loaded = false;
            S_OK
        } else {
            E_FAIL
        }
    }

    /// `motor_load_effect_async`: on failure cAxes=0; otherwise compact supported XYZ axes
    /// only while cAxes is -1. Directions are copied from their original slots.
    pub fn remap_axes(&mut self, supported: Option<u32>) {
        match supported {
            None => self.axis_count = 0,
            Some(mask) if self.axis_count == u32::MAX => {
                let old = self.directions;
                let mut count = 0;
                for (index, (bit, offset)) in [(1, 0), (2, 4), (4, 8)].into_iter().enumerate() {
                    if mask & bit != 0 {
                        self.axes[count] = offset;
                        self.directions[count] = old[index];
                        count += 1;
                    }
                }
                self.axis_count = count as u32;
            }
            Some(_) => {}
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectState {
    Stopped,
    Running,
    Paused,
    Faulted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadResult {
    Succeeded,
    EffectStorageFull,
    EffectNotSupported,
}

/// `motor_load_effect_async`: DIERR_DEVICEFULL maps to EffectStorageFull.
pub fn load_result(hr: HResult) -> LoadResult {
    if hr & 0x8000_0000 == 0 {
        LoadResult::Succeeded
    } else if hr == 0x8004_0201 {
        LoadResult::EffectStorageFull
    } else {
        LoadResult::EffectNotSupported
    }
}

/// `motor_get_MasterGain`: fall back to 1.0 when the device query fails.
pub fn master_gain(data: Option<u32>) -> f64 {
    data.map_or(1.0, |v| f64::from(v) / 10000.0)
}

/// `motor_put_MasterGain`: truncation (not round-to-nearest).
pub fn master_gain_data(value: f64) -> u32 {
    (value * 10000.0) as u32
}

/// `motor_get_AreEffectsPaused`: DIGFFS_PAUSED = 4.
pub fn effects_paused(state: Option<u32>) -> bool {
    state.is_some_and(|v| v & 4 != 0)
}

/// `motor_get_IsEnabled`: DIGFFS_ACTUATORSOFF = 0x20; failure reports false.
pub fn motor_enabled(state: Option<u32>) -> bool {
    state.is_some_and(|v| v & 0x20 == 0)
}
