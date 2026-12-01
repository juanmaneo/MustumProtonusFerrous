//! Expectations cite files relative to Wine's `dlls/windows.ui/`, unless noted otherwise.
use crate::{
    accessibility::*, corewindow::*, inputpane::*, uisettings::*, uiviewsettings::*, weakref::*, *,
};

const IIDS: [Iid; 23] = [
    Iid::IUnknown,
    Iid::IInspectable,
    Iid::IAgileObject,
    Iid::IActivationFactory,
    Iid::IWeakReference,
    Iid::IWeakReferenceSource,
    Iid::IAccessibilitySettings,
    Iid::IUISettings,
    Iid::IUISettings2,
    Iid::IUISettings3,
    Iid::IUISettings4,
    Iid::IUISettings5,
    Iid::IUIViewSettings,
    Iid::IUIViewSettingsInterop,
    Iid::IUIViewSettingsStatics,
    Iid::IInputPane,
    Iid::IInputPane2,
    Iid::IInputPaneInterop,
    Iid::IInputPaneStatics,
    Iid::IInputPaneStatics2,
    Iid::ICoreWindowStatic,
    Iid::Other,
    Iid::IUnknown,
];

fn registry(value_type: u32, data: &[u8]) -> RegistryKey {
    RegistryKey::Open(Some(RegistryValue {
        value_type,
        data: data.to_vec(),
    }))
}
fn color(r: u8, g: u8, b: u8) -> Color {
    Color { a: 255, r, g, b }
}

#[test]
fn activation_and_factory_interfaces() {
    // main.c DllGetActivationFactory; each class's factory_QueryInterface/ActivateInstance.
    // tests/uisettings.c test_UISettings: factory is not agile; tests/corewindow.c: it is agile.
    let cases = [
        (
            RuntimeClass::AccessibilitySettings,
            "Windows.UI.ViewManagement.AccessibilitySettings",
            Ok(Instance::AccessibilitySettings(AccessibilitySettings)),
        ),
        (
            RuntimeClass::UiSettings,
            "Windows.UI.ViewManagement.UISettings",
            Ok(Instance::UiSettings(UiSettings)),
        ),
        (
            RuntimeClass::UiViewSettings,
            "Windows.UI.ViewManagement.UIViewSettings",
            Ok(Instance::UiViewSettings(UiViewSettings)),
        ),
        (
            RuntimeClass::InputPane,
            "Windows.UI.ViewManagement.InputPane",
            Ok(Instance::InputPane(InputPane)),
        ),
        (
            RuntimeClass::CoreWindow,
            "Windows.UI.Core.CoreWindow",
            Err(E_NOTIMPL),
        ),
    ];
    for (class, name, instance) in cases {
        assert_eq!(class.name(), name);
        assert_eq!(dll_get_activation_factory(name), Ok(class));
        assert_eq!(
            dll_get_activation_factory(&format!("{name}\0ignored")),
            Ok(class)
        );
        assert_eq!(class.activate_instance(), instance);
        for iid in IIDS {
            let expected = match (class, iid) {
                (_, Iid::IUnknown | Iid::IInspectable | Iid::IActivationFactory)
                | (RuntimeClass::CoreWindow, Iid::IAgileObject) => Ok(Iid::IActivationFactory),
                (
                    RuntimeClass::UiViewSettings,
                    Iid::IUIViewSettingsInterop | Iid::IUIViewSettingsStatics,
                )
                | (
                    RuntimeClass::InputPane,
                    Iid::IInputPaneInterop | Iid::IInputPaneStatics | Iid::IInputPaneStatics2,
                )
                | (RuntimeClass::CoreWindow, Iid::ICoreWindowStatic) => Ok(iid),
                _ => Err(E_NOINTERFACE),
            };
            assert_eq!(class.query_interface(iid), expected, "{class:?} {iid:?}");
        }
    }
    for name in [
        "",
        "\0Windows.UI.Core.CoreWindow",
        "windows.ui.core.CoreWindow",
        "Windows.UI.Core.CoreWindowx",
        "é",
    ] {
        assert_eq!(
            dll_get_activation_factory(name),
            Err(CLASS_E_CLASSNOTAVAILABLE)
        );
    }
    assert_eq!(dll_get_class_object(), 0x8004_0111);
}

#[test]
fn instance_interface_tables() {
    // *_QueryInterface in the four instance implementations; tests/uisettings.c check_interface.
    for iid in IIDS {
        let common = matches!(iid, Iid::IUnknown | Iid::IInspectable | Iid::IAgileObject);
        assert_eq!(
            AccessibilitySettings.query_interface(iid),
            if common || iid == Iid::IAccessibilitySettings {
                Ok(())
            } else {
                Err(E_NOINTERFACE)
            }
        );
        assert_eq!(
            UiViewSettings.query_interface(iid),
            if common || iid == Iid::IUIViewSettings {
                Ok(())
            } else {
                Err(E_NOINTERFACE)
            }
        );
        let pane = if common || iid == Iid::IInputPane {
            Ok(InputPaneInterface::InputPane)
        } else if iid == Iid::IInputPane2 {
            Ok(InputPaneInterface::InputPane2)
        } else {
            Err(E_NOINTERFACE)
        };
        assert_eq!(InputPane.query_interface(iid), pane);
        let ui = match iid {
            Iid::IUnknown | Iid::IInspectable | Iid::IAgileObject | Iid::IUISettings => {
                Ok(UiSettingsInterface::UiSettings)
            }
            Iid::IUISettings2 => Ok(UiSettingsInterface::UiSettings2),
            Iid::IUISettings3 => Ok(UiSettingsInterface::UiSettings3),
            Iid::IUISettings4 => Ok(UiSettingsInterface::UiSettings4),
            Iid::IUISettings5 => Ok(UiSettingsInterface::UiSettings5),
            Iid::IWeakReferenceSource => Ok(UiSettingsInterface::WeakReferenceSource),
            _ => Err(E_NOINTERFACE),
        };
        assert_eq!(UiSettings::query_interface(iid), ui);
    }
    // uisettings.c factory_ActivateInstance returns IUISettings5, not the base interface.
    assert_eq!(INSTANCE_INTERFACE, UiSettingsInterface::UiSettings5);
}

#[test]
fn inspectable_stubs() {
    // Every *_GetIids/GetRuntimeClassName/GetTrustLevel returns E_NOTIMPL (including forwarders).
    let objects: [&dyn Inspectable; 8] = [
        &RuntimeClass::UiSettings,
        &UiSettings,
        &AccessibilitySettings,
        &InputPane,
        &InputPaneStatics,
        &UiViewSettings,
        &UiViewSettingsStatics,
        &CoreWindowStatic,
    ];
    for object in objects {
        assert_eq!(object.get_iids(), 0x8000_4001);
        assert_eq!(object.get_runtime_class_name(), 0x8000_4001);
        assert_eq!(object.get_trust_level(), 0x8000_4001);
    }
}

#[test]
fn non_ui_settings_stubs_and_statics() {
    // accessibilitysettings.c, uiviewsettings.c, inputpane.c: all corresponding method bodies.
    assert_eq!(AccessibilitySettings.high_contrast_scheme(), Err(E_NOTIMPL));
    assert_eq!(
        AccessibilitySettings.add_high_contrast_changed(),
        Err(E_NOTIMPL)
    );
    assert_eq!(
        AccessibilitySettings.remove_high_contrast_changed(DUMMY_COOKIE),
        E_NOTIMPL
    );
    assert_eq!(UiViewSettings.user_interaction_mode(), Err(E_NOTIMPL));
    assert_eq!(InputPane.add_showing(), Err(E_NOTIMPL));
    assert_eq!(InputPane.add_hiding(), Err(E_NOTIMPL));
    assert_eq!(InputPane.remove_showing(DUMMY_COOKIE), E_NOTIMPL);
    assert_eq!(InputPane.remove_hiding(DUMMY_COOKIE), E_NOTIMPL);
    assert_eq!(InputPane.occluded_rect(), Err(E_NOTIMPL));
    assert!(!InputPane.try_show());
    for mut value in [false, true] {
        let before = value;
        assert_eq!(InputPane.try_hide(&mut value), S_OK);
        assert_eq!(value, before); // inputpane2_TryHide deliberately leaves out value untouched.
    }
    for iid in IIDS {
        assert_eq!(InputPaneStatics.get_for_window(iid), InputPane);
        assert_eq!(UiViewSettingsStatics.get_for_window(iid), UiViewSettings);
    }
    assert_eq!(InputPaneStatics.get_for_current_view(), InputPane);
    assert_eq!(InputPaneStatics.get_for_ui_context(), InputPane);
    assert_eq!(UiViewSettingsStatics.get_for_current_view(), UiViewSettings);
    // tests/corewindow.c test_CoreWindow: S_OK and NULL.
    assert_eq!(CoreWindowStatic.get_for_current_thread(), None);
}

#[test]
fn fixed_properties_and_events() {
    // uisettings.c IUISettings..IUISettings5 method bodies (not Windows' richer implementation).
    assert_eq!(UiSettings.hand_preference(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.cursor_size(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.scroll_bar_size(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.scroll_bar_arrow_size(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.scroll_bar_thumb_box_size(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.message_duration(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.caret_browsing_enabled(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.caret_blink_rate(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.caret_width(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.double_click_time(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.mouse_hover_time(), Err(E_NOTIMPL));
    assert_eq!(UiSettings.text_scale_factor(), 1.0); // tests/uisettings.c also requires [1.0, 2.25].
    assert!(UiSettings.advanced_effects_enabled());
    assert!(!UiSettings.auto_hide_scroll_bars());
    for token in [
        UiSettings.add_text_scale_factor_changed(),
        UiSettings.add_color_values_changed(),
        UiSettings.add_advanced_effects_enabled_changed(),
        UiSettings.add_auto_hide_scroll_bars_changed(),
    ] {
        assert_eq!(token.value, 0xdeadbeef); // uisettings.c dummy_cookie
    }
    for value in [0, -1, i64::MAX, 0xdeadbeef] {
        let cookie = EventRegistrationToken { value };
        assert_eq!(
            UiSettings.remove_text_scale_factor_changed(cookie),
            E_NOTIMPL
        );
        assert_eq!(UiSettings.remove_color_values_changed(cookie), S_OK);
        assert_eq!(
            UiSettings.remove_advanced_effects_enabled_changed(cookie),
            S_OK
        );
        assert_eq!(
            UiSettings.remove_auto_hide_scroll_bars_changed(cookie),
            S_OK
        );
    }
}

#[test]
fn system_parameter_success_and_failure() {
    let mut system = SystemSettings::default();
    // Wine dlls/win32u/sysparams.c user_prefs and SPI_GETHIGHCONTRAST defaults.
    assert_eq!(UiSettings.animations_enabled(&system), Ok(true));
    assert_eq!(AccessibilitySettings.high_contrast(&system), Ok(false));
    // tests/uisettings.c test_AnimationsEnabled; uisettings.c normalizes with !! and returns E_FAIL.
    for (input, expected) in [
        (None, Err(E_FAIL)),
        (Some(0), Ok(false)),
        (Some(1), Ok(true)),
        (Some(u32::MAX), Ok(true)),
    ] {
        system.client_area_animation = input;
        assert_eq!(UiSettings.animations_enabled(&system), expected);
    }
    // accessibilitysettings_get_HighContrast masks HCF_HIGHCONTRASTON, not other flags.
    for (input, expected) in [
        (None, Err(E_FAIL)),
        (Some(0), Ok(false)),
        (Some(1), Ok(true)),
        (Some(2), Ok(false)),
        (Some(u32::MAX), Ok(true)),
    ] {
        system.high_contrast_flags = input;
        assert_eq!(AccessibilitySettings.high_contrast(&system), expected);
    }
}

#[test]
fn element_color_table_and_defaults() {
    let mut system = SystemSettings::default();
    // Wine dlls/win32u/sysparams.c system_colors table, COLORREF byte order.
    assert_eq!(
        system.sys_colors,
        [
            0xc8d0d4, 0xa56e3a, 0x6a240a, 0x808080, 0xc8d0d4, 0xffffff, 0, 0, 0, 0xffffff,
            0xc8d0d4, 0xc8d0d4, 0x808080, 0x6a240a, 0xffffff, 0xc8d0d4, 0x808080, 0x808080, 0,
            0xc8d0d4, 0xffffff, 0x404040, 0xc8d0d4, 0, 0xe1ffff, 0xb5b5b5, 0xc80000, 0xf0caa6,
            0xc0c0c0, 0x6a240a, 0xc8d0d4
        ]
    );
    for index in [-1, i32::MIN, 31, i32::MAX] {
        assert_eq!(system.sys_color(index), 0);
    }
    // tests/uisettings.c test_UIElementColor table (enum 0..12 -> these COLOR_* indexes).
    for (element, index) in [2, 1, 15, 18, 9, 17, 13, 14, 26, 3, 19, 5, 8]
        .into_iter()
        .enumerate()
    {
        system.sys_colors[index] = 0xab030201;
        assert_eq!(element_sys_color_index(element as i32), Some(index as i32));
        assert_eq!(
            UiSettings.ui_element_color(&system, element as i32),
            color(1, 2, 3)
        );
    }
    // Same C test explicitly expects all four bytes zero for unmapped/invalid values.
    for element in (1000..=1012).chain([-1, 13, 12345, i32::MIN, i32::MAX]) {
        assert_eq!(element_sys_color_index(element), None);
        assert_eq!(
            UiSettings.ui_element_color(&system, element),
            Color {
                a: 0,
                r: 0,
                g: 0,
                b: 0
            }
        );
    }
    assert_eq!(dword_to_color(0xfe563412), color(0x12, 0x34, 0x56));
    assert_eq!(colorref_to_color(0xff000000), color(0, 0, 0));
}

#[test]
fn theme_registry_validation_and_colors() {
    // uisettings.c get_app_theme: DWORD ret starts at 0; failed query/type mismatch defaults to 1.
    for key in [
        RegistryKey::Unavailable,
        RegistryKey::Open(None),
        registry(REG_BINARY, &[0; 4]),
        registry(REG_DWORD, &[0; 5]),
    ] {
        assert_eq!(app_theme(&key), 1);
    }
    for (bytes, expected) in [
        (vec![], 0),
        (vec![0], 0),
        (vec![2], 2),
        (vec![0, 1], 256),
        (vec![255; 4], u32::MAX),
    ] {
        assert_eq!(app_theme(&registry(REG_DWORD, &bytes)), expected);
    }
    let mut system = SystemSettings::default();
    // tests/uisettings.c test_UISettings light/dark theme assertions.
    for (theme, fg, bg) in [
        (0u32, color(255, 255, 255), color(0, 0, 0)),
        (1, color(0, 0, 0), color(255, 255, 255)),
        (2, color(0, 0, 0), color(255, 255, 255)),
    ] {
        system.personalize = registry(REG_DWORD, &theme.to_le_bytes());
        assert_eq!(
            UiSettings.get_color_value(&mut system, ui_color_type::FOREGROUND),
            Ok(fg)
        );
        assert_eq!(
            UiSettings.get_color_value(&mut system, ui_color_type::BACKGROUND),
            Ok(bg)
        );
    }
    for invalid in [-1, 9, i32::MIN, i32::MAX] {
        let before = system.clone();
        assert_eq!(
            UiSettings.get_color_value(&mut system, invalid),
            Err(E_NOTIMPL)
        );
        assert_eq!(system, before);
    }
}

#[test]
fn accent_palette_initialization_and_mapping() {
    // uisettings.c initialize_accent_palette literal; tests/uisettings.c test_AccentColor mapping.
    let palette: [u32; 7] = [
        0x00ffd8a6, 0x00edb976, 0x00e39c42, 0x00d77800, 0x009e5a00, 0x00754200, 0x00422600,
    ];
    assert_eq!(DEFAULT_ACCENT_PALETTE, palette);
    let bytes: Vec<u8> = palette.into_iter().flat_map(u32::to_le_bytes).collect();
    let mut system = SystemSettings::default();
    for (kind, offset, expected) in [
        (5, 3, color(0, 120, 215)),
        (4, 4, color(0, 90, 158)),
        (3, 5, color(0, 66, 117)),
        (2, 6, color(0, 38, 66)),
        (6, 2, color(66, 156, 227)),
        (7, 1, color(118, 185, 237)),
        (8, 0, color(166, 216, 255)),
    ] {
        assert_eq!(accent_palette_offset(kind), Some(offset));
        assert_eq!(UiSettings.get_color_value(&mut system, kind), Ok(expected));
    }
    assert_eq!(system.accent, registry(REG_BINARY, &bytes));
    // get_accent_palette_color: invalid type/oversized value is overwritten with the default.
    for mut key in [
        RegistryKey::Open(None),
        registry(REG_DWORD, &[0; 28]),
        registry(REG_BINARY, &[0; 29]),
    ] {
        assert_eq!(accent_palette_color(&mut key, 3), color(0, 120, 215));
        assert_eq!(key, registry(REG_BINARY, &bytes));
    }
    let mut unavailable = RegistryKey::Unavailable;
    assert_eq!(accent_palette_color(&mut unavailable, 3), color(0, 0, 0));
    assert_eq!(unavailable, RegistryKey::Unavailable);
    let mut custom = registry(REG_BINARY, &[0x12, 0x34, 0x56, 0xff].repeat(7));
    let before = custom.clone();
    assert_eq!(
        accent_palette_color(&mut custom, 6),
        color(0x12, 0x34, 0x56)
    );
    assert_eq!(custom, before);
    // Safe-port extensions: out-of-range offsets and uninitialized short-value bytes become zero.
    assert_eq!(
        accent_palette_color(&mut custom, usize::MAX),
        color(0, 0, 0)
    );
    assert_eq!(
        accent_palette_color(&mut RegistryKey::Open(None), 7),
        color(0, 0, 0)
    );
    let mut short = registry(REG_BINARY, &[1, 2]);
    assert_eq!(accent_palette_color(&mut short, 0), color(1, 2, 0));
    assert_eq!(accent_palette_color(&mut short, 1), color(0, 0, 0));
    assert_eq!(short, registry(REG_BINARY, &[1, 2]));
}

#[test]
fn weak_reference_lifetime() {
    // weakref.c create starts strong=weak=1; GetWeakReference adds a weak ref.
    // tests/uisettings.c test_weak_reference: QI rejects inspectable/agile/UISettings,
    // Resolve retains live object, then returns S_OK + NULL after its final Release.
    let mut weak = WeakReference::default();
    assert_eq!((weak.strong_count(), weak.weak_count()), (1, 1));
    assert_eq!(weak.weak_add_ref(), 2);
    for iid in IIDS {
        let before = weak.weak_count();
        if matches!(iid, Iid::IUnknown | Iid::IWeakReference) {
            assert_eq!(weak.query_interface(iid), Ok(()));
            assert_eq!(weak.weak_count(), before + 1);
            assert_eq!(weak.weak_release(), before);
        } else {
            assert_eq!(weak.query_interface(iid), Err(0x8000_4002));
            assert_eq!(weak.weak_count(), before);
        }
    }
    assert_eq!(weak.resolve(Iid::Other), Err(E_NOINTERFACE));
    assert_eq!(weak.strong_count(), 1);
    assert_eq!(
        weak.resolve(Iid::IUISettings),
        Ok(Some(UiSettingsInterface::UiSettings))
    );
    assert_eq!(weak.strong_count(), 2);
    assert_eq!(weak.strong_release(), 1);
    assert_eq!(weak.strong_add_ref(), 2);
    assert_eq!(weak.strong_release(), 1);
    assert_eq!(weak.strong_release(), 0);
    assert_eq!(weak.weak_count(), 1);
    for iid in IIDS {
        assert_eq!(weak.resolve(iid), Ok(None));
    }
    assert_eq!(weak.weak_release(), 0);
    let mut no_external_weak = WeakReference::new();
    assert_eq!(no_external_weak.strong_release(), 0);
    assert_eq!(no_external_weak.weak_count(), 0);
}
