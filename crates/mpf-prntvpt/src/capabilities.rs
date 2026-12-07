use crate::{
    PaperOption, PrintProvider, PrintTicketScope, PrinterCapabilities, PrntvptError, Ticket,
    imageable_area, paper_size_options,
};

const PRINT_SCHEMA_FRAMEWORK: &str =
    "http://schemas.microsoft.com/windows/2003/08/printing/printschemaframework";
const PRINT_SCHEMA_KEYWORDS: &str =
    "http://schemas.microsoft.com/windows/2003/08/printing/printschemakeywords";
const XSI_NAMESPACE: &str = "http://www.w3.org/2001/XMLSchema-instance";
const XSD_NAMESPACE: &str = "http://www.w3.org/2001/XMLSchema";

/// Builds the PrintCapabilities document produced by Wine's `PTGetPrintCapabilities`.
///
/// The printer's immutable capability snapshot stands in for Wine's device-capability and
/// device-context calls. `ticket_xml` is parsed at job scope; its page orientation determines
/// the axes reported by `psk:PageImageableSize`.
///
/// # Errors
/// Returns [`PrntvptError::InvalidArgument`] for a missing provider or ticket, the provider's
/// handle error when it is closed or used from another thread, ticket parsing/format errors,
/// or the first required printer-capability failure in Wine's writer order.
pub fn pt_get_print_capabilities(
    provider: Option<&PrintProvider>,
    ticket_xml: Option<&str>,
) -> Result<String, PrntvptError> {
    let provider = provider.ok_or(PrntvptError::InvalidArgument)?;
    let ticket_xml = ticket_xml.ok_or(PrntvptError::InvalidArgument)?;
    provider.ensure_open()?;

    let mut ticket = Ticket::default();
    let default_devmode = provider.default_devmode();
    if default_devmode.fields & crate::DM_ORIENTATION != 0 {
        ticket.page.orientation = i32::from(default_devmode.orientation);
    }
    crate::ticket::parse_ticket(ticket_xml, PrintTicketScope::Job, &mut ticket)?;

    let capabilities = provider.capabilities();
    let mut xml = String::new();
    write_document_start(&mut xml);
    write_page_media_size(&mut xml, capabilities)?;
    write_page_imageable_size(&mut xml, capabilities, ticket.page.orientation)?;
    write_empty_feature(&mut xml, "psk:PageOutputColor");
    write_empty_feature(&mut xml, "psk:PageScaling");
    write_page_resolution(&mut xml, capabilities)?;
    write_empty_feature(&mut xml, "psk:PageOrientation");
    write_empty_feature(&mut xml, "psk:DocumentCollate");
    write_job_input_bin(&mut xml, capabilities)?;
    write_empty_parameter_def(&mut xml, "psk:JobCopiesAllDocuments");
    xml.push_str("</psf:PrintCapabilities>");
    Ok(xml)
}

fn write_document_start(xml: &mut String) {
    xml.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\r\n");
    xml.push_str("<psf:PrintCapabilities");
    push_attribute(xml, "xmlns:psf", PRINT_SCHEMA_FRAMEWORK);
    push_attribute(xml, "xmlns:psk", PRINT_SCHEMA_KEYWORDS);
    push_attribute(xml, "xmlns:xsi", XSI_NAMESPACE);
    push_attribute(xml, "xmlns:xsd", XSD_NAMESPACE);
    push_attribute(xml, "version", "1");
    xml.push('>');
}

fn write_page_media_size(
    xml: &mut String,
    capabilities: &PrinterCapabilities,
) -> Result<(), PrntvptError> {
    let papers = &capabilities.papers;
    if papers.sizes_tenths_mm.is_empty() {
        return Err(capability_unavailable(capabilities, "DC_PAPERSIZE"));
    }
    let options = paper_size_options(
        &papers.paper_codes,
        &papers.sizes_tenths_mm,
        &papers
            .display_names
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    )?;

    xml.push_str("<psf:Feature name=\"psk:PageMediaSize\">");
    write_property_qname(xml, "psk:SelectionType", "psk:PickOne");
    write_property_string(xml, "psk:DisplayName", "PageSize");
    for option in &options {
        write_paper_option(xml, option);
    }
    xml.push_str("</psf:Feature>");
    Ok(())
}

fn write_paper_option(xml: &mut String, option: &PaperOption<'_>) {
    xml.push_str("<psf:Option");
    push_attribute(xml, "name", option.media);
    xml.push('>');
    write_property_string(xml, "psk:DisplayName", option.display_name);
    write_scored_property_integer(xml, "psk:MediaSizeWidth", option.width);
    write_scored_property_integer(xml, "psk:MediaSizeHeight", option.height);
    xml.push_str("</psf:Option>");
}

fn write_page_imageable_size(
    xml: &mut String,
    capabilities: &PrinterCapabilities,
    orientation: i32,
) -> Result<(), PrntvptError> {
    let metrics = capabilities
        .device_metrics
        .as_ref()
        .ok_or_else(|| capability_unavailable(capabilities, "CreateDCW"))?;
    let area = imageable_area(metrics, orientation);

    xml.push_str("<psf:Property name=\"psk:PageImageableSize\">");
    write_property_integer(xml, "psk:ImageableSizeWidth", area.imageable_size_width);
    write_property_integer(xml, "psk:ImageableSizeHeight", area.imageable_size_height);
    xml.push_str("<psf:Property name=\"psk:ImageableArea\">");
    write_property_integer(xml, "psk:OriginWidth", area.origin_width);
    write_property_integer(xml, "psk:OriginHeight", area.origin_height);
    write_property_integer(xml, "psk:ExtentWidth", area.extent_width);
    write_property_integer(xml, "psk:ExtentHeight", area.extent_height);
    xml.push_str("</psf:Property></psf:Property>");
    Ok(())
}

fn write_page_resolution(
    xml: &mut String,
    capabilities: &PrinterCapabilities,
) -> Result<(), PrntvptError> {
    if capabilities.resolutions.is_empty() {
        return Err(capability_unavailable(capabilities, "DC_ENUMRESOLUTIONS"));
    }
    write_empty_feature(xml, "psk:PageResolution");
    Ok(())
}

fn write_job_input_bin(
    xml: &mut String,
    capabilities: &PrinterCapabilities,
) -> Result<(), PrntvptError> {
    if capabilities.bins.is_empty() {
        return Err(capability_unavailable(capabilities, "DC_BINS"));
    }
    write_empty_feature(xml, "psk:JobInputBin");
    Ok(())
}

fn write_empty_feature(xml: &mut String, name: &str) {
    xml.push_str("<psf:Feature");
    push_attribute(xml, "name", name);
    xml.push_str("/>");
}

fn write_empty_parameter_def(xml: &mut String, name: &str) {
    xml.push_str("<psf:ParameterDef");
    push_attribute(xml, "name", name);
    xml.push_str("/>");
}

fn write_property_integer(xml: &mut String, name: &str, value: i32) {
    xml.push_str("<psf:Property");
    push_attribute(xml, "name", name);
    xml.push_str("><psf:Value xsi:type=\"xsd:integer\">");
    xml.push_str(&value.to_string());
    xml.push_str("</psf:Value></psf:Property>");
}

fn write_property_qname(xml: &mut String, name: &str, value: &str) {
    xml.push_str("<psf:Property");
    push_attribute(xml, "name", name);
    xml.push_str("><psf:Value xsi:type=\"xsd:QName\">");
    xml.push_str(value);
    xml.push_str("</psf:Value></psf:Property>");
}

fn write_property_string(xml: &mut String, name: &str, value: &str) {
    xml.push_str("<psf:Property");
    push_attribute(xml, "name", name);
    xml.push_str("><psf:Value xsi:type=\"xsd:string\">");
    push_xml_text(xml, value);
    xml.push_str("</psf:Value></psf:Property>");
}

fn write_scored_property_integer(xml: &mut String, name: &str, value: i32) {
    xml.push_str("<psf:ScoredProperty");
    push_attribute(xml, "name", name);
    xml.push_str("><psf:Value xsi:type=\"xsd:integer\">");
    xml.push_str(&value.to_string());
    xml.push_str("</psf:Value></psf:ScoredProperty>");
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

fn capability_unavailable(
    capabilities: &PrinterCapabilities,
    capability: &'static str,
) -> PrntvptError {
    PrntvptError::CapabilityUnavailable {
        capability,
        win32_error: capabilities.unavailable_error,
    }
}
