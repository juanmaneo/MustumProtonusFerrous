//! `Windows.Media.ClosedCaptioning.ClosedCaptionProperties` (`struct captions_statics` in
//! Wine's `dlls/windows.media/captions.c`): one static object that is both the activation
//! factory and `IClosedCaptionPropertiesStatics`.

use crate::com::{decrement, increment, is_factory_interface, IID_ICLOSEDCAPTIONPROPERTIESSTATICS};
use crate::{Guid, Hresult, Interface, E_NOINTERFACE, E_NOTIMPL};

/// `ClosedCaptionColor` (`windows.media.closedcaptioning.idl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClosedCaptionColor {
    #[default]
    Default = 0,
    White = 1,
    Black = 2,
    Red = 3,
    Green = 4,
    Blue = 5,
    Yellow = 6,
    Magenta = 7,
    Cyan = 8,
}

/// `ClosedCaptionEdgeEffect` (`windows.media.closedcaptioning.idl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClosedCaptionEdgeEffect {
    #[default]
    Default = 0,
    None = 1,
    Raised = 2,
    Depressed = 3,
    Uniform = 4,
    DropShadow = 5,
}

/// `ClosedCaptionOpacity` (`windows.media.closedcaptioning.idl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClosedCaptionOpacity {
    #[default]
    Default = 0,
    OneHundredPercent = 1,
    SeventyFivePercent = 2,
    TwentyFivePercent = 3,
    ZeroPercent = 4,
}

/// `ClosedCaptionSize` (`windows.media.closedcaptioning.idl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClosedCaptionSize {
    #[default]
    Default = 0,
    FiftyPercent = 1,
    OneHundredPercent = 2,
    OneHundredFiftyPercent = 3,
    TwoHundredPercent = 4,
}

/// `ClosedCaptionStyle` (`windows.media.closedcaptioning.idl`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ClosedCaptionStyle {
    #[default]
    Default = 0,
    MonospacedWithSerifs = 1,
    ProportionalWithSerifs = 2,
    MonospacedWithoutSerifs = 3,
    ProportionalWithoutSerifs = 4,
    Casual = 5,
    Cursive = 6,
    SmallCapitals = 7,
}

/// `Windows.UI.Color` (`windows.ui.idl`), the type of the `Computed*Color` properties.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Color {
    pub a: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// `struct captions_statics`. Both faces share `ref_count`; the static object starts at 1.
#[derive(Debug, PartialEq, Eq)]
pub struct CaptionsStatics {
    pub(crate) ref_count: i32,
}

impl Default for CaptionsStatics {
    fn default() -> Self {
        Self { ref_count: 1 }
    }
}

impl CaptionsStatics {
    /// The current reference count (`impl->ref`).
    #[must_use]
    pub fn ref_count(&self) -> i32 {
        self.ref_count
    }

    /// `factory_QueryInterface`. `captions_QueryInterface` (the statics face, from
    /// `DEFINE_IINSPECTABLE`) forwards here, so base IIDs always yield the factory face.
    /// `IAgileObject` is not listed. Success adds a reference.
    pub fn query_interface(&mut self, iid: &Guid) -> Result<Interface, Hresult> {
        let interface = if is_factory_interface(iid) {
            Interface::ActivationFactory
        } else if *iid == IID_ICLOSEDCAPTIONPROPERTIESSTATICS {
            Interface::ClosedCaptionPropertiesStatics
        } else {
            return Err(E_NOINTERFACE);
        };
        self.add_ref();
        Ok(interface)
    }

    /// `factory_AddRef`, also reached through `captions_AddRef`. Returns the new count.
    pub fn add_ref(&mut self) -> u32 {
        increment(&mut self.ref_count)
    }

    /// `factory_Release`, also reached through `captions_Release`. Returns the new count.
    /// The object is static, so nothing is freed at 0.
    pub fn release(&mut self) -> u32 {
        decrement(&mut self.ref_count)
    }

    /// `factory_GetIids` (and `captions_GetIids`): a stub.
    #[must_use]
    pub fn get_iids(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_GetRuntimeClassName` (and `captions_GetRuntimeClassName`): a stub.
    #[must_use]
    pub fn get_runtime_class_name(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_GetTrustLevel` (and `captions_GetTrustLevel`): a stub.
    #[must_use]
    pub fn get_trust_level(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `factory_ActivateInstance`: a stub. The class has only statics.
    #[must_use]
    pub fn activate_instance(&self) -> Hresult {
        E_NOTIMPL
    }

    /// `captions_get_FontColor`, a semi-stub: always `ClosedCaptionColor_Default`.
    pub fn font_color(&self) -> Result<ClosedCaptionColor, Hresult> {
        Ok(ClosedCaptionColor::Default)
    }

    /// `captions_get_ComputedFontColor`: a stub that writes no value.
    pub fn computed_font_color(&self) -> Result<Color, Hresult> {
        Err(E_NOTIMPL)
    }

    /// `captions_get_FontOpacity`, a semi-stub: always `ClosedCaptionOpacity_Default`.
    pub fn font_opacity(&self) -> Result<ClosedCaptionOpacity, Hresult> {
        Ok(ClosedCaptionOpacity::Default)
    }

    /// `captions_get_FontSize`, a semi-stub: always `ClosedCaptionSize_Default`.
    pub fn font_size(&self) -> Result<ClosedCaptionSize, Hresult> {
        Ok(ClosedCaptionSize::Default)
    }

    /// `captions_get_FontStyle`, a semi-stub: always `ClosedCaptionStyle_Default`.
    pub fn font_style(&self) -> Result<ClosedCaptionStyle, Hresult> {
        Ok(ClosedCaptionStyle::Default)
    }

    /// `captions_get_FontEffect`, a semi-stub: always `ClosedCaptionEdgeEffect_Default`.
    pub fn font_effect(&self) -> Result<ClosedCaptionEdgeEffect, Hresult> {
        Ok(ClosedCaptionEdgeEffect::Default)
    }

    /// `captions_get_BackgroundColor`, a semi-stub: always `ClosedCaptionColor_Default`.
    pub fn background_color(&self) -> Result<ClosedCaptionColor, Hresult> {
        Ok(ClosedCaptionColor::Default)
    }

    /// `captions_get_ComputedBackgroundColor`: a stub that writes no value.
    pub fn computed_background_color(&self) -> Result<Color, Hresult> {
        Err(E_NOTIMPL)
    }

    /// `captions_get_BackgroundOpacity`, a semi-stub: always `ClosedCaptionOpacity_Default`.
    pub fn background_opacity(&self) -> Result<ClosedCaptionOpacity, Hresult> {
        Ok(ClosedCaptionOpacity::Default)
    }

    /// `captions_get_RegionColor`, a semi-stub: always `ClosedCaptionColor_Default`.
    pub fn region_color(&self) -> Result<ClosedCaptionColor, Hresult> {
        Ok(ClosedCaptionColor::Default)
    }

    /// `captions_get_ComputedRegionColor`: a stub that writes no value.
    pub fn computed_region_color(&self) -> Result<Color, Hresult> {
        Err(E_NOTIMPL)
    }

    /// `captions_get_RegionOpacity`, a semi-stub: always `ClosedCaptionOpacity_Default`.
    pub fn region_opacity(&self) -> Result<ClosedCaptionOpacity, Hresult> {
        Ok(ClosedCaptionOpacity::Default)
    }
}
