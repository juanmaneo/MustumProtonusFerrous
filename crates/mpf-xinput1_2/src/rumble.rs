use crate::capabilities::Capabilities;
use crate::xinput::{
    controller_slot, ERROR_DEVICE_NOT_CONNECTED, XINPUT_CAPS_FFB_SUPPORTED, XUSER_MAX_COUNT,
};

/// `XINPUT_VIBRATION` from `include/xinput.h`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Vibration {
    pub left_motor_speed: u16,
    pub right_motor_speed: u16,
}

/// One opened controller from `struct xinput_controller` in `dlls/xinput1_3/main.c`, without the
/// HID device handle. `set_vibration` returns the output report Wine would write instead of
/// writing it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controller {
    capabilities: Capabilities,
    enabled: bool,
    vibration: Vibration,
}

impl Controller {
    /// A newly opened controller starts enabled with zeroed motors. Wine's `controller_init()`
    /// sets `enabled` to false, enables it, and sends no report in the process.
    pub fn new(capabilities: Capabilities) -> Self {
        Self {
            capabilities,
            enabled: true,
            vibration: Vibration::default(),
        }
    }

    pub fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    pub fn vibration(&self) -> Vibration {
        self.vibration
    }

    /// `HID_set_state()` in `dlls/xinput1_3/main.c`. Without force feedback nothing is stored.
    /// Otherwise both motor values are stored, and a report carrying both values is returned only
    /// when the controller is enabled and at least one motor changed.
    pub fn set_vibration(&mut self, vibration: Vibration) -> Option<Vibration> {
        if self.capabilities.flags & XINPUT_CAPS_FFB_SUPPORTED == 0 {
            return None;
        }
        let changed = self.vibration != vibration;
        self.vibration = vibration;
        if self.enabled && changed {
            Some(vibration)
        } else {
            None
        }
    }

    /// `controller_disable()` in `dlls/xinput1_3/main.c`. An enabled controller sends a zero
    /// vibration report if its motors were running, then becomes disabled. A disabled controller
    /// is left unchanged.
    pub fn disable(&mut self) -> Option<Vibration> {
        if !self.enabled {
            return None;
        }
        let report = self.set_vibration(Vibration::default());
        self.enabled = false;
        report
    }

    /// `controller_enable()` in `dlls/xinput1_3/main.c`. Wine re-stores the current vibration
    /// before setting `enabled`, so this sends no report.
    pub fn enable(&mut self) {
        self.enabled = true;
    }
}

/// The per-user-index controller table that `controllers[]` forms in `dlls/xinput1_3/main.c`.
pub type Controllers = [Option<Controller>; XUSER_MAX_COUNT as usize];

/// `XInputEnable()` in `dlls/xinput1_3/main.c`, applied to every opened controller. Returns the
/// zero-vibration reports that disabling produces, as `(index, report)` pairs.
pub fn enable_controllers(controllers: &mut Controllers, enable: bool) -> Vec<(usize, Vibration)> {
    let mut reports = Vec::new();
    for (index, slot) in controllers.iter_mut().enumerate() {
        let Some(controller) = slot.as_mut() else {
            continue;
        };
        if enable {
            controller.enable();
        } else if let Some(report) = controller.disable() {
            reports.push((index, report));
        }
    }
    reports
}

/// `XInputSetState()` in `dlls/xinput1_3/main.c`. An empty slot is refreshed once. Returns the
/// report the caller must write to the device, if any, or `ERROR_DEVICE_NOT_CONNECTED`.
pub fn set_state(
    controllers: &mut Controllers,
    index: u32,
    vibration: Vibration,
    refresh: &mut dyn FnMut(&mut Controllers),
) -> Result<Option<Vibration>, u32> {
    let slot = controller_slot(index)?;
    if controllers[slot].is_none() {
        refresh(controllers);
    }
    let controller = controllers[slot]
        .as_mut()
        .ok_or(ERROR_DEVICE_NOT_CONNECTED)?;
    Ok(controller.set_vibration(vibration))
}
