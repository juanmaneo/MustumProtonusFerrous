use mpf_prntvpt::*;

const FRAMEWORK_NAMESPACE: &str = "urn:mpf:print-schema-framework";
const KEYWORDS_NAMESPACE: &str = "urn:mpf:print-schema-keywords";
const XSI_NAMESPACE: &str = "urn:mpf:xsi";
const XSD_NAMESPACE: &str = "urn:mpf:xsd";

#[derive(Debug)]
struct TestBackend {
    profile: PrinterProfile,
}

impl PrinterBackend for TestBackend {
    fn open_printer(&self, _printer: &str) -> Result<PrinterProfile, BackendError> {
        Ok(self.profile.clone())
    }
}

fn open_provider(default_devmode: Devmode) -> PrintProvider {
    let backend = TestBackend {
        profile: PrinterProfile {
            default_devmode,
            ..PrinterProfile::default()
        },
    };
    pt_open_provider(&backend, "test-printer", 1).expect("provider should open")
}

fn open_capability_provider(display_name: String) -> PrintProvider {
    let backend = TestBackend {
        profile: PrinterProfile {
            default_devmode: Devmode {
                fields: DM_ORIENTATION,
                orientation: i16::try_from(DMORIENT_PORTRAIT).expect("orientation fits in SHORT"),
                ..Devmode::default()
            },
            capabilities: PrinterCapabilities {
                papers: PaperCapabilities {
                    paper_codes: vec![u16::try_from(DMPAPER_A4).expect("paper code fits in WORD")],
                    sizes_tenths_mm: vec![(2100, 2970)],
                    display_names: vec![display_name],
                },
                device_metrics: Some(DeviceMetrics {
                    logpixels_x: 300,
                    logpixels_y: 300,
                    physical_width: 2480,
                    physical_height: 3508,
                    horz_res: 2464,
                    vert_res: 3484,
                    physical_offset_x: 16,
                    physical_offset_y: 24,
                }),
                resolutions: vec![(600, 600)],
                bins: vec![u16::try_from(DMBIN_AUTO).expect("bin code fits in WORD")],
                ..PrinterCapabilities::default()
            },
        },
    };
    pt_open_provider(&backend, "capability-printer", 1).expect("provider should open")
}

fn print_ticket(children: &str) -> String {
    format!(
        "<psf:PrintTicket xmlns:psf=\"{FRAMEWORK_NAMESPACE}\" xmlns:psk=\"{KEYWORDS_NAMESPACE}\" xmlns:xsi=\"{XSI_NAMESPACE}\" xmlns:xsd=\"{XSD_NAMESPACE}\">{children}</psf:PrintTicket>"
    )
}

fn feature(name: &str, option: Option<&str>, children: &str) -> String {
    let option_xml = match option {
        Some(option_name) => format!("<psf:Option name=\"{option_name}\">{children}</psf:Option>"),
        None => String::new(),
    };
    format!("<psf:Feature name=\"{name}\">{option_xml}</psf:Feature>")
}

fn integer_property(name: &str, value: &str) -> String {
    format!(
        "<psf:ScoredProperty name=\"{name}\"><psf:Value xsi:type=\"xsd:integer\">{value}</psf:Value></psf:ScoredProperty>"
    )
}

fn parameter(name: &str, value: &str) -> String {
    format!(
        "<psf:ParameterInit name=\"{name}\"><psf:Value xsi:type=\"xsd:integer\">{value}</psf:Value></psf:ParameterInit>"
    )
}

fn default_devmode() -> Devmode {
    Devmode {
        fields: DM_ORIENTATION
            | DM_PAPERSIZE
            | DM_PAPERWIDTH
            | DM_PAPERLENGTH
            | DM_SCALE
            | DM_COPIES
            | DM_DEFAULTSOURCE
            | DM_COLOR
            | DM_PRINTQUALITY
            | DM_YRESOLUTION
            | DM_COLLATE,
        orientation: i16::try_from(DMORIENT_LANDSCAPE).expect("orientation fits in SHORT"),
        paper_size: i16::try_from(DMPAPER_A4).expect("paper code fits in SHORT"),
        paper_width: 850,
        paper_length: 1100,
        scale: 125,
        copies: 3,
        default_source: 4,
        color: i16::try_from(DMCOLOR_COLOR).expect("color mode fits in SHORT"),
        print_quality: 600,
        y_resolution: 1200,
        collate: i16::try_from(DMCOLLATE_TRUE).expect("collate mode fits in SHORT"),
        ..Devmode::default()
    }
}

#[test]
fn public_devmode_size_validation_covers_header_extra_and_flag_boundaries() {
    let short_header = Devmode {
        dm_size: 75,
        ..Devmode::default()
    };
    assert!(matches!(
        short_header.validate_buffer_size(76),
        Err(PrntvptError::InvalidDevmode)
    ));

    let minimum_header = Devmode {
        dm_size: DEVMODE_FIELDS_SIZE,
        ..Devmode::default()
    };
    assert!(matches!(
        minimum_header.validate_buffer_size(75),
        Err(PrntvptError::InvalidDevmode)
    ));
    minimum_header
        .validate_buffer_size(76)
        .expect("76-byte header should validate");

    let extra_bytes = Devmode {
        dm_size: DEVMODE_FIELDS_SIZE,
        dm_driver_extra: 10,
        ..Devmode::default()
    };
    assert!(matches!(
        extra_bytes.validate_buffer_size(85),
        Err(PrntvptError::InvalidDevmode)
    ));
    extra_bytes
        .validate_buffer_size(86)
        .expect("buffer including driver-extra bytes should validate");

    let field_ends = [
        (DM_ORIENTATION, 78),
        (DM_PAPERSIZE, 80),
        (DM_PAPERLENGTH, 82),
        (DM_PAPERWIDTH, 84),
        (DM_SCALE, 86),
        (DM_COPIES, 88),
        (DM_DEFAULTSOURCE, 90),
        (DM_PRINTQUALITY, 92),
        (0x0000_0020, 84),
        (0x0000_0080, 88),
        (0x2000_0000, 92),
        (DM_COLOR, 94),
        (0x0000_1000, 96),
        (DM_YRESOLUTION, 98),
        (0x0000_4000, 100),
        (DM_COLLATE, 102),
        (0x0001_0000, 166),
        (DM_LOGPIXELS, 168),
        (0x0004_0000, 172),
        (0x0008_0000, 176),
        (0x0010_0000, 180),
        (0x0020_0000, 184),
        (0x0000_0040, 184),
        (0x0040_0000, 188),
        (0x0080_0000, 192),
        (0x0100_0000, 196),
        (0x0200_0000, 200),
        (0x0400_0000, 204),
        (0x0800_0000, 216),
        (0x1000_0000, 220),
    ];

    for (field_flag, required_size) in field_ends {
        let size_at_end = u16::try_from(required_size).expect("DEVMODE offset fits in WORD");
        let valid_field = Devmode {
            dm_size: size_at_end,
            fields: field_flag,
            ..Devmode::default()
        };
        valid_field
            .validate_buffer_size(required_size)
            .expect("each flagged field should validate at its ending byte");

        let too_short_size = u16::try_from(required_size - 1).expect("DEVMODE offset fits in WORD");
        let short_field = Devmode {
            dm_size: too_short_size,
            fields: field_flag,
            ..Devmode::default()
        };
        assert!(matches!(
            short_field.validate_buffer_size(required_size),
            Err(PrntvptError::InvalidDevmode)
        ));
    }

    let unknown_fields = Devmode {
        dm_size: DEVMODE_FIELDS_SIZE,
        fields: 0x4000_0000,
        ..Devmode::default()
    };
    unknown_fields
        .validate_buffer_size(usize::from(DEVMODE_FIELDS_SIZE))
        .expect("unknown DEVMODE flags are ignored");
}

#[test]
fn public_ticket_conversion_reads_every_scope_and_preserves_defaults() {
    let provider = open_provider(default_devmode());
    let media_body = format!(
        "{}{}",
        integer_property("psk:MediaSizeWidth", "297000"),
        integer_property("psk:MediaSizeHeight", "420000")
    );
    let page_features = format!(
        "{}{}{}{}{}",
        feature("psk:PageMediaSize", Some("psk:ISOA3"), &media_body),
        feature("psk:PageOutputColor", Some("psk:Color"), ""),
        feature("psk:PageScaling", Some("psk:CustomSquare"), ""),
        feature(
            "psk:PageResolution",
            Some("psk:Resolution"),
            &format!(
                "{}{}",
                integer_property("psk:ResolutionX", "1200"),
                integer_property("psk:ResolutionY", "2400")
            )
        ),
        feature("psk:PageOrientation", Some("psk:Portrait"), "")
    );
    let document_features = feature("psk:DocumentCollate", Some("psk:Uncollated"), "");
    let job_features = format!(
        "{}{}",
        feature("psk:JobInputBin", Some("psk:ManualFeed"), ""),
        parameter("psk:JobCopiesAllDocuments", "9")
    );
    let complete_xml = print_ticket(&format!(
        "{page_features}{document_features}{job_features}{}",
        parameter("psk:PageScalingScale", "135")
    ));

    verify_print_ticket(&complete_xml).expect("complete PrintTicket should verify");
    let job_result = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(&complete_xml),
        DefaultDevmodeType::User,
        PrintTicketScope::Job,
    )
    .expect("job-scoped ticket should convert");
    assert_eq!(
        job_result.paper_size,
        i16::try_from(DMPAPER_A3).expect("paper code fits")
    );
    assert_eq!(job_result.paper_width, 2970);
    assert_eq!(job_result.paper_length, 4200);
    assert_eq!(
        job_result.color,
        i16::try_from(DMCOLOR_COLOR).expect("color mode fits")
    );
    assert_eq!(job_result.scale, 135);
    assert_eq!(job_result.print_quality, 1200);
    assert_eq!(job_result.y_resolution, 2400);
    assert_eq!(
        job_result.orientation,
        i16::try_from(DMORIENT_PORTRAIT).expect("orientation fits")
    );
    assert_eq!(
        job_result.collate,
        i16::try_from(DMCOLLATE_FALSE).expect("collate mode fits")
    );
    assert_eq!(
        job_result.default_source,
        i16::try_from(DMBIN_AUTO).expect("bin code fits")
    );
    assert_eq!(job_result.copies, 9);

    let page_result = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(&complete_xml),
        DefaultDevmodeType::Printer,
        PrintTicketScope::Page,
    )
    .expect("page-scoped ticket should convert");
    assert_eq!(
        page_result.collate,
        i16::try_from(DMCOLLATE_TRUE).expect("collate mode fits")
    );
    assert_eq!(page_result.default_source, 4);
    assert_eq!(page_result.copies, 3);

    let empty_xml = print_ticket("");
    let unchanged = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(&empty_xml),
        DefaultDevmodeType::User,
        PrintTicketScope::Job,
    )
    .expect("empty ticket should retain provider defaults");
    assert_eq!(
        unchanged.orientation,
        i16::try_from(DMORIENT_LANDSCAPE).expect("orientation fits")
    );
    assert_eq!(unchanged.scale, 125);
    assert_eq!(unchanged.paper_width, 850);
    assert_eq!(unchanged.copies, 3);
}

#[test]
fn public_ticket_parser_handles_missing_options_fallbacks_and_bad_values() {
    let provider = open_provider(default_devmode());
    let no_option_features = format!(
        "{}{}{}{}{}{}{}{}",
        "\n",
        "<psf:Feature name=\"psk:PageMediaSize\"/>",
        "<psf:Feature name=\"psk:PageOutputColor\"/>",
        "<psf:Feature name=\"psk:PageScaling\"/>",
        "<psf:Feature name=\"psk:PageResolution\"/>",
        feature("psk:PageOrientation", None, ""),
        feature("psk:DocumentCollate", None, ""),
        feature("psk:JobInputBin", None, "")
    );
    let missing_options_xml = print_ticket(&format!(
        "{no_option_features}{}",
        "<psf:ParameterInit name=\"psk:JobCopiesAllDocuments\"/>"
    ));
    let missing_options = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(&missing_options_xml),
        DefaultDevmodeType::User,
        PrintTicketScope::Job,
    )
    .expect("features with absent options should keep their initialized fields");
    assert_eq!(
        missing_options.paper_size,
        i16::try_from(DMPAPER_A4).expect("paper code fits")
    );
    assert_eq!(
        missing_options.color,
        i16::try_from(DMCOLOR_COLOR).expect("color mode fits")
    );
    assert_eq!(
        missing_options.orientation,
        i16::try_from(DMORIENT_LANDSCAPE).expect("orientation fits")
    );
    assert_eq!(
        missing_options.collate,
        i16::try_from(DMCOLLATE_TRUE).expect("collate mode fits")
    );
    assert_eq!(missing_options.default_source, 4);
    assert_eq!(missing_options.copies, 3);
    assert_eq!(missing_options.scale, 100);

    let unnamed_options = format!(
        "{}{}{}{}{}{}",
        "<psf:Feature name=\"psk:PageMediaSize\"><psf:Option>",
        integer_property("psk:MediaSizeWidth", "250000"),
        integer_property("psk:MediaSizeHeight", "350000"),
        "</psf:Option></psf:Feature>",
        "<psf:Feature name=\"psk:PageOrientation\"><psf:Option/></psf:Feature>",
        "<psf:Feature name=\"psk:DocumentCollate\"><psf:Option/></psf:Feature>"
    );
    let unnamed_job_fields = format!(
        "{}{}",
        "<psf:Feature name=\"psk:JobInputBin\"><psf:Option/></psf:Feature>",
        "<psf:ParameterInit name=\"psk:JobCopiesAllDocuments\"><psf:Value xsi:type=\"xsd:string\">bad</psf:Value></psf:ParameterInit>"
    );
    let unnamed_xml = print_ticket(&format!("{unnamed_options}{unnamed_job_fields}"));
    let unnamed_result = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(&unnamed_xml),
        DefaultDevmodeType::User,
        PrintTicketScope::Job,
    )
    .expect("unnamed options and invalid copies should preserve defaults");
    assert_eq!(
        unnamed_result.paper_size,
        i16::try_from(DMPAPER_A4).expect("paper code fits")
    );
    assert_eq!(unnamed_result.paper_width, 2500);
    assert_eq!(unnamed_result.paper_length, 3500);
    assert_eq!(
        unnamed_result.orientation,
        i16::try_from(DMORIENT_LANDSCAPE).expect("orientation fits")
    );
    assert_eq!(
        unnamed_result.collate,
        i16::try_from(DMCOLLATE_TRUE).expect("collate mode fits")
    );
    assert_eq!(unnamed_result.default_source, 4);
    assert_eq!(unnamed_result.copies, 3);

    let fallback_fields = format!(
        "{}{}{}{}{}{}",
        feature("psk:PageOutputColor", Some("psk:UnexpectedColor"), ""),
        feature("psk:PageOrientation", Some("psk:UnexpectedOrientation"), ""),
        feature("psk:DocumentCollate", Some("psk:UnexpectedCollation"), ""),
        feature("psk:PageScaling", Some("psk:CustomSquare"), ""),
        parameter("psk:PageScalingScale", "2147483648"),
        feature(
            "psk:PageResolution",
            Some("psk:Resolution"),
            &format!(
                "{}{}",
                integer_property("psk:ResolutionX", "-300"),
                "<psf:ScoredProperty name=\"psk:ResolutionY\"><psf:Value xsi:type=\"xsd:string\">bad</psf:Value></psf:ScoredProperty>"
            )
        )
    );
    let fallback_xml = print_ticket(&format!(
        "{fallback_fields}{}",
        "<psf:Feature name=\"psk:PageMediaSize\"><psf:Option name=\"psk:ISOA4\"><psf:ScoredProperty name=\"psk:MediaSizeWidth\"><psf:Value xsi:type=\"xsd:integer\">2147483648</psf:Value></psf:ScoredProperty></psf:Option></psf:Feature>"
    ));
    let fallback_result = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(&fallback_xml),
        DefaultDevmodeType::User,
        PrintTicketScope::Job,
    )
    .expect("unknown options and invalid numeric values should use Wine fallbacks");
    assert_eq!(
        fallback_result.color,
        i16::try_from(DMCOLOR_MONOCHROME).expect("color mode fits")
    );
    assert_eq!(
        fallback_result.orientation,
        i16::try_from(DMORIENT_PORTRAIT).expect("orientation fits")
    );
    assert_eq!(
        fallback_result.collate,
        i16::try_from(DMCOLLATE_FALSE).expect("collate mode fits")
    );
    assert_eq!(fallback_result.scale, 100);
    assert_eq!(fallback_result.print_quality, -300);
    assert_eq!(fallback_result.y_resolution, 1200);
    assert_eq!(fallback_result.paper_width, 850);
}

#[test]
fn public_conversion_entry_points_report_failures_and_thunks_match() {
    let provider = open_provider(default_devmode());
    let xml = print_ticket("");
    assert!(matches!(
        pt_convert_print_ticket_to_devmode(
            None,
            Some(&xml),
            DefaultDevmodeType::User,
            PrintTicketScope::Page
        ),
        Err(PrntvptError::InvalidArgument)
    ));
    assert!(matches!(
        pt_convert_print_ticket_to_devmode(
            Some(&provider),
            None,
            DefaultDevmodeType::User,
            PrintTicketScope::Page
        ),
        Err(PrntvptError::InvalidArgument)
    ));
    assert!(matches!(
        pt_convert_print_ticket_to_devmode(
            Some(&provider),
            Some("<psf:PrintTicket>"),
            DefaultDevmodeType::User,
            PrintTicketScope::Page
        ),
        Err(PrntvptError::Xml(_))
    ));
    assert!(matches!(
        pt_convert_print_ticket_to_devmode(
            Some(&provider),
            Some("<PrintTicket/>"),
            DefaultDevmodeType::User,
            PrintTicketScope::Page
        ),
        Err(PrntvptError::TicketFormat)
    ));

    let bad_mode = Devmode {
        dm_size: DEVMODEW_SIZE,
        fields: DM_PAPERSIZE,
        paper_size: 999,
        ..Devmode::default()
    };
    let unsupported_paper = pt_convert_devmode_to_print_ticket(
        Some(&provider),
        usize::from(DEVMODEW_SIZE),
        Some(&bad_mode),
        PrintTicketScope::Job,
    )
    .expect_err("unknown Windows paper codes cannot be serialized");
    assert!(matches!(
        unsupported_paper,
        PrntvptError::UnsupportedPaper(999)
    ));
    assert_eq!(unsupported_paper.hresult(), Some(E_FAIL));

    assert!(matches!(
        pt_convert_devmode_to_print_ticket(None, 220, Some(&bad_mode), PrintTicketScope::Page),
        Err(PrntvptError::InvalidArgument)
    ));
    assert!(matches!(
        pt_convert_devmode_to_print_ticket(Some(&provider), 220, None, PrintTicketScope::Page),
        Err(PrntvptError::InvalidArgument)
    ));
    assert!(matches!(
        pt_convert_devmode_to_print_ticket(
            Some(&provider),
            75,
            Some(&bad_mode),
            PrintTicketScope::Page
        ),
        Err(PrntvptError::InvalidDevmode)
    ));

    let valid_mode = Devmode {
        dm_size: DEVMODEW_SIZE,
        fields: DM_PAPERSIZE,
        paper_size: i16::try_from(DMPAPER_A4).expect("paper code fits in SHORT"),
        ..Devmode::default()
    };
    let direct_xml = pt_convert_devmode_to_print_ticket(
        Some(&provider),
        usize::from(DEVMODEW_SIZE),
        Some(&valid_mode),
        PrintTicketScope::Job,
    )
    .expect("DEVMODE should convert");
    let thunk_xml = convert_devmode_to_print_ticket_thunk2(
        Some(&provider),
        usize::from(DEVMODEW_SIZE),
        Some(&valid_mode),
        PrintTicketScope::Job,
    )
    .expect("DEVMODE thunk should convert");
    assert_eq!(direct_xml, thunk_xml);

    let direct_mode = pt_convert_print_ticket_to_devmode(
        Some(&provider),
        Some(&xml),
        DefaultDevmodeType::User,
        PrintTicketScope::Job,
    )
    .expect("ticket should convert");
    let thunk_mode = convert_print_ticket_to_devmode_thunk2(
        Some(&provider),
        Some(&xml),
        DefaultDevmodeType::Printer,
        PrintTicketScope::Job,
    )
    .expect("ticket thunk should convert");
    assert_eq!(direct_mode, thunk_mode);

    let mut closed_provider = open_provider(default_devmode());
    pt_close_provider(Some(&mut closed_provider)).expect("provider should close");
    assert!(matches!(
        pt_convert_print_ticket_to_devmode(
            Some(&closed_provider),
            Some(&xml),
            DefaultDevmodeType::User,
            PrintTicketScope::Job
        ),
        Err(PrntvptError::InvalidHandle)
    ));
    assert!(matches!(
        pt_convert_devmode_to_print_ticket(
            Some(&closed_provider),
            usize::from(DEVMODEW_SIZE),
            Some(&valid_mode),
            PrintTicketScope::Job
        ),
        Err(PrntvptError::InvalidHandle)
    ));
}

#[test]
fn public_merge_handles_optional_delta_and_parser_errors() {
    let provider = open_provider(default_devmode());
    let base_xml = print_ticket(&feature("psk:PageOrientation", Some("psk:Portrait"), ""));
    let no_delta = pt_merge_and_validate_print_ticket(
        Some(&provider),
        Some(&base_xml),
        None,
        PrintTicketScope::Job,
    )
    .expect("base ticket without a delta should merge");
    assert_eq!(no_delta.status, S_PT_NO_CONFLICT);
    assert!(no_delta.ticket_xml.contains("psk:Portrait"));

    let delta_xml = print_ticket(&feature("psk:PageOrientation", Some("psk:Landscape"), ""));
    let with_delta = pt_merge_and_validate_print_ticket(
        Some(&provider),
        Some(&base_xml),
        Some(&delta_xml),
        PrintTicketScope::Document,
    )
    .expect("valid delta should override the base");
    assert!(with_delta.ticket_xml.contains("psk:Landscape"));
    assert!(matches!(
        pt_merge_and_validate_print_ticket(
            Some(&provider),
            Some(&base_xml),
            Some("<psf:PrintTicket>"),
            PrintTicketScope::Job
        ),
        Err(PrntvptError::Xml(_))
    ));
    assert!(matches!(
        pt_merge_and_validate_print_ticket(None, Some(&base_xml), None, PrintTicketScope::Job),
        Err(PrntvptError::InvalidArgument)
    ));
    assert!(matches!(
        pt_merge_and_validate_print_ticket(Some(&provider), None, None, PrintTicketScope::Job),
        Err(PrntvptError::InvalidArgument)
    ));
}

#[test]
fn public_ticket_verification_pins_literal_name_and_child_rules() {
    let valid_with_whitespace = format!(
        "<psf:PrintTicket xmlns:psf=\"{FRAMEWORK_NAMESPACE}\">\n <psf:Feature name=\"\"/>\n</psf:PrintTicket>"
    );
    verify_print_ticket(&valid_with_whitespace)
        .expect("empty name and formatting whitespace are accepted");

    let wrong_prefix = format!(
        "<p:PrintTicket xmlns:p=\"{FRAMEWORK_NAMESPACE}\"><p:Feature name=\"x\"/></p:PrintTicket>"
    );
    assert!(matches!(
        verify_print_ticket(&wrong_prefix),
        Err(PrntvptError::TicketFormat)
    ));

    let wrong_direct_child = format!(
        "<psf:PrintTicket xmlns:psf=\"{FRAMEWORK_NAMESPACE}\"><psf:Property name=\"x\"/></psf:PrintTicket>"
    );
    assert!(matches!(
        verify_print_ticket(&wrong_direct_child),
        Err(PrntvptError::TicketFormat)
    ));

    let comment_child = format!(
        "<psf:PrintTicket xmlns:psf=\"{FRAMEWORK_NAMESPACE}\"><!-- comment --></psf:PrintTicket>"
    );
    assert!(matches!(
        verify_print_ticket(&comment_child),
        Err(PrntvptError::TicketFormat)
    ));
}

#[test]
fn public_export_lookup_is_case_sensitive_and_resolves_terminal_entries() {
    assert_eq!(
        export("PTCloseProvider").map(|entry| entry.name),
        Some("PTCloseProvider")
    );
    assert_eq!(export("ptcloseprovider"), None);
    assert_eq!(export_kind("missing"), None);
    assert_eq!(
        resolve_export("PTCloseProvider").map(|entry| entry.name),
        Some("PTCloseProvider")
    );
    assert_eq!(
        resolve_export("GetSchemaVersionThunk").map(|entry| entry.kind),
        Some(ExportKind::Stub)
    );
    assert_eq!(
        resolve_export("DllMain").map(|entry| entry.kind),
        Some(ExportKind::PrivateStdcall)
    );
}

#[test]
fn public_capability_api_escapes_names_uses_default_portrait_and_thunk_matches() {
    let provider = open_capability_provider("A4 & <Lab \"Q\" 'R'>\u{1}".to_owned());
    let ticket = print_ticket("");
    let capabilities = pt_get_print_capabilities(Some(&provider), Some(&ticket))
        .expect("capabilities should be generated");
    let thunk_capabilities =
        get_print_capabilities_thunk2(Some(&provider), Some(&ticket)).expect("thunk should work");

    assert_eq!(capabilities, thunk_capabilities);
    assert!(capabilities.contains("A4 &amp; &lt;Lab &quot;Q&quot; &apos;R&apos;&gt;\u{fffd}"));
    assert!(capabilities.contains(">209973</psf:Value>"));
    assert!(capabilities.contains(">297011</psf:Value>"));
    assert!(matches!(
        pt_get_print_capabilities(None, Some(&ticket)),
        Err(PrntvptError::InvalidArgument)
    ));
    assert!(matches!(
        pt_get_print_capabilities(Some(&provider), None),
        Err(PrntvptError::InvalidArgument)
    ));

    let mismatched_backend = TestBackend {
        profile: PrinterProfile {
            capabilities: PrinterCapabilities {
                papers: PaperCapabilities {
                    paper_codes: vec![u16::try_from(DMPAPER_A4).expect("paper code fits in WORD")],
                    sizes_tenths_mm: vec![(2100, 2970)],
                    ..PaperCapabilities::default()
                },
                ..PrinterCapabilities::default()
            },
            ..PrinterProfile::default()
        },
    };
    let mismatched_provider =
        pt_open_provider(&mismatched_backend, "mismatched-printer", 1).expect("provider opens");
    let error = pt_get_print_capabilities(Some(&mismatched_provider), Some(&ticket))
        .expect_err("parallel paper capability lists must have equal lengths");
    assert!(matches!(error, PrntvptError::CapabilityListMismatch));
    assert_eq!(error.hresult(), Some(E_FAIL));
}
