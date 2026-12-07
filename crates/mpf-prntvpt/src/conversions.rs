use crate::{
    DEVMODEW_SIZE, DM_COLLATE, DM_COLOR, DM_COPIES, DM_DEFAULTSOURCE, DM_LOGPIXELS, DM_ORIENTATION,
    DM_PAPERLENGTH, DM_PAPERSIZE, DM_PAPERWIDTH, DM_PRINTQUALITY, DM_SCALE, DM_YRESOLUTION,
    DefaultDevmodeType, Devmode, HResult, PrintProvider, PrintTicketScope, PrntvptError,
    S_PT_NO_CONFLICT, Ticket, document_collate_option, page_orientation_option,
    page_output_color_option, page_scaling_option, paper_to_media,
};

const DEVMODE_HEADER_END: usize = 76;
const DEVMODE_FIELDS: [(u32, usize); 30] = [
    (0x0000_0001, 78),  // DM_ORIENTATION
    (0x0000_0002, 80),  // DM_PAPERSIZE
    (0x0000_0004, 82),  // DM_PAPERLENGTH
    (0x0000_0008, 84),  // DM_PAPERWIDTH
    (0x0000_0010, 86),  // DM_SCALE
    (0x0000_0100, 88),  // DM_COPIES
    (0x0000_0200, 90),  // DM_DEFAULTSOURCE
    (0x0000_0400, 92),  // DM_PRINTQUALITY
    (0x0000_0020, 84),  // DM_POSITION
    (0x0000_0080, 88),  // DM_DISPLAYORIENTATION
    (0x2000_0000, 92),  // DM_DISPLAYFIXEDOUTPUT
    (0x0000_0800, 94),  // DM_COLOR
    (0x0000_1000, 96),  // DM_DUPLEX
    (0x0000_2000, 98),  // DM_YRESOLUTION
    (0x0000_4000, 100), // DM_TTOPTION
    (0x0000_8000, 102), // DM_COLLATE
    (0x0001_0000, 166), // DM_FORMNAME
    (0x0002_0000, 168), // DM_LOGPIXELS
    (0x0004_0000, 172), // DM_BITSPERPEL
    (0x0008_0000, 176), // DM_PELSWIDTH
    (0x0010_0000, 180), // DM_PELSHEIGHT
    (0x0020_0000, 184), // DM_DISPLAYFLAGS
    (0x0000_0040, 184), // DM_NUP
    (0x0040_0000, 188), // DM_DISPLAYFREQUENCY
    (0x0080_0000, 192), // DM_ICMMETHOD
    (0x0100_0000, 196), // DM_ICMINTENT
    (0x0200_0000, 200), // DM_MEDIATYPE
    (0x0400_0000, 204), // DM_DITHERTYPE
    (0x0800_0000, 216), // DM_PANNINGWIDTH
    (0x1000_0000, 220), // DM_PANNINGHEIGHT
];

const PRINT_SCHEMA_FRAMEWORK: &str =
    "http://schemas.microsoft.com/windows/2003/08/printing/printschemaframework";
const PRINT_SCHEMA_KEYWORDS: &str =
    "http://schemas.microsoft.com/windows/2003/08/printing/printschemakeywords";
const XSI_NAMESPACE: &str = "http://www.w3.org/2001/XMLSchema-instance";
const XSD_NAMESPACE: &str = "http://www.w3.org/2001/XMLSchema";
const PRINT_TICKET_DECLARATION: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n";

/// The result of a successful `PTMergeAndValidatePrintTicket` operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeResult {
    /// The HRESULT status returned by the merge operation.
    pub status: HResult,
    /// The merged PrintTicket document.
    pub ticket_xml: String,
}

/// Checks a modeled DEVMODEW against Wine's `IsValidDevmodeW` size rules.
///
/// Wine requires accessible bytes and `dmSize` through the end of `dmFields` (76 bytes),
/// verifies `dmSize + dmDriverExtra` against the caller's byte count, and checks every
/// field selected in `dmFields` against its ending byte offset.
///
/// # Errors
/// Returns [`PrntvptError::InvalidDevmode`] if the supplied size or any flagged field
/// does not fit within the declared DEVMODE.
pub(crate) fn validate_devmode(devmode: &Devmode, buffer_size: usize) -> Result<(), PrntvptError> {
    if buffer_size < DEVMODE_HEADER_END || usize::from(devmode.dm_size) < DEVMODE_HEADER_END {
        return Err(PrntvptError::InvalidDevmode);
    }

    let total_size = usize::from(devmode.dm_size) + usize::from(devmode.dm_driver_extra);
    if buffer_size < total_size {
        return Err(PrntvptError::InvalidDevmode);
    }

    for (flag, required_size) in DEVMODE_FIELDS {
        if devmode.fields & flag != 0 && usize::from(devmode.dm_size) < required_size {
            return Err(PrntvptError::InvalidDevmode);
        }
    }

    Ok(())
}

/// Applies only the fields selected by `dmFields` to an existing ticket.
///
/// The mapping follows Wine's `devmode_to_ticket`: print quality sets both resolution
/// axes, `dmYResolution` then overrides the vertical axis, and `dmLogPixels` finally
/// overrides both axes. Paper dimensions are widened before conversion to micrometres.
pub fn devmode_to_ticket(devmode: &Devmode, ticket: &mut Ticket) {
    if devmode.fields & DM_ORIENTATION != 0 {
        ticket.page.orientation = i32::from(devmode.orientation);
    }
    if devmode.fields & DM_PAPERSIZE != 0 {
        ticket.page.media.paper = i32::from(devmode.paper_size);
    }
    if devmode.fields & DM_PAPERWIDTH != 0 {
        ticket.page.media.size.width = i32::from(devmode.paper_width) * 100;
    }
    if devmode.fields & DM_PAPERLENGTH != 0 {
        ticket.page.media.size.height = i32::from(devmode.paper_length) * 100;
    }
    if devmode.fields & DM_SCALE != 0 {
        ticket.page.scaling = i32::from(devmode.scale);
    }
    if devmode.fields & DM_COPIES != 0 {
        ticket.job.copies = i32::from(devmode.copies);
    }
    if devmode.fields & DM_DEFAULTSOURCE != 0 {
        ticket.job.input_bin = i32::from(devmode.default_source);
    }
    if devmode.fields & DM_COLOR != 0 {
        ticket.page.color = i32::from(devmode.color);
    }
    if devmode.fields & DM_PRINTQUALITY != 0 {
        ticket.page.resolution.x = i32::from(devmode.print_quality);
        ticket.page.resolution.y = i32::from(devmode.print_quality);
    }
    if devmode.fields & DM_YRESOLUTION != 0 {
        ticket.page.resolution.y = i32::from(devmode.y_resolution);
    }
    if devmode.fields & DM_LOGPIXELS != 0 {
        ticket.page.resolution.x = i32::from(devmode.log_pixels);
        ticket.page.resolution.y = i32::from(devmode.log_pixels);
    }
    if devmode.fields & DM_COLLATE != 0 {
        ticket.document.collate = i32::from(devmode.collate);
    }
}

/// Converts a ticket to the complete DEVMODEW projection written by Wine.
///
/// Values narrowed to Windows `SHORT` fields use Rust's defined wrapping integer cast,
/// matching the low 16-bit result of Wine's assignment to those fields.
pub fn ticket_to_devmode(ticket: &Ticket) -> Devmode {
    Devmode {
        dm_size: DEVMODEW_SIZE,
        dm_driver_extra: 0,
        fields: 0x0000_AF1F,
        orientation: ticket.page.orientation as i16,
        paper_size: ticket.page.media.paper as i16,
        paper_length: (ticket.page.media.size.height / 100) as i16,
        paper_width: (ticket.page.media.size.width / 100) as i16,
        scale: ticket.page.scaling as i16,
        copies: ticket.job.copies as i16,
        default_source: ticket.job.input_bin as i16,
        print_quality: ticket.page.resolution.x as i16,
        color: ticket.page.color as i16,
        y_resolution: ticket.page.resolution.y as i16,
        collate: ticket.document.collate as i16,
        log_pixels: 0,
    }
}

/// Converts a DEVMODEW and the provider defaults to a scope-limited PrintTicket.
///
/// The input buffer length is checked using Wine's flagged-field size rules. Provider
/// defaults are mapped first, then the supplied DEVMODE overrides only its flagged values.
///
/// # Errors
/// Returns [`PrntvptError::InvalidArgument`] for a missing provider or DEVMODE,
/// [`PrntvptError::InvalidHandle`] for an unusable provider,
/// [`PrntvptError::InvalidDevmode`] for a truncated DEVMODE, or
/// [`PrntvptError::UnsupportedPaper`] when its resulting paper code cannot be written.
pub fn pt_convert_devmode_to_print_ticket(
    provider_option: Option<&PrintProvider>,
    buffer_size: usize,
    devmode_option: Option<&Devmode>,
    scope: PrintTicketScope,
) -> Result<String, PrntvptError> {
    let provider = provider_option.ok_or(PrntvptError::InvalidArgument)?;
    let devmode = devmode_option.ok_or(PrntvptError::InvalidArgument)?;
    provider.ensure_open()?;
    validate_devmode(devmode, buffer_size)?;

    let mut ticket = initialize_ticket(provider);
    devmode_to_ticket(devmode, &mut ticket);
    write_ticket(&ticket, scope)
}

/// Converts a PrintTicket to a DEVMODEW using the provider defaults and requested scope.
///
/// Wine currently ignores the default-DEVMODE type and begins with printer defaults in
/// either case. Page fields are always parsed; document and job fields depend on `scope`.
///
/// # Errors
/// Returns [`PrntvptError::InvalidArgument`] for a missing provider or ticket,
/// [`PrntvptError::InvalidHandle`] for an unusable provider, or the ticket parser's XML
/// and format errors.
pub fn pt_convert_print_ticket_to_devmode(
    provider_option: Option<&PrintProvider>,
    ticket_xml_option: Option<&str>,
    _default_devmode_type: DefaultDevmodeType,
    scope: PrintTicketScope,
) -> Result<Devmode, PrntvptError> {
    let provider = provider_option.ok_or(PrntvptError::InvalidArgument)?;
    let ticket_xml = ticket_xml_option.ok_or(PrntvptError::InvalidArgument)?;
    provider.ensure_open()?;

    let mut ticket = initialize_ticket(provider);
    crate::ticket::parse_ticket(ticket_xml, scope, &mut ticket)?;
    Ok(ticket_to_devmode(&ticket))
}

/// Merges a base PrintTicket followed by an optional delta and writes the requested scope.
///
/// Defaults initialize the ticket first. The base is parsed next and the delta last, so
/// recognized values in the delta override values from the base. Successful output returns
/// Wine's [`S_PT_NO_CONFLICT`] status.
///
/// # Errors
/// Returns [`PrntvptError::InvalidArgument`] for a missing provider or base ticket,
/// [`PrntvptError::InvalidHandle`] for an unusable provider, or the parser/writer error
/// encountered while processing the documents.
pub fn pt_merge_and_validate_print_ticket(
    provider_option: Option<&PrintProvider>,
    base_ticket_xml_option: Option<&str>,
    delta_ticket_xml_option: Option<&str>,
    scope: PrintTicketScope,
) -> Result<MergeResult, PrntvptError> {
    let provider = provider_option.ok_or(PrntvptError::InvalidArgument)?;
    let base_ticket_xml = base_ticket_xml_option.ok_or(PrntvptError::InvalidArgument)?;
    provider.ensure_open()?;

    let mut ticket = initialize_ticket(provider);
    crate::ticket::parse_ticket(base_ticket_xml, scope, &mut ticket)?;
    if let Some(delta_xml) = delta_ticket_xml_option {
        crate::ticket::parse_ticket(delta_xml, scope, &mut ticket)?;
    }

    Ok(MergeResult {
        status: S_PT_NO_CONFLICT,
        ticket_xml: write_ticket(&ticket, scope)?,
    })
}

/// Safe wrapper corresponding to `ConvertDevModeToPrintTicketThunk2`.
///
/// The thunk's byte-buffer allocation is represented by the returned owned XML string.
///
/// # Errors
/// Returns the same errors as [`pt_convert_devmode_to_print_ticket`].
pub fn convert_devmode_to_print_ticket_thunk2(
    provider: Option<&PrintProvider>,
    buffer_size: usize,
    devmode: Option<&Devmode>,
    scope: PrintTicketScope,
) -> Result<String, PrntvptError> {
    pt_convert_devmode_to_print_ticket(provider, buffer_size, devmode, scope)
}

/// Safe wrapper corresponding to `ConvertPrintTicketToDevModeThunk2`.
///
/// The thunk's byte-buffer allocation is represented by the returned DEVMODEW value.
///
/// # Errors
/// Returns the same errors as [`pt_convert_print_ticket_to_devmode`].
pub fn convert_print_ticket_to_devmode_thunk2(
    provider: Option<&PrintProvider>,
    ticket_xml: Option<&str>,
    default_devmode_type: DefaultDevmodeType,
    scope: PrintTicketScope,
) -> Result<Devmode, PrntvptError> {
    pt_convert_print_ticket_to_devmode(provider, ticket_xml, default_devmode_type, scope)
}

/// Safe wrapper corresponding to `GetPrintCapabilitiesThunk2`.
///
/// The thunk's output buffer is represented by the owned XML string from the safe capability
/// API.
///
/// # Errors
/// Returns the same errors as [`crate::pt_get_print_capabilities`].
pub fn get_print_capabilities_thunk2(
    provider: Option<&PrintProvider>,
    ticket_xml: Option<&str>,
) -> Result<String, PrntvptError> {
    crate::pt_get_print_capabilities(provider, ticket_xml)
}

fn initialize_ticket(provider: &PrintProvider) -> Ticket {
    let mut ticket = Ticket::default();
    devmode_to_ticket(provider.default_devmode(), &mut ticket);
    ticket
}

fn write_ticket(ticket: &Ticket, scope: PrintTicketScope) -> Result<String, PrntvptError> {
    let media = paper_to_media(ticket.page.media.paper)
        .ok_or(PrntvptError::UnsupportedPaper(ticket.page.media.paper))?;
    let mut xml = String::new();
    xml.push_str(PRINT_TICKET_DECLARATION);
    xml.push_str("<psf:PrintTicket");
    push_attribute(&mut xml, "xmlns:psf", PRINT_SCHEMA_FRAMEWORK);
    push_attribute(&mut xml, "xmlns:psk", PRINT_SCHEMA_KEYWORDS);
    push_attribute(&mut xml, "xmlns:xsi", XSI_NAMESPACE);
    push_attribute(&mut xml, "xmlns:xsd", XSD_NAMESPACE);
    push_attribute(&mut xml, "version", "1");
    xml.push('>');

    write_page_media_size(&mut xml, ticket, media);
    write_page_output_color(&mut xml, ticket);
    write_page_scaling(&mut xml, ticket);
    write_page_resolution(&mut xml, ticket);
    write_page_orientation(&mut xml, ticket);
    if scope >= PrintTicketScope::Document {
        write_document_collate(&mut xml, ticket);
    }
    if scope >= PrintTicketScope::Job {
        write_job_input_bin(&mut xml);
        write_job_copies(&mut xml, ticket);
    }

    xml.push_str("</psf:PrintTicket>");
    Ok(xml)
}

fn write_page_media_size(xml: &mut String, ticket: &Ticket, media: &str) {
    write_feature_start(xml, "psk:PageMediaSize");
    write_option_start(xml, Some(media));
    write_scored_property_integer(xml, "psk:MediaSizeWidth", ticket.page.media.size.width);
    write_scored_property_integer(xml, "psk:MediaSizeHeight", ticket.page.media.size.height);
    xml.push_str("</psf:Option></psf:Feature>");
}

fn write_page_output_color(xml: &mut String, ticket: &Ticket) {
    write_feature_start(xml, "psk:PageOutputColor");
    write_option_start(xml, Some(page_output_color_option(ticket.page.color)));
    xml.push_str("</psf:Option></psf:Feature>");
}

fn write_page_scaling(xml: &mut String, ticket: &Ticket) {
    write_feature_start(xml, "psk:PageScaling");
    if ticket.page.scaling == 100 {
        write_option_start(xml, Some(page_scaling_option(ticket.page.scaling)));
        xml.push_str("</psf:Option></psf:Feature>");
        return;
    }

    write_option_start(xml, Some(page_scaling_option(ticket.page.scaling)));
    xml.push_str("<psf:ScoredProperty");
    push_attribute(xml, "name", "psk:Scale");
    xml.push_str("><psf:ParameterRef");
    push_attribute(xml, "name", "psk:PageScalingScale");
    xml.push_str("/></psf:ScoredProperty></psf:Option></psf:Feature>");
    write_parameter_init_integer(xml, "psk:PageScalingScale", ticket.page.scaling);
}

fn write_page_resolution(xml: &mut String, ticket: &Ticket) {
    write_feature_start(xml, "psk:PageResolution");
    write_option_start(xml, None);
    write_scored_property_integer(xml, "psk:ResolutionX", ticket.page.resolution.x);
    write_scored_property_integer(xml, "psk:ResolutionY", ticket.page.resolution.y);
    xml.push_str("</psf:Option></psf:Feature>");
}

fn write_page_orientation(xml: &mut String, ticket: &Ticket) {
    write_feature_start(xml, "psk:PageOrientation");
    write_option_start(xml, Some(page_orientation_option(ticket.page.orientation)));
    xml.push_str("</psf:Option></psf:Feature>");
}

fn write_document_collate(xml: &mut String, ticket: &Ticket) {
    write_feature_start(xml, "psk:DocumentCollate");
    write_option_start(xml, Some(document_collate_option(ticket.document.collate)));
    xml.push_str("</psf:Option></psf:Feature>");
}

fn write_job_input_bin(xml: &mut String) {
    write_feature_start(xml, "psk:JobInputBin");
    write_option_start(xml, Some("psk:AutoSelect"));
    xml.push_str("</psf:Option></psf:Feature>");
}

fn write_job_copies(xml: &mut String, ticket: &Ticket) {
    write_parameter_init_integer(xml, "psk:JobCopiesAllDocuments", ticket.job.copies);
}

fn write_feature_start(xml: &mut String, name: &str) {
    xml.push_str("<psf:Feature");
    push_attribute(xml, "name", name);
    xml.push('>');
}

fn write_option_start(xml: &mut String, name: Option<&str>) {
    xml.push_str("<psf:Option");
    if let Some(option_name) = name {
        push_attribute(xml, "name", option_name);
    }
    xml.push('>');
}

fn write_scored_property_integer(xml: &mut String, name: &str, value: i32) {
    xml.push_str("<psf:ScoredProperty");
    push_attribute(xml, "name", name);
    xml.push_str("><psf:Value xsi:type=\"xsd:integer\">");
    xml.push_str(&value.to_string());
    xml.push_str("</psf:Value></psf:ScoredProperty>");
}

fn write_parameter_init_integer(xml: &mut String, name: &str, value: i32) {
    xml.push_str("<psf:ParameterInit");
    push_attribute(xml, "name", name);
    xml.push_str("><psf:Value xsi:type=\"xsd:integer\">");
    xml.push_str(&value.to_string());
    xml.push_str("</psf:Value></psf:ParameterInit>");
}

fn push_attribute(xml: &mut String, name: &str, value: &str) {
    xml.push(' ');
    xml.push_str(name);
    xml.push_str("=\"");
    push_xml_text(xml, value);
    xml.push('"');
}

fn push_xml_text(xml: &mut String, value: &str) {
    for character in value.chars() {
        match character {
            '&' => xml.push_str("&amp;"),
            '<' => xml.push_str("&lt;"),
            '>' => xml.push_str("&gt;"),
            '"' => xml.push_str("&quot;"),
            '\'' => xml.push_str("&apos;"),
            '\u{0}'..='\u{8}' | '\u{b}'..='\u{c}' | '\u{e}'..='\u{1f}' => {
                xml.push('\u{fffd}');
            }
            _ => xml.push(character),
        }
    }
}
