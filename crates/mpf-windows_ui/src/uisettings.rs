//! `Windows.UI.ViewManagement.UISettings` from `uisettings.c`, with the system state it reads.

use crate::{
    EventRegistrationToken, Hresult, Iid, Inspectable, DUMMY_COOKIE, E_FAIL, E_NOINTERFACE,
    E_NOTIMPL, S_OK,
};

/// `Windows.UI.Color`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub a: u8,
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

/// `Windows.Foundation.Size`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

/// `Windows.UI.ViewManagement.HandPreference`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandPreference {
    LeftHanded = 0,
    RightHanded = 1,
}

/// `Windows.UI.ViewManagement.UIElementType` values (`include/windows.ui.viewmanagement.idl`).
pub mod ui_element_type {
    pub const ACTIVE_CAPTION: i32 = 0;
    pub const BACKGROUND: i32 = 1;
    pub const BUTTON_FACE: i32 = 2;
    pub const BUTTON_TEXT: i32 = 3;
    pub const CAPTION_TEXT: i32 = 4;
    pub const GRAY_TEXT: i32 = 5;
    pub const HIGHLIGHT: i32 = 6;
    pub const HIGHLIGHT_TEXT: i32 = 7;
    pub const HOTLIGHT: i32 = 8;
    pub const INACTIVE_CAPTION: i32 = 9;
    pub const INACTIVE_CAPTION_TEXT: i32 = 10;
    pub const WINDOW: i32 = 11;
    pub const WINDOW_TEXT: i32 = 12;
    pub const ACCENT_COLOR: i32 = 1000;
    pub const TEXT_HIGH: i32 = 1001;
    pub const TEXT_MEDIUM: i32 = 1002;
    pub const TEXT_LOW: i32 = 1003;
    pub const TEXT_CONTRAST_WITH_HIGH: i32 = 1004;
    pub const NON_TEXT_HIGH: i32 = 1005;
    pub const NON_TEXT_MEDIUM_HIGH: i32 = 1006;
    pub const NON_TEXT_MEDIUM: i32 = 1007;
    pub const NON_TEXT_MEDIUM_LOW: i32 = 1008;
    pub const NON_TEXT_LOW: i32 = 1009;
    pub const PAGE_BACKGROUND: i32 = 1010;
    pub const POPUP_BACKGROUND: i32 = 1011;
    pub const OVERLAY_OUTSIDE_POPUP: i32 = 1012;
}

/// `Windows.UI.ViewManagement.UIColorType` values (`include/windows.ui.viewmanagement.idl`).
pub mod ui_color_type {
    pub const BACKGROUND: i32 = 0;
    pub const FOREGROUND: i32 = 1;
    pub const ACCENT_DARK3: i32 = 2;
    pub const ACCENT_DARK2: i32 = 3;
    pub const ACCENT_DARK1: i32 = 4;
    pub const ACCENT: i32 = 5;
    pub const ACCENT_LIGHT1: i32 = 6;
    pub const ACCENT_LIGHT2: i32 = 7;
    pub const ACCENT_LIGHT3: i32 = 8;
    pub const COMPLEMENT: i32 = 9;
}

/// `GetSysColor` indexes (`include/winuser.h`) used by `UIElementColor`.
pub mod sys_color {
    pub const COLOR_BACKGROUND: i32 = 1;
    pub const COLOR_ACTIVECAPTION: i32 = 2;
    pub const COLOR_INACTIVECAPTION: i32 = 3;
    pub const COLOR_WINDOW: i32 = 5;
    pub const COLOR_WINDOWTEXT: i32 = 8;
    pub const COLOR_CAPTIONTEXT: i32 = 9;
    pub const COLOR_HIGHLIGHT: i32 = 13;
    pub const COLOR_HIGHLIGHTTEXT: i32 = 14;
    pub const COLOR_BTNFACE: i32 = 15;
    pub const COLOR_GRAYTEXT: i32 = 17;
    pub const COLOR_BTNTEXT: i32 = 18;
    pub const COLOR_INACTIVECAPTIONTEXT: i32 = 19;
    pub const COLOR_HOTLIGHT: i32 = 26;
    /// `COLOR_SCROLLBAR` (0) to `COLOR_MENUBAR` (30).
    pub const COUNT: usize = 31;
}

pub const REG_BINARY: u32 = 3;
pub const REG_DWORD: u32 = 4;
/// `HCF_HIGHCONTRASTON`.
pub const HCF_HIGHCONTRASTON: u32 = 0x0000_0001;

/// `palette` in `initialize_accent_palette`, written when `AccentPalette` is missing or invalid.
pub const DEFAULT_ACCENT_PALETTE: [u32; 7] = [
    0x00ff_d8a6,
    0x00ed_b976,
    0x00e3_9c42,
    0x00d7_7800,
    0x009e_5a00,
    0x0075_4200,
    0x0042_2600,
];

/// The interface `factory_ActivateInstance` hands out as the new instance.
pub const INSTANCE_INTERFACE: UiSettingsInterface = UiSettingsInterface::UiSettings5;

/// A registry value: its type and raw bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistryValue {
    pub value_type: u32,
    pub data: Vec<u8>,
}

/// A registry key as seen by `uisettings.c`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryKey {
    /// `RegOpenKeyExW` / `RegCreateKeyW` fails.
    Unavailable,
    /// The key opens; the value is absent or present.
    Open(Option<RegistryValue>),
}

/// The OS state that `uisettings.c` and `accessibilitysettings.c` read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemSettings {
    /// `GetSysColor(index)` as a `COLORREF`.
    pub sys_colors: [u32; sys_color::COUNT],
    /// `SPI_GETCLIENTAREAANIMATION`: `None` if `SystemParametersInfoW` fails.
    pub client_area_animation: Option<u32>,
    /// `HIGHCONTRASTW.dwFlags` from `SPI_GETHIGHCONTRAST`: `None` if the call fails.
    pub high_contrast_flags: Option<u32>,
    /// `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`, value
    /// `AppsUseLightTheme`.
    pub personalize: RegistryKey,
    /// `HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\Accent`, value `AccentPalette`.
    /// `RegCreateKeyW` creates a missing key, so a missing key is `Open(None)`.
    pub accent: RegistryKey,
}

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

impl Default for SystemSettings {
    /// Wine's built-in defaults: `system_colors` and `user_prefs` (`CLIENTAREAANIMATION` is
    /// byte 4 mask 0x02 of `0x12`) in `dlls/win32u/sysparams.c`, whose `SPI_GETHIGHCONTRAST`
    /// always reports `dwFlags = 0`. `wine.inf` creates neither registry value.
    fn default() -> Self {
        Self {
            sys_colors: [
                rgb(212, 208, 200), // COLOR_SCROLLBAR
                rgb(58, 110, 165),  // COLOR_BACKGROUND
                rgb(10, 36, 106),   // COLOR_ACTIVECAPTION
                rgb(128, 128, 128), // COLOR_INACTIVECAPTION
                rgb(212, 208, 200), // COLOR_MENU
                rgb(255, 255, 255), // COLOR_WINDOW
                rgb(0, 0, 0),       // COLOR_WINDOWFRAME
                rgb(0, 0, 0),       // COLOR_MENUTEXT
                rgb(0, 0, 0),       // COLOR_WINDOWTEXT
                rgb(255, 255, 255), // COLOR_CAPTIONTEXT
                rgb(212, 208, 200), // COLOR_ACTIVEBORDER
                rgb(212, 208, 200), // COLOR_INACTIVEBORDER
                rgb(128, 128, 128), // COLOR_APPWORKSPACE
                rgb(10, 36, 106),   // COLOR_HIGHLIGHT
                rgb(255, 255, 255), // COLOR_HIGHLIGHTTEXT
                rgb(212, 208, 200), // COLOR_BTNFACE
                rgb(128, 128, 128), // COLOR_BTNSHADOW
                rgb(128, 128, 128), // COLOR_GRAYTEXT
                rgb(0, 0, 0),       // COLOR_BTNTEXT
                rgb(212, 208, 200), // COLOR_INACTIVECAPTIONTEXT
                rgb(255, 255, 255), // COLOR_BTNHIGHLIGHT
                rgb(64, 64, 64),    // COLOR_3DDKSHADOW
                rgb(212, 208, 200), // COLOR_3DLIGHT
                rgb(0, 0, 0),       // COLOR_INFOTEXT
                rgb(255, 255, 225), // COLOR_INFOBK
                rgb(181, 181, 181), // COLOR_ALTERNATEBTNFACE
                rgb(0, 0, 200),     // COLOR_HOTLIGHT
                rgb(166, 202, 240), // COLOR_GRADIENTACTIVECAPTION
                rgb(192, 192, 192), // COLOR_GRADIENTINACTIVECAPTION
                rgb(10, 36, 106),   // COLOR_MENUHILIGHT
                rgb(212, 208, 200), // COLOR_MENUBAR
            ],
            client_area_animation: Some(1),
            high_contrast_flags: Some(0),
            personalize: RegistryKey::Unavailable,
            accent: RegistryKey::Open(None),
        }
    }
}

impl SystemSettings {
    /// `GetSysColor`. Wine returns 0 for an index outside the table.
    pub fn sys_color(&self, index: i32) -> u32 {
        usize::try_from(index)
            .ok()
            .and_then(|i| self.sys_colors.get(i).copied())
            .unwrap_or(0)
    }
}

/// `RegQueryValueExW` into a buffer of `N` bytes that starts zeroed. `None` is a failed query:
/// the value is missing or longer than the buffer (`ERROR_MORE_DATA`).
fn query_value<const N: usize>(value: &Option<RegistryValue>) -> Option<(u32, [u8; N])> {
    let value = value.as_ref()?;
    let mut buffer = [0u8; N];
    buffer
        .get_mut(..value.data.len())?
        .copy_from_slice(&value.data);
    Some((value.value_type, buffer))
}

/// `get_app_theme`: 0 for dark, nonzero for light. Defaults to 1.
pub fn app_theme(key: &RegistryKey) -> u32 {
    match key {
        RegistryKey::Unavailable => 1,
        RegistryKey::Open(value) => match query_value::<4>(value) {
            Some((REG_DWORD, bytes)) => u32::from_le_bytes(bytes),
            _ => 1,
        },
    }
}

/// `initialize_accent_palette`: stores the default palette and returns its `offset` entry.
fn initialize_accent_palette(key: &mut RegistryKey, offset: usize) -> u32 {
    let data = DEFAULT_ACCENT_PALETTE
        .iter()
        .flat_map(|entry| entry.to_le_bytes())
        .collect();
    *key = RegistryKey::Open(Some(RegistryValue {
        value_type: REG_BINARY,
        data,
    }));
    DEFAULT_ACCENT_PALETTE.get(offset).copied().unwrap_or(0)
}

/// `get_accent_palette_color` for palette entry `offset` (0..=6).
pub fn accent_palette_color(key: &mut RegistryKey, offset: usize) -> Color {
    let dword = match key {
        RegistryKey::Unavailable => 0,
        RegistryKey::Open(value) => match query_value::<28>(value) {
            Some((REG_BINARY, bytes)) => bytes
                .as_chunks::<4>()
                .0
                .get(offset)
                .map_or(0, |chunk| u32::from_le_bytes(*chunk)),
            _ => initialize_accent_palette(key, offset),
        },
    };
    dword_to_color(dword)
}

/// `dword_to_color`: `0x00BBGGRR` with alpha 255.
pub fn dword_to_color(color: u32) -> Color {
    let [r, g, b, _] = color.to_le_bytes();
    Color { a: 0xff, r, g, b }
}

/// `colorref_to_winui_color`: `GetRValue`/`GetGValue`/`GetBValue` with alpha 255.
pub fn colorref_to_color(colorref: u32) -> Color {
    dword_to_color(colorref)
}

/// The `X( element_type, syscolor_index )` table in `uisettings_UIElementColor`.
pub fn element_sys_color_index(element: i32) -> Option<i32> {
    use sys_color::*;
    use ui_element_type::*;
    Some(match element {
        ACTIVE_CAPTION => COLOR_ACTIVECAPTION,
        BACKGROUND => COLOR_BACKGROUND,
        BUTTON_FACE => COLOR_BTNFACE,
        BUTTON_TEXT => COLOR_BTNTEXT,
        CAPTION_TEXT => COLOR_CAPTIONTEXT,
        GRAY_TEXT => COLOR_GRAYTEXT,
        HIGHLIGHT => COLOR_HIGHLIGHT,
        HIGHLIGHT_TEXT => COLOR_HIGHLIGHTTEXT,
        HOTLIGHT => COLOR_HOTLIGHT,
        INACTIVE_CAPTION => COLOR_INACTIVECAPTION,
        INACTIVE_CAPTION_TEXT => COLOR_INACTIVECAPTIONTEXT,
        WINDOW => COLOR_WINDOW,
        WINDOW_TEXT => COLOR_WINDOWTEXT,
        _ => return None,
    })
}

/// The accent palette entry `GetColorValue` reads for an accent `UIColorType`.
pub fn accent_palette_offset(color_type: i32) -> Option<usize> {
    use ui_color_type::*;
    Some(match color_type {
        ACCENT => 3,
        ACCENT_DARK1 => 4,
        ACCENT_DARK2 => 5,
        ACCENT_DARK3 => 6,
        ACCENT_LIGHT1 => 2,
        ACCENT_LIGHT2 => 1,
        ACCENT_LIGHT3 => 0,
        _ => return None,
    })
}

/// The interface pointer `uisettings_QueryInterface` returns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiSettingsInterface {
    UiSettings,
    UiSettings2,
    UiSettings3,
    UiSettings4,
    UiSettings5,
    WeakReferenceSource,
}

/// A `UISettings` instance. Its strong/weak counts live in [`crate::weakref::WeakReference`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UiSettings;

impl Inspectable for UiSettings {}

impl UiSettings {
    /// `uisettings_QueryInterface`. `IWeakReferenceSource_QueryInterface` forwards here too.
    pub fn query_interface(iid: Iid) -> Result<UiSettingsInterface, Hresult> {
        match iid {
            Iid::IUnknown | Iid::IInspectable | Iid::IAgileObject | Iid::IUISettings => {
                Ok(UiSettingsInterface::UiSettings)
            }
            Iid::IUISettings2 => Ok(UiSettingsInterface::UiSettings2),
            Iid::IUISettings3 => Ok(UiSettingsInterface::UiSettings3),
            Iid::IUISettings4 => Ok(UiSettingsInterface::UiSettings4),
            Iid::IUISettings5 => Ok(UiSettingsInterface::UiSettings5),
            Iid::IWeakReferenceSource => Ok(UiSettingsInterface::WeakReferenceSource),
            _ => Err(E_NOINTERFACE),
        }
    }

    // IUISettings

    pub fn hand_preference(&self) -> Result<HandPreference, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn cursor_size(&self) -> Result<Size, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn scroll_bar_size(&self) -> Result<Size, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn scroll_bar_arrow_size(&self) -> Result<Size, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn scroll_bar_thumb_box_size(&self) -> Result<Size, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn message_duration(&self) -> Result<u32, Hresult> {
        Err(E_NOTIMPL)
    }

    /// `SPI_GETCLIENTAREAANIMATION`, normalized with `!!`; `E_FAIL` if the call fails.
    pub fn animations_enabled(&self, system: &SystemSettings) -> Result<bool, Hresult> {
        system
            .client_area_animation
            .map(|enabled| enabled != 0)
            .ok_or(E_FAIL)
    }

    pub fn caret_browsing_enabled(&self) -> Result<bool, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn caret_blink_rate(&self) -> Result<u32, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn caret_width(&self) -> Result<u32, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn double_click_time(&self) -> Result<u32, Hresult> {
        Err(E_NOTIMPL)
    }

    pub fn mouse_hover_time(&self) -> Result<u32, Hresult> {
        Err(E_NOTIMPL)
    }

    /// `UIElementColor`: always `S_OK`; unmapped elements give an all-zero color.
    pub fn ui_element_color(&self, system: &SystemSettings, element: i32) -> Color {
        match element_sys_color_index(element) {
            Some(index) => colorref_to_color(system.sys_color(index)),
            None => Color {
                a: 0,
                r: 0,
                g: 0,
                b: 0,
            },
        }
    }

    // IUISettings2

    pub fn text_scale_factor(&self) -> f64 {
        1.0
    }

    pub fn add_text_scale_factor_changed(&self) -> EventRegistrationToken {
        DUMMY_COOKIE
    }

    pub fn remove_text_scale_factor_changed(&self, _cookie: EventRegistrationToken) -> Hresult {
        E_NOTIMPL
    }

    // IUISettings3

    /// `GetColorValue`. May write the default `AccentPalette` into `system.accent`.
    pub fn get_color_value(
        &self,
        system: &mut SystemSettings,
        color_type: i32,
    ) -> Result<Color, Hresult> {
        let shade = |on: bool| {
            let v = if on { 255 } else { 0 };
            Color {
                a: 255,
                r: v,
                g: v,
                b: v,
            }
        };
        match color_type {
            ui_color_type::FOREGROUND => Ok(shade(app_theme(&system.personalize) == 0)),
            ui_color_type::BACKGROUND => Ok(shade(app_theme(&system.personalize) != 0)),
            _ => accent_palette_offset(color_type)
                .map(|offset| accent_palette_color(&mut system.accent, offset))
                .ok_or(E_NOTIMPL),
        }
    }

    pub fn add_color_values_changed(&self) -> EventRegistrationToken {
        DUMMY_COOKIE
    }

    pub fn remove_color_values_changed(&self, _cookie: EventRegistrationToken) -> Hresult {
        S_OK
    }

    // IUISettings4

    pub fn advanced_effects_enabled(&self) -> bool {
        true
    }

    pub fn add_advanced_effects_enabled_changed(&self) -> EventRegistrationToken {
        DUMMY_COOKIE
    }

    pub fn remove_advanced_effects_enabled_changed(
        &self,
        _cookie: EventRegistrationToken,
    ) -> Hresult {
        S_OK
    }

    // IUISettings5

    pub fn auto_hide_scroll_bars(&self) -> bool {
        false
    }

    pub fn add_auto_hide_scroll_bars_changed(&self) -> EventRegistrationToken {
        DUMMY_COOKIE
    }

    pub fn remove_auto_hide_scroll_bars_changed(&self, _cookie: EventRegistrationToken) -> Hresult {
        S_OK
    }
}
