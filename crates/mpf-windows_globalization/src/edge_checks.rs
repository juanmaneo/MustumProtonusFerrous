//! Expectations from `dlls/windows.globalization/tests/globalization.c` ("tests:<line>") and
//! from the reference sources `main.c` / `geographic_region.c` ("main.c:<line>").

use super::locale::{compare_locale_names, until_nul, GEO_NAME_BUFFER_LEN, LOCALE_NAME_MAX_LENGTH};
use super::*;

const ALL_FACTORIES: [ActivationFactory; 4] = [
    ActivationFactory::GlobalizationPreferences,
    ActivationFactory::Language,
    ActivationFactory::GeographicRegion,
    ActivationFactory::ApplicationLanguages,
];

fn table() -> LocaleTable {
    LocaleTable::new("en-US", "US")
        .with_locale("en-US", 0, "US")
        .with_locale("ar-SA", 1, "SA")
        .with_locale("ja-JP", 2, "JP")
        .with_locale("mn-Mong", 3, "CN")
        .with_locale("xx-XX", 7, "XX")
}

#[test]
fn activation_factory_lookup() {
    // main.c:1114-1145.
    for factory in ALL_FACTORIES {
        assert_eq!(
            dll_get_activation_factory(factory.runtime_class_name()),
            Ok(factory)
        );
    }
    assert_eq!(
        RUNTIME_CLASS_GLOBALIZATION_PREFERENCES,
        "Windows.System.UserProfile.GlobalizationPreferences" // tests:56
    );
    assert_eq!(RUNTIME_CLASS_LANGUAGE, "Windows.Globalization.Language"); // tests:238
    assert_eq!(
        dll_get_activation_factory("Windows.Globalization.Language\0junk"),
        Ok(ActivationFactory::Language)
    );
    assert_eq!(
        dll_get_activation_factory("Windows.Globalization.Calendar"),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(
        dll_get_activation_factory("windows.globalization.language"),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    assert_eq!(
        dll_get_activation_factory(""),
        Err(CLASS_E_CLASSNOTAVAILABLE)
    );
    // main.c:1108-1112 and libs/winecrt0/dll_canunload.c.
    assert_eq!(dll_get_class_object(), CLASS_E_CLASSNOTAVAILABLE);
    assert_eq!(dll_can_unload_now(), S_FALSE);
}

#[test]
fn factory_interfaces() {
    // tests:85-101, 274-291, 379-381, 397-398, 456-460.
    for factory in ALL_FACTORIES {
        for iid in [
            Iid::Unknown,
            Iid::Inspectable,
            Iid::AgileObject,
            Iid::ActivationFactory,
            factory.statics_iid(),
        ] {
            assert_eq!(factory.query_interface(iid), S_OK, "{factory:?} {iid:?}");
        }
        for iid in [Iid::Language, Iid::GeographicRegion, Iid::VectorViewHString] {
            assert_eq!(factory.query_interface(iid), E_NOINTERFACE);
        }
        assert_eq!(factory.get_iids(), E_NOTIMPL);
        assert_eq!(factory.get_runtime_class_name(), E_NOTIMPL);
        assert_eq!(factory.get_trust_level(), E_NOTIMPL);
    }
    assert_eq!(
        ActivationFactory::Language.query_interface(Iid::GlobalizationPreferencesStatics),
        E_NOINTERFACE
    );
    // The statics interfaces forward to the factory (main.c:686-691, 870-875, 1043).
    let statics: [(&dyn Inspectable, Iid); 4] = [
        (
            &GlobalizationPreferencesStatics,
            Iid::GlobalizationPreferencesStatics,
        ),
        (&LanguageFactory, Iid::LanguageFactory),
        (&GeographicRegionFactory, Iid::GeographicRegionFactory),
        (
            &ApplicationLanguagesStatics,
            Iid::ApplicationLanguagesStatics,
        ),
    ];
    for (object, own) in statics {
        assert_eq!(object.query_interface(Iid::Inspectable), S_OK);
        assert_eq!(object.query_interface(Iid::AgileObject), S_OK);
        assert_eq!(object.query_interface(Iid::ActivationFactory), S_OK);
        assert_eq!(object.query_interface(own), S_OK);
        assert_eq!(object.query_interface(Iid::IteratorHString), E_NOINTERFACE);
        assert_eq!(object.get_iids(), E_NOTIMPL);
    }
}

#[test]
fn activate_instance() {
    // tests:383-384; main.c:666-671 and 1022-1027 are stubs.
    assert_eq!(
        ActivationFactory::GeographicRegion.activate_instance(),
        Ok(GeographicRegion)
    );
    for factory in [
        ActivationFactory::GlobalizationPreferences,
        ActivationFactory::Language,
        ActivationFactory::ApplicationLanguages,
    ] {
        assert_eq!(factory.activate_instance(), Err(E_NOTIMPL));
    }
}

#[test]
fn globalization_preferences_languages_vector() {
    let locale = table();
    let statics = GlobalizationPreferencesStatics;
    // tests:104-118.
    assert_eq!(statics.home_geographic_region(&locale), Ok("US".to_owned()));

    // tests:122-189.
    let languages = statics.languages(&locale).unwrap();
    for iid in [
        Iid::Inspectable,
        Iid::AgileObject,
        Iid::VectorViewHString,
        Iid::IterableHString,
    ] {
        assert_eq!(languages.query_interface(iid), S_OK);
    }
    assert_eq!(
        languages.query_interface(Iid::IteratorHString),
        E_NOINTERFACE
    );
    assert_eq!(languages.get_runtime_class_name(), E_NOTIMPL);
    let size = languages.size();
    assert_eq!(size, 1);
    assert_eq!(languages.values(), ["en-US".to_owned()]);
    assert_eq!(languages.get_at(0), Ok("en-US".to_owned()));
    assert_eq!(languages.index_of("en-US"), (0, true));
    assert_eq!(languages.index_of("deadbeef"), (0, false));
    assert_eq!(languages.get_at(size), Err(E_BOUNDS));
    let mut items = [Some("deadbeef".to_owned())];
    assert_eq!(languages.get_many(size, &mut items), 0);
    assert_eq!(items, [None]);
    assert_eq!(languages.get_many(0, &mut items), 1);
    assert_eq!(items, [Some("en-US".to_owned())]);

    // tests:194-224 (todo_wine: Wine gives empty lists).
    assert_eq!(statics.calendars().map(|v| v.size()), Ok(0));
    assert_eq!(statics.clocks().map(|v| v.size()), Ok(0));
    assert_eq!(statics.currencies().map(|v| v.size()), Ok(0));
    // main.c:784-789.
    assert_eq!(statics.week_starts_on(), Err(E_NOTIMPL));
    assert_eq!(DayOfWeek::Saturday as i32, 6);
    assert_eq!(statics.get_trust_level(), E_NOTIMPL);
}

#[test]
fn globalization_preferences_failures_and_buffers() {
    let statics = GlobalizationPreferencesStatics;
    // GetUserDefaultLocaleName failure -> E_FAIL (main.c:758-759).
    let missing = LocaleTable::new("zz-ZZ", "001");
    assert_eq!(statics.languages(&missing), Err(E_FAIL));
    assert_eq!(
        statics.home_geographic_region(&missing),
        Ok("001".to_owned())
    );

    // country[16] (main.c:772-777): 15 units fit, 16 do not.
    let fits = "A".repeat(GEO_NAME_BUFFER_LEN - 1);
    let too_long = "A".repeat(GEO_NAME_BUFFER_LEN);
    assert_eq!(
        statics.home_geographic_region(&LocaleTable::new("en-US", &fits)),
        Ok(fits)
    );
    assert_eq!(
        statics.home_geographic_region(&LocaleTable::new("en-US", &too_long)),
        Err(E_FAIL)
    );

    // LOCALE_NAME_MAX_LENGTH (main.c:754-759), counted in UTF-16 units.
    let long_name = "x".repeat(LOCALE_NAME_MAX_LENGTH - 1);
    let locale = LocaleTable::new(&long_name, "US").with_locale(&long_name, 0, "US");
    assert_eq!(
        statics.languages(&locale).map(|v| v.values().to_vec()),
        Ok(vec![long_name])
    );
    let wide_name = "\u{1F600}".repeat(LOCALE_NAME_MAX_LENGTH / 2 + 1);
    let locale = LocaleTable::new(&wide_name, "US").with_locale(&wide_name, 0, "US");
    assert_eq!(statics.languages(&locale), Err(E_FAIL));

    // The user locale is matched like kernelbase compare_locale_names, and the
    // HSTRING is built with wcslen (main.c:763).
    let locale = LocaleTable::new("en_us", "US").with_locale("en-US", 0, "US");
    assert_eq!(
        statics.languages(&locale).unwrap().get_at(0).unwrap(),
        "en-US"
    );
    let locale = LocaleTable::new("x\0y", "U\0S").with_locale("x\0y", 0, "US");
    assert_eq!(statics.languages(&locale).unwrap().get_at(0).unwrap(), "x");
    assert_eq!(statics.home_geographic_region(&locale), Ok("U".to_owned()));
}

#[test]
fn language_creation_and_tag() {
    let locale = table();
    let factory = LanguageFactory;
    // tests:293-300.
    assert_eq!(
        factory.create_language(&locale, "test-tag"),
        Err(E_INVALIDARG)
    );
    // tests:302-313.
    let language = factory.create_language(&locale, "en-us").unwrap();
    assert_eq!(language.language_tag(), "en-US");
    assert_eq!(factory.create_language(&locale, "en_US").unwrap(), language);
    // The tag is read up to its first NUL (main.c:915).
    assert_eq!(
        factory
            .create_language(&locale, "en-us\0junk")
            .unwrap()
            .language_tag(),
        "en-US"
    );
    // A NULL/empty HSTRING names the invariant locale when it exists.
    assert_eq!(factory.create_language(&locale, ""), Err(E_INVALIDARG));
    let invariant = table().with_locale("", 0, "IV");
    assert_eq!(
        factory
            .create_language(&invariant, "")
            .unwrap()
            .language_tag(),
        ""
    );
    // buffer[LOCALE_NAME_MAX_LENGTH] (main.c:916-922).
    let long_name = "x".repeat(LOCALE_NAME_MAX_LENGTH);
    let long = table().with_locale(&long_name, 0, "XX");
    assert_eq!(
        factory.create_language(&long, &long_name),
        Err(E_INVALIDARG)
    );
    // main.c:532-551.
    assert_eq!(language.display_name(), Err(E_NOTIMPL));
    assert_eq!(language.native_name(), Err(E_NOTIMPL));
    assert_eq!(language.script(), Err(E_NOTIMPL));
}

#[test]
fn language_layout_direction() {
    let locale = table();
    let factory = LanguageFactory;
    // tests:244-248 and 330-342.
    for (tag, expect) in [
        ("en-US", LanguageLayoutDirection::LTR),
        ("ar-SA", LanguageLayoutDirection::RTL),
        ("ja-JP", LanguageLayoutDirection::TTB_LTR),
        ("mn-Mong", LanguageLayoutDirection::TTB_RTL),
        ("xx-XX", LanguageLayoutDirection(7)),
    ] {
        let language = factory.create_language(&locale, tag).unwrap();
        assert_eq!(language.query_interface(Iid::Language), S_OK);
        assert_eq!(language.query_interface(Iid::Language2), S_OK);
        assert_eq!(language.query_interface(Iid::AgileObject), S_OK);
        assert_eq!(
            language.query_interface(Iid::LanguageFactory),
            E_NOINTERFACE
        );
        assert_eq!(language.layout_direction(&locale), Ok(expect), "{tag}");
    }
    // GetLocaleInfoEx failure -> E_FAIL (main.c:578-580).
    let language = factory.create_language(&locale, "ar-SA").unwrap();
    let other = LocaleTable::new("en-US", "US").with_locale("en-US", 0, "US");
    assert_eq!(language.layout_direction(&other), Err(E_FAIL));
}

#[test]
fn geographic_region() {
    let locale = table();
    let region = ActivationFactory::GeographicRegion
        .activate_instance()
        .unwrap();
    // tests:386-391.
    for iid in [
        Iid::Unknown,
        Iid::Inspectable,
        Iid::AgileObject,
        Iid::GeographicRegion,
    ] {
        assert_eq!(region.query_interface(iid), S_OK);
    }
    assert_eq!(
        region.query_interface(Iid::ActivationFactory),
        E_NOINTERFACE
    );
    assert_eq!(region.code_two_letter(&locale), Ok("US".to_owned()));
    let saudi = LocaleTable::new("ar_sa", "SA").with_locale("ar-SA", 1, "SA");
    assert_eq!(region.code_two_letter(&saudi), Ok("SA".to_owned()));
    // geographic_region.c:102.
    assert_eq!(
        region.code_two_letter(&LocaleTable::new("zz-ZZ", "US")),
        Err(E_INVALIDARG)
    );
    // geographic_region.c:90-134.
    assert_eq!(region.code(), Err(E_NOTIMPL));
    assert_eq!(region.code_three_letter(), Err(E_NOTIMPL));
    assert_eq!(region.code_three_digit(), Err(E_NOTIMPL));
    assert_eq!(region.display_name(), Err(E_NOTIMPL));
    assert_eq!(region.native_name(), Err(E_NOTIMPL));
    assert_eq!(region.currencies_in_use(), Err(E_NOTIMPL));
    assert_eq!(region.get_iids(), E_NOTIMPL);
    // tests:400-403 (todo_wine) and geographic_region.c:256-261.
    assert_eq!(
        GeographicRegionFactory.create_geographic_region("US"),
        Err(E_NOTIMPL)
    );
}

#[test]
fn application_languages() {
    let locale = table();
    let statics = ApplicationLanguagesStatics;
    // tests:465-487.
    let languages = statics.languages(&locale).unwrap();
    assert!(languages.size() > 0);
    assert_eq!(languages.index_of("en-US"), (0, true));
    assert_eq!(
        statics.languages(&LocaleTable::new("zz-ZZ", "US")),
        Err(E_FAIL)
    );
    // main.c:1045-1082.
    assert_eq!(statics.primary_language_override(), Err(E_NOTIMPL));
    assert_eq!(statics.put_primary_language_override("fr-FR"), E_NOTIMPL);
    assert_eq!(statics.manifest_languages(), Err(E_NOTIMPL));
}

#[test]
fn vector_get_many_and_index_of() {
    // main.c:270-314.
    let vector = HStringVector::new(vec!["a".into(), "b".into(), "c".into(), "b".into()]);
    assert_eq!(vector.size(), 4);
    assert_eq!(vector.index_of("b"), (1, true));
    assert_eq!(vector.index_of("c"), (2, true));
    assert_eq!(vector.index_of("B"), (0, false));
    let mut items = vec![Some("stale".to_owned()); 6];
    assert_eq!(vector.get_many(1, &mut items), 3);
    assert_eq!(
        items,
        [
            Some("b".to_owned()),
            Some("c".to_owned()),
            Some("b".to_owned()),
            None,
            None,
            None
        ]
    );
    let mut two = [None, None];
    assert_eq!(vector.get_many(0, &mut two), 2);
    assert_eq!(two, [Some("a".to_owned()), Some("b".to_owned())]);
    assert_eq!(vector.get_many(u32::MAX, &mut two), 0);
    assert_eq!(two, [None, None]);
    assert_eq!(vector.get_many(0, &mut []), 0);
    assert_eq!(vector.get_at(u32::MAX), Err(E_BOUNDS));
}

#[test]
fn iterator_state_machine() {
    // main.c:108-141 and 359-375.
    let vector = HStringVector::new(vec!["a".into(), "b".into()]);
    let mut iter = vector.first();
    assert_eq!(iter.query_interface(Iid::IteratorHString), S_OK);
    assert_eq!(iter.query_interface(Iid::Inspectable), S_OK);
    assert_eq!(iter.query_interface(Iid::VectorViewHString), E_NOINTERFACE);
    assert_eq!(iter.get_trust_level(), E_NOTIMPL);
    assert_eq!(iter.index(), 0);
    assert!(iter.has_current());
    assert_eq!(iter.current(), Ok("a".to_owned()));
    let mut items = [None, None, None];
    assert_eq!(iter.get_many(&mut items), 2);
    assert_eq!(iter.index(), 0);
    assert!(iter.move_next());
    assert_eq!(iter.current(), Ok("b".to_owned()));
    let mut one = [Some("x".to_owned())];
    assert_eq!(iter.get_many(&mut one), 1);
    assert_eq!(one, [Some("b".to_owned())]);
    assert!(!iter.move_next());
    assert_eq!(iter.index(), 2);
    assert!(!iter.move_next());
    assert_eq!(iter.index(), 2);
    assert!(!iter.has_current());
    assert_eq!(iter.current(), Err(E_BOUNDS));
    assert_eq!(iter.get_many(&mut one), 0);
    assert_eq!(one, [None]);

    let empty = HStringVector::default();
    let mut iter = empty.first();
    assert!(!iter.has_current());
    assert!(!iter.move_next());
    assert_eq!(iter.index(), 0);
}

#[test]
fn locale_helpers() {
    // dlls/kernelbase/locale.c compare_locale_names.
    assert!(compare_locale_names("en_us", "EN-US"));
    assert!(compare_locale_names("En-Us", "en-US"));
    assert!(!compare_locale_names("en-US", "en-USA"));
    assert!(!compare_locale_names("en-GB", "en-US"));
    assert!(!compare_locale_names("é", "É"));
    assert_eq!(until_nul("abc\0def"), "abc");
    assert_eq!(until_nul("abc"), "abc");
    assert_eq!(until_nul(""), "");

    let locale = table();
    assert_eq!(locale.find("AR_sa").map(|e| e.country.as_str()), Some("SA"));
    assert_eq!(locale.find("fr-FR"), None);
    assert_eq!(locale.locale_name("fr-FR"), None);
    assert_eq!(locale.reading_layout("ar-sa"), Some(1));
    assert_eq!(locale.reading_layout("fr-FR"), None);
    assert_eq!(locale.user_default_country(), Some("US".to_owned()));
    assert_eq!(locale.user_default_locale_name(), Some("en-US".to_owned()));
    assert_eq!(locale.user_default_geo_name(), Some("US".to_owned()));
    assert_eq!(LocaleTable::new("zz", "US").user_default_country(), None);
}
