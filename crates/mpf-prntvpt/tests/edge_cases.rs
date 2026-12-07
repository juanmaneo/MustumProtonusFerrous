//! Edge-case tests for the ported prntvpt logic.
//!
//! These cover boundaries, every branch and the flag combinations. Expectations the
//! oracle harness did not print are marked `non-oracle`. They follow from the verbatim
//! Wine code but were not run under gcc.

use mpf_prntvpt::*;
use std::fmt::Debug;

fn metrics() -> DeviceMetrics {
    DeviceMetrics {
        logpixels_x: 300,
        logpixels_y: 300,
        physical_width: 2480,
        physical_height: 3508,
        horz_res: 2464,
        vert_res: 3484,
        physical_offset_x: 16,
        physical_offset_y: 24,
    }
}

/// Exercises the derived `Default`, `Clone`, `PartialEq` and `Debug` of `T`.
fn exercise_derives<T: Debug + Clone + PartialEq + Default>() {
    exercise_value(T::default());
}

fn exercise_value<T: Debug + Clone + PartialEq>(value: T) {
    assert_eq!(value.clone(), value);
    assert!(!format!("{value:?}").is_empty());
}

#[test]
fn derived_impls_are_exercised() {
    // non-oracle: derive coverage only; nested fields are reached through the parents
    exercise_derives::<Size>();
    exercise_derives::<Media>();
    exercise_derives::<Resolution>();
    exercise_derives::<Page>();
    exercise_derives::<Document>();
    exercise_derives::<Job>();
    exercise_derives::<Ticket>();
    exercise_derives::<Devmode>();
    exercise_derives::<DeviceMetrics>();
    exercise_derives::<ImageableArea>();
    // non-oracle: PaperOption has no Default, so its derives are called on a value
    exercise_value(PaperOption {
        media: "psk:ISOA4",
        display_name: "A4",
        width: 1,
        height: 2,
    });
}

#[test]
fn media_table_round_trips() {
    // non-oracle: every psk_media entry in both directions
    let table = [
        ("psk:NorthAmericaLetter", 1),
        ("psk:NorthAmericaLegal", 5),
        ("psk:NorthAmericaExecutive", 7),
        ("psk:ISOA3", 8),
        ("psk:ISOA4", 9),
        ("psk:ISOA5", 11),
        ("psk:JISB4", 12),
        ("psk:JISB5", 13),
    ];
    for (name, paper) in table {
        assert_eq!(media_to_paper(name), paper);
        assert_eq!(paper_to_media(paper), Some(name));
    }
}

#[test]
fn media_lookups_outside_table() {
    // non-oracle: empty, differently cased and padded names fall back to A4
    assert_eq!(media_to_paper(""), DMPAPER_A4);
    assert_eq!(media_to_paper("psk:isoa4"), DMPAPER_A4);
    assert_eq!(media_to_paper("psk:ISOA4 "), DMPAPER_A4);
    // non-oracle: codes outside the table have no media name
    assert_eq!(paper_to_media(0), None);
    assert_eq!(paper_to_media(-1), None);
    assert_eq!(paper_to_media(DMPAPER_A4 + 1), None);
}

#[test]
fn node_names_match_exactly() {
    // non-oracle: psf:ParameterInit is accepted; row 05 covers psf:Feature
    assert!(is_valid_node_name("psf:ParameterInit"));
    assert!(!is_valid_node_name("psf:feature"));
    assert!(!is_valid_node_name("psf:Feature "));
    assert!(!is_valid_node_name("psk:Feature"));
    assert!(!is_valid_node_name(""));
}

#[test]
fn option_name_fallbacks() {
    // non-oracle: explicit monochrome name, and the empty name falling back
    assert_eq!(
        page_output_color_from_option("psk:Monochrome"),
        DMCOLOR_MONOCHROME
    );
    assert_eq!(page_output_color_from_option(""), DMCOLOR_MONOCHROME);
    // non-oracle: portrait is the explicit name; unknown names fall back to portrait
    assert_eq!(
        page_orientation_from_option("psk:Portrait"),
        DMORIENT_PORTRAIT
    );
    assert_eq!(
        page_orientation_from_option("psk:Unknown"),
        DMORIENT_PORTRAIT
    );
    // non-oracle: uncollated is the explicit name; unknown names fall back to uncollated
    assert_eq!(
        document_collate_from_option("psk:Uncollated"),
        DMCOLLATE_FALSE
    );
    assert_eq!(document_collate_from_option("psk:Unknown"), DMCOLLATE_FALSE);
}

#[test]
fn scaling_from_option_branches() {
    // non-oracle: no psf:Option, parameter present: the parameter is used
    assert_eq!(page_scaling_from_option(None, Some(150)), 150);
    // non-oracle: no option and no parameter gives 100
    assert_eq!(page_scaling_from_option(None, None), 100);
    // non-oracle: psk:None ignores the parameter, as Wine returns before reading it
    assert_eq!(page_scaling_from_option(Some("psk:None"), Some(150)), 100);
    // non-oracle: an unknown option takes the parameter
    assert_eq!(page_scaling_from_option(Some("psk:Unknown"), Some(42)), 42);
    // non-oracle: negative parameters are kept; only a final 0 becomes 100
    assert_eq!(
        page_scaling_from_option(Some("psk:CustomSquare"), Some(-5)),
        -5
    );
    // non-oracle: psk:CustomSquare without its ParameterInit
    assert_eq!(
        page_scaling_from_option(Some("psk:CustomSquare"), None),
        100
    );
}

#[test]
fn option_writer_fallbacks() {
    // non-oracle: any colour other than DMCOLOR_COLOR is written as monochrome
    assert_eq!(page_output_color_option(0), "psk:Monochrome");
    // non-oracle: any orientation other than portrait is written as landscape
    assert_eq!(page_orientation_option(0), "psk:Landscape");
    // non-oracle: any collate flag other than DMCOLLATE_TRUE is written as uncollated
    assert_eq!(document_collate_option(2), "psk:Uncollated");
    // non-oracle: only 100 is psk:None; other scales, including 0 and negatives, are custom
    assert_eq!(page_scaling_option(100), "psk:None");
    assert_eq!(page_scaling_option(0), "psk:CustomSquare");
    assert_eq!(page_scaling_option(-5), "psk:CustomSquare");
}

#[test]
fn mul_div_zero_divisor() {
    // non-oracle: c == 0 for any operands; row 19 covers 7 * 25400 / 0
    assert_eq!(mul_div(5, 5, 0), -1);
    assert_eq!(mul_div(0, 0, 0), -1);
}

#[test]
fn mul_div_rounds_half_away_from_zero() {
    // non-oracle: half-way quotients for all four sign combinations
    assert_eq!(mul_div(1, 1, 2), 1);
    assert_eq!(mul_div(-1, 1, 2), -1);
    assert_eq!(mul_div(1, -1, 2), -1);
    assert_eq!(mul_div(-1, -1, 2), 1);
    // non-oracle: a negative divisor negates both operands first
    assert_eq!(mul_div(3, 1, -2), -2);
    assert_eq!(mul_div(3, -1, -2), 2);
    // non-oracle: zero product
    assert_eq!(mul_div(0, -5, 3), 0);
    // non-oracle: below and above one half
    assert_eq!(mul_div(1, 1, 3), 0);
    assert_eq!(mul_div(2, 1, 3), 1);
}

#[test]
fn mul_div_range_boundaries() {
    // non-oracle: i32::MAX and -i32::MAX are in range
    assert_eq!(mul_div(i32::MAX, 1, 1), i32::MAX);
    assert_eq!(mul_div(-i32::MAX, 1, 1), -i32::MAX);
    // non-oracle: i32::MIN is out of range, since the C check is ret < -2147483647
    assert_eq!(mul_div(i32::MIN, 1, 1), -1);
    // non-oracle: 2 * MAX / 2 is exactly MAX, so it stays in range
    assert_eq!(mul_div(i32::MAX, 2, 2), i32::MAX);
    // non-oracle: 2 * MAX / 1 and -2 * MAX / 1 overflow
    assert_eq!(mul_div(i32::MAX, 2, 1), -1);
    assert_eq!(mul_div(i32::MAX, -2, 1), -1);
}

#[test]
fn mul_div_int_min_inputs() {
    // non-oracle: the C code negates INT_MIN, which is undefined; the i64 port gives the exact quotient
    assert_eq!(mul_div(i32::MIN, -1, i32::MIN), -1);
    // non-oracle: 1 / INT_MIN is about -4.7e-10 and rounds to 0
    assert_eq!(mul_div(1, 1, i32::MIN), 0);
}

#[test]
fn pixels_to_mm_edges() {
    // non-oracle: zero pixels are zero millimetres
    assert_eq!(pixels_to_mm_x1000(0, 300), 0);
    // non-oracle: one inch is 25400 thousandths of a millimetre at any dpi
    assert_eq!(pixels_to_mm_x1000(600, 600), 25400);
    assert_eq!(pixels_to_mm_x1000(96, 96), 25400);
    // non-oracle: a negative dpi negates the divisor
    assert_eq!(pixels_to_mm_x1000(300, -300), -25400);
}

#[test]
fn imageable_area_orientation_branches() {
    // non-oracle: only portrait keeps the device axes; any other value takes the landscape branch
    let landscape = imageable_area(&metrics(), DMORIENT_LANDSCAPE);
    assert_eq!(imageable_area(&metrics(), 0), landscape);
    assert_eq!(imageable_area(&metrics(), 3), landscape);
}

#[test]
fn imageable_area_zero_dpi() {
    // non-oracle: zero logical pixels per inch makes every scaled value -1, MulDiv's error result
    assert_eq!(
        imageable_area(&DeviceMetrics::default(), DMORIENT_PORTRAIT),
        ImageableArea {
            imageable_size_width: -1,
            imageable_size_height: -1,
            origin_width: -1,
            origin_height: -1,
            extent_width: -1,
            extent_height: -1,
        }
    );
}

#[test]
fn paper_size_options_edges() {
    // non-oracle: empty input gives no options
    assert_eq!(paper_size_options(&[], &[], &[]).unwrap(), Vec::new());
    // non-oracle: only unknown paper codes give no options
    assert_eq!(
        paper_size_options(&[260], &[(1, 2)], &["x"]).unwrap(),
        Vec::new()
    );
    assert_eq!(
        paper_size_options(&[1], &[(2159, 2794)], &["Letter"]).unwrap(),
        vec![PaperOption {
            media: "psk:NorthAmericaLetter",
            display_name: "Letter",
            width: 215900,
            height: 279400,
        }]
    );
    let mismatch = paper_size_options(&[1, 9], &[(2159, 2794)], &["Letter", "A4"]).unwrap_err();
    assert!(matches!(&mismatch, PrntvptError::CapabilityListMismatch));
    assert_eq!(mismatch.hresult(), Some(E_FAIL));
    // non-oracle: the 100x scale wraps; C leaves this undefined, and oracle row 24 is excluded
    let options = paper_size_options(&[9], &[(30_000_000, 2970)], &["A4"]).unwrap();
    assert_eq!(options[0].width, -1_294_967_296);
    assert_eq!(options[0].height, 297_000);
}

#[test]
fn selection_namespaces_filter() {
    // non-oracle: an empty attribute list gives an empty string
    assert_eq!(selection_namespaces(&[]), "");
    // non-oracle: a bare xmlns attribute
    assert_eq!(
        selection_namespaces(&[("xmlns", "urn:x")]),
        "xmlns=\"urn:x\" "
    );
    // non-oracle: the match is exact and case-sensitive; only "xmlns:" with a colon counts
    assert_eq!(
        selection_namespaces(&[("xmlnsfoo", "v"), ("XMLNS", "v"), ("xmlns:", "v")]),
        "xmlns:=\"v\" "
    );
    // non-oracle: attribute order is kept
    assert_eq!(
        selection_namespaces(&[("xmlns:b", "2"), ("xmlns:a", "1")]),
        "xmlns:b=\"2\" xmlns:a=\"1\" "
    );
}

#[test]
fn public_devmode_conversion_ignores_unflagged_values() {
    let provider = provider_with_a4_default();
    let mut unflagged = Devmode {
        dm_size: DEVMODEW_SIZE,
        fields: 0,
        orientation: 2,
        paper_size: DMPAPER_LETTER as i16,
        paper_length: 1,
        paper_width: 1,
        scale: 50,
        copies: 3,
        default_source: 4,
        print_quality: 300,
        color: 1,
        y_resolution: 200,
        collate: 1,
        log_pixels: 96,
        ..Devmode::default()
    };
    let xml_with_ignored_values = pt_convert_devmode_to_print_ticket(
        Some(&provider),
        usize::from(DEVMODEW_SIZE),
        Some(&unflagged),
        PrintTicketScope::Page,
    )
    .unwrap();
    unflagged = Devmode {
        dm_size: DEVMODEW_SIZE,
        ..Devmode::default()
    };
    let xml_with_zero_values = pt_convert_devmode_to_print_ticket(
        Some(&provider),
        usize::from(DEVMODEW_SIZE),
        Some(&unflagged),
        PrintTicketScope::Page,
    )
    .unwrap();
    assert_eq!(xml_with_ignored_values, xml_with_zero_values);
    assert!(xml_with_ignored_values.contains("name=\"psk:ISOA4\""));
    assert!(!xml_with_ignored_values.contains("name=\"psk:DocumentCollate\""));
    assert!(!xml_with_ignored_values.contains("name=\"psk:JobCopiesAllDocuments\""));
}

#[test]
fn public_devmode_conversion_maps_all_flags_and_resolution_precedence() {
    let provider = provider_with_a4_default();
    let dm = Devmode {
        dm_size: DEVMODEW_SIZE,
        fields: DM_ORIENTATION
            | DM_PAPERSIZE
            | DM_PAPERLENGTH
            | DM_PAPERWIDTH
            | DM_SCALE
            | DM_COPIES
            | DM_DEFAULTSOURCE
            | DM_COLOR
            | DM_PRINTQUALITY
            | DM_YRESOLUTION
            | DM_COLLATE
            | DM_LOGPIXELS,
        orientation: 2,
        paper_size: DMPAPER_A4 as i16,
        paper_length: 297,
        paper_width: 210,
        scale: 90,
        copies: 3,
        default_source: 7,
        print_quality: 600,
        color: 2,
        y_resolution: 300,
        collate: 1,
        log_pixels: 72,
        ..Devmode::default()
    };
    let xml = pt_convert_devmode_to_print_ticket(
        Some(&provider),
        usize::from(DEVMODEW_SIZE),
        Some(&dm),
        PrintTicketScope::Job,
    )
    .unwrap();
    for expected in [
        "name=\"psk:MediaSizeWidth\"><psf:Value xsi:type=\"xsd:integer\">21000",
        "name=\"psk:MediaSizeHeight\"><psf:Value xsi:type=\"xsd:integer\">29700",
        "name=\"psk:ResolutionX\"><psf:Value xsi:type=\"xsd:integer\">72",
        "name=\"psk:ResolutionY\"><psf:Value xsi:type=\"xsd:integer\">72",
        "name=\"psk:DocumentCollate\"",
        "name=\"psk:JobInputBin\"",
        "name=\"psk:JobCopiesAllDocuments\"",
    ] {
        assert!(xml.contains(expected), "missing {expected}");
    }

    let round_trip = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(&xml),
        DefaultDevmodeType::User,
        PrintTicketScope::Job,
    )
    .unwrap();
    assert_eq!(round_trip.orientation, 2);
    assert_eq!(round_trip.paper_size, DMPAPER_A4 as i16);
    assert_eq!(
        (round_trip.paper_width, round_trip.paper_length),
        (210, 297)
    );
    assert_eq!(
        (round_trip.print_quality, round_trip.y_resolution),
        (72, 72)
    );
    assert_eq!(round_trip.scale, 90);
    assert_eq!(round_trip.color, 2);
    assert_eq!(
        (round_trip.copies, round_trip.default_source),
        (3, DMBIN_AUTO as i16)
    );
    assert_eq!(round_trip.collate, 1);
}

#[test]
fn public_devmode_conversion_preserves_resolution_field_precedence() {
    let provider = provider_with_a4_default();
    for (fields, print_quality, y_resolution, log_pixels, expected) in [
        (DM_YRESOLUTION, 0, 300, 0, (0, 300)),
        (DM_PRINTQUALITY, 600, 0, 0, (600, 600)),
        (DM_PRINTQUALITY | DM_YRESOLUTION, 600, 300, 0, (600, 300)),
        (
            DM_PRINTQUALITY | DM_YRESOLUTION | DM_LOGPIXELS,
            600,
            300,
            72,
            (72, 72),
        ),
    ] {
        let dm = Devmode {
            dm_size: DEVMODEW_SIZE,
            fields,
            print_quality,
            y_resolution,
            log_pixels,
            ..Devmode::default()
        };
        let xml = pt_convert_devmode_to_print_ticket(
            Some(&provider),
            usize::from(DEVMODEW_SIZE),
            Some(&dm),
            PrintTicketScope::Page,
        )
        .unwrap();
        let (x, y) = expected;
        assert!(xml.contains(&format!(
            "name=\"psk:ResolutionX\"><psf:Value xsi:type=\"xsd:integer\">{x}"
        )));
        assert!(xml.contains(&format!(
            "name=\"psk:ResolutionY\"><psf:Value xsi:type=\"xsd:integer\">{y}"
        )));
    }
}

#[test]
fn public_devmode_conversion_widens_signed_paper_sizes() {
    let provider = provider_with_a4_default();
    let dm = Devmode {
        dm_size: DEVMODEW_SIZE,
        fields: DM_PAPERWIDTH | DM_PAPERLENGTH,
        paper_width: i16::MAX,
        paper_length: i16::MIN,
        ..Devmode::default()
    };
    let xml = pt_convert_devmode_to_print_ticket(
        Some(&provider),
        usize::from(DEVMODEW_SIZE),
        Some(&dm),
        PrintTicketScope::Page,
    )
    .unwrap();
    assert!(xml.contains(">3276700</psf:Value>"));
    assert!(xml.contains(">-3276800</psf:Value>"));
}

#[test]
fn public_ticket_conversion_defaults_truncation_and_round_trip() {
    let provider = provider_with_a4_default();
    let defaults = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(EMPTY_TICKET),
        DefaultDevmodeType::User,
        PrintTicketScope::Job,
    )
    .unwrap();
    assert_eq!(defaults.dm_size, DEVMODEW_SIZE);
    assert_eq!(defaults.dm_driver_extra, 0);
    assert_eq!(defaults.fields, 0xAF1F);
    assert_eq!(defaults.paper_size, DMPAPER_A4 as i16);

    let ticket = r#"<psf:PrintTicket xmlns:psf="http://schemas.microsoft.com/windows/2003/08/printing/printschemaframework" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><psf:Feature name="psk:PageMediaSize"><psf:Option name="psk:ISOA4"><psf:ScoredProperty name="psk:MediaSizeWidth"><psf:Value xsi:type="xsd:integer">-150</psf:Value></psf:ScoredProperty><psf:ScoredProperty name="psk:MediaSizeHeight"><psf:Value xsi:type="xsd:integer">99</psf:Value></psf:ScoredProperty></psf:Option></psf:Feature><psf:ParameterInit name="psk:JobCopiesAllDocuments"><psf:Value xsi:type="xsd:integer">40000</psf:Value></psf:ParameterInit></psf:PrintTicket>"#;
    let converted = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(ticket),
        DefaultDevmodeType::Printer,
        PrintTicketScope::Job,
    )
    .unwrap();
    assert_eq!((converted.paper_width, converted.paper_length), (-1, 0));
    assert_eq!(converted.copies, -25_536);

    let dm = Devmode {
        dm_size: DEVMODEW_SIZE,
        fields: DM_ORIENTATION
            | DM_PAPERSIZE
            | DM_PAPERLENGTH
            | DM_PAPERWIDTH
            | DM_SCALE
            | DM_COPIES
            | DM_DEFAULTSOURCE
            | DM_COLOR
            | DM_PRINTQUALITY
            | DM_YRESOLUTION
            | DM_COLLATE,
        orientation: DMORIENT_PORTRAIT as i16,
        paper_size: DMPAPER_A4 as i16,
        paper_length: 297,
        paper_width: 210,
        scale: 100,
        copies: 2,
        default_source: DMBIN_AUTO as i16,
        print_quality: 600,
        color: DMCOLOR_MONOCHROME as i16,
        y_resolution: 300,
        collate: DMCOLLATE_TRUE as i16,
        ..Devmode::default()
    };
    let xml = pt_convert_devmode_to_print_ticket(
        Some(&provider),
        usize::from(DEVMODEW_SIZE),
        Some(&dm),
        PrintTicketScope::Job,
    )
    .unwrap();
    let back = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(&xml),
        DefaultDevmodeType::User,
        PrintTicketScope::Job,
    )
    .unwrap();
    assert_eq!(back.orientation, dm.orientation);
    assert_eq!(back.paper_size, dm.paper_size);
    assert_eq!(back.paper_width, dm.paper_width);
    assert_eq!(back.paper_length, dm.paper_length);
    assert_eq!(back.scale, dm.scale);
    assert_eq!(back.copies, dm.copies);
    assert_eq!(back.default_source, dm.default_source);
    assert_eq!(back.print_quality, dm.print_quality);
    assert_eq!(back.color, dm.color);
    assert_eq!(back.y_resolution, dm.y_resolution);
    assert_eq!(back.collate, dm.collate);
}

#[test]
fn public_conversion_and_merge_respect_scopes() {
    let provider = provider_with_a4_default();
    let ticket = r#"<psf:PrintTicket xmlns:psf="http://schemas.microsoft.com/windows/2003/08/printing/printschemaframework" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><psf:Feature name="psk:PageOrientation"><psf:Option name="psk:Landscape"/></psf:Feature><psf:Feature name="psk:DocumentCollate"><psf:Option name="psk:Collated"/></psf:Feature><psf:ParameterInit name="psk:JobCopiesAllDocuments"><psf:Value xsi:type="xsd:integer">5</psf:Value></psf:ParameterInit></psf:PrintTicket>"#;
    let page = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(ticket),
        DefaultDevmodeType::User,
        PrintTicketScope::Page,
    )
    .unwrap();
    let document = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(ticket),
        DefaultDevmodeType::Printer,
        PrintTicketScope::Document,
    )
    .unwrap();
    let job = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(ticket),
        DefaultDevmodeType::User,
        PrintTicketScope::Job,
    )
    .unwrap();
    assert_eq!(page.orientation, DMORIENT_LANDSCAPE as i16);
    assert_eq!(page.collate, DMCOLLATE_FALSE as i16);
    assert_eq!(page.copies, 0);
    assert_eq!(document.collate, DMCOLLATE_TRUE as i16);
    assert_eq!(document.copies, 0);
    assert_eq!(job.collate, DMCOLLATE_TRUE as i16);
    assert_eq!(job.copies, 5);

    let merged = pt_merge_and_validate_print_ticket(
        Some(&provider),
        Some(ticket),
        Some(r#"<psf:PrintTicket xmlns:psf="http://schemas.microsoft.com/windows/2003/08/printing/printschemaframework" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><psf:Feature name="psk:PageOrientation"><psf:Option name="psk:Portrait"/></psf:Feature><psf:ParameterInit name="psk:JobCopiesAllDocuments"><psf:Value xsi:type="xsd:integer">7</psf:Value></psf:ParameterInit></psf:PrintTicket>"#),
        PrintTicketScope::Job,
    ).unwrap();
    assert_eq!(merged.status, S_PT_NO_CONFLICT);
    assert!(merged.ticket_xml.contains("name=\"psk:Portrait\""));
    assert!(merged.ticket_xml.contains(">7</psf:Value>"));
    verify_print_ticket(&merged.ticket_xml).expect("merged ticket should verify");
}

#[derive(Clone, Default)]
struct TestBackend {
    profile: PrinterProfile,
}

impl PrinterBackend for TestBackend {
    fn open_printer(&self, _printer: &str) -> Result<PrinterProfile, BackendError> {
        Ok(self.profile.clone())
    }
}

struct FailingBackend;

impl PrinterBackend for FailingBackend {
    fn open_printer(&self, _printer: &str) -> Result<PrinterProfile, BackendError> {
        Err(BackendError::new(5, "access denied"))
    }
}

const EMPTY_TICKET: &str = r#"<psf:PrintTicket xmlns:psf="http://schemas.microsoft.com/windows/2003/08/printing/printschemaframework"/>"#;

fn provider_with_a4_default() -> PrintProvider {
    let backend = TestBackend {
        profile: PrinterProfile {
            default_devmode: Devmode {
                fields: DM_PAPERSIZE,
                paper_size: DMPAPER_A4 as i16,
                ..Devmode::default()
            },
            ..PrinterProfile::default()
        },
    };
    pt_open_provider(&backend, "test-printer", 1).unwrap()
}

fn capable_backend() -> TestBackend {
    TestBackend {
        profile: PrinterProfile {
            capabilities: PrinterCapabilities {
                papers: PaperCapabilities {
                    paper_codes: vec![DMPAPER_A4 as u16],
                    sizes_tenths_mm: vec![(2100, 2970)],
                    display_names: vec!["A4 & <Office>".to_owned()],
                },
                device_metrics: Some(metrics()),
                resolutions: vec![(600, 600)],
                bins: vec![DMBIN_AUTO as u16],
                ..PrinterCapabilities::default()
            },
            ..PrinterProfile::default()
        },
    }
}

#[test]
fn public_ticket_parser_reports_xml_and_format_errors() {
    verify_print_ticket(EMPTY_TICKET).unwrap();

    let malformed = verify_print_ticket("<psf:PrintTicket>").unwrap_err();
    assert!(matches!(&malformed, PrntvptError::Xml(_)));
    assert_eq!(malformed.hresult(), Some(E_FAIL));

    let wrong_root = verify_print_ticket("<PrintTicket/>").unwrap_err();
    assert!(matches!(&wrong_root, PrntvptError::TicketFormat));
    assert_eq!(wrong_root.hresult(), Some(E_PRINTTICKET_FORMAT));

    let wrong_child = verify_print_ticket(
        r#"<psf:PrintTicket xmlns:psf="http://schemas.microsoft.com/windows/2003/08/printing/printschemaframework"><psf:Property name="x"/></psf:PrintTicket>"#,
    );
    assert!(matches!(wrong_child, Err(PrntvptError::TicketFormat)));
}

#[test]
fn public_provider_open_close_and_version_paths() {
    let backend = TestBackend::default();
    assert!(matches!(
        pt_open_provider(&backend, "printer", 0),
        Err(PrntvptError::InvalidArgument)
    ));

    let mut provider = pt_open_provider(&backend, "printer", 1).unwrap();
    assert_eq!(provider.printer_name(), "printer");
    pt_close_provider(Some(&mut provider)).expect("provider should close");
    assert_eq!(
        pt_close_provider(Some(&mut provider))
            .unwrap_err()
            .hresult(),
        Some(E_HANDLE)
    );
    assert_eq!(
        pt_close_provider(None).unwrap_err().hresult(),
        Some(E_HANDLE)
    );

    let (mut provider, version) = pt_open_provider_ex(&backend, "printer-ex", 3, 99).unwrap();
    assert_eq!(provider.printer_name(), "printer-ex");
    assert_eq!(version, 1);
    pt_close_provider(Some(&mut provider)).unwrap();
    assert!(matches!(
        pt_open_provider_ex(&backend, "printer", 0, 1),
        Err(PrntvptError::InvalidArgument)
    ));

    let (mut bound, version) = bind_pt_provider_thunk(&backend, "bound", 2, 1).unwrap();
    assert_eq!(version, 1);
    unbind_pt_provider_thunk(Some(&mut bound)).unwrap();

    let open_error = match pt_open_provider(&FailingBackend, "denied", 1) {
        Err(error) => error,
        Ok(_) => panic!("failing backend unexpectedly opened a provider"),
    };
    assert_eq!(open_error.hresult(), Some(hresult_from_win32(5)));
    assert_eq!(
        pt_query_schema_version_support("printer")
            .unwrap_err()
            .hresult(),
        Some(E_NOTIMPL)
    );
    assert_eq!(pt_release_memory(None), S_OK);
    assert_eq!(pt_release_memory(Some(vec![1, 2, 3])), S_OK);
}

#[test]
fn public_provider_handles_are_thread_affine() {
    let backend = TestBackend::default();
    let provider = pt_open_provider(&backend, "printer", 1).unwrap();
    let (mut provider, wrong_thread_hresult) = std::thread::spawn(move || {
        let mut provider = provider;
        let error = pt_close_provider(Some(&mut provider)).unwrap_err();
        (provider, error.hresult())
    })
    .join()
    .unwrap();

    assert_eq!(wrong_thread_hresult, Some(E_HANDLE));
    pt_close_provider(Some(&mut provider)).unwrap();
}

#[test]
fn public_capabilities_xml_and_failure_paths() {
    let backend = capable_backend();
    let provider = pt_open_provider(&backend, "printer", 1).unwrap();
    let xml = pt_get_print_capabilities(Some(&provider), Some(EMPTY_TICKET)).unwrap();
    assert!(xml.starts_with("<?xml version=\"1.0\""));
    assert!(xml.contains("<psf:PrintCapabilities"));
    assert!(xml.contains("name=\"psk:PageMediaSize\""));
    assert!(xml.contains("A4 &amp; &lt;Office&gt;"));
    assert!(xml.contains("name=\"psk:PageImageableSize\""));
    assert!(xml.contains("name=\"psk:JobCopiesAllDocuments\""));

    assert!(matches!(
        pt_get_print_capabilities(None, Some(EMPTY_TICKET)),
        Err(PrntvptError::InvalidArgument)
    ));
    assert!(matches!(
        pt_get_print_capabilities(Some(&provider), None),
        Err(PrntvptError::InvalidArgument)
    ));
    assert!(matches!(
        pt_get_print_capabilities(Some(&provider), Some("<not-xml")),
        Err(PrntvptError::Xml(_))
    ));

    let mut no_metrics = capable_backend();
    no_metrics.profile.capabilities.device_metrics = None;
    let no_metrics_provider = pt_open_provider(&no_metrics, "printer", 1).unwrap();
    let error =
        pt_get_print_capabilities(Some(&no_metrics_provider), Some(EMPTY_TICKET)).unwrap_err();
    assert!(matches!(
        &error,
        PrntvptError::CapabilityUnavailable {
            capability: "CreateDCW",
            win32_error: 0
        }
    ));
    assert_eq!(error.hresult(), Some(S_OK));

    let mut no_papers = capable_backend();
    no_papers
        .profile
        .capabilities
        .papers
        .sizes_tenths_mm
        .clear();
    let no_papers_provider = pt_open_provider(&no_papers, "printer", 1).unwrap();
    assert!(matches!(
        pt_get_print_capabilities(Some(&no_papers_provider), Some(EMPTY_TICKET)),
        Err(PrntvptError::CapabilityUnavailable {
            capability: "DC_PAPERSIZE",
            ..
        })
    ));

    let mut no_resolutions = capable_backend();
    no_resolutions.profile.capabilities.resolutions.clear();
    let no_resolutions_provider = pt_open_provider(&no_resolutions, "printer", 1).unwrap();
    assert!(matches!(
        pt_get_print_capabilities(Some(&no_resolutions_provider), Some(EMPTY_TICKET)),
        Err(PrntvptError::CapabilityUnavailable {
            capability: "DC_ENUMRESOLUTIONS",
            ..
        })
    ));

    let mut no_bins = capable_backend();
    no_bins.profile.capabilities.bins.clear();
    let no_bins_provider = pt_open_provider(&no_bins, "printer", 1).unwrap();
    assert!(matches!(
        pt_get_print_capabilities(Some(&no_bins_provider), Some(EMPTY_TICKET)),
        Err(PrntvptError::CapabilityUnavailable {
            capability: "DC_BINS",
            ..
        })
    ));
}

#[test]
fn capabilities_parse_ticket_orientation_for_imageable_area() {
    let backend = capable_backend();
    let provider = pt_open_provider(&backend, "printer", 1).unwrap();
    let ticket = |orientation: &str| {
        format!(
            r#"<psf:PrintTicket xmlns:psf="http://schemas.microsoft.com/windows/2003/08/printing/printschemaframework"><psf:Feature name="psk:PageOrientation"><psf:Option name="psk:{orientation}"/></psf:Feature></psf:PrintTicket>"#
        )
    };

    let portrait = pt_get_print_capabilities(Some(&provider), Some(&ticket("Portrait"))).unwrap();
    assert!(portrait.contains(
        "<psf:Property name=\"psk:ImageableSizeWidth\"><psf:Value xsi:type=\"xsd:integer\">209973</psf:Value>"
    ));

    let landscape = pt_get_print_capabilities(Some(&provider), Some(&ticket("Landscape"))).unwrap();
    assert!(landscape.contains(
        "<psf:Property name=\"psk:ImageableSizeWidth\"><psf:Value xsi:type=\"xsd:integer\">297011</psf:Value>"
    ));
}

#[test]
fn public_export_alias_stub_and_hresult_metadata() {
    assert_eq!(
        export_kind("BindPTProviderThunk"),
        Some(ExportKind::Alias("PTOpenProviderEx"))
    );
    assert_eq!(
        export_kind("UnbindPTProviderThunk"),
        Some(ExportKind::Alias("PTCloseProvider"))
    );
    assert_eq!(
        resolve_export("BindPTProviderThunk").unwrap().name,
        "PTOpenProviderEx"
    );
    assert_eq!(
        resolve_export("UnbindPTProviderThunk").unwrap().name,
        "PTCloseProvider"
    );
    assert_eq!(resolve_export("NotAnExport"), None);

    let stub = wine_stub_exception("GetSchemaVersionThunk").unwrap();
    assert_eq!(stub.code, EXCEPTION_WINE_STUB);
    assert_eq!(stub.flags, EXCEPTION_NONCONTINUABLE);
    assert_eq!(stub.number_parameters, 2);
    assert_eq!(stub.module, "prntvpt.dll");
    assert_eq!(stub.function, "GetSchemaVersionThunk");
    assert!(matches!(
        wine_stub_exception("PTCloseProvider"),
        Err(PrntvptError::InvalidArgument)
    ));
    assert!(matches!(
        wine_stub_exception("NotAnExport"),
        Err(PrntvptError::UnknownExport(_))
    ));

    assert_eq!(hresult_from_win32(0), S_OK);
    assert_eq!(hresult_from_win32(5), 0x8007_0005_u32 as i32);
    assert_eq!(PrntvptError::NotImplemented.hresult(), Some(E_NOTIMPL));
    assert_eq!(PrntvptError::InvalidArgument.hresult(), Some(E_INVALIDARG));
    assert_eq!(PrntvptError::WineStub("stub").hresult(), None);
    assert_eq!(
        PrntvptError::UnknownExport("missing".to_owned()).hresult(),
        None
    );
}
