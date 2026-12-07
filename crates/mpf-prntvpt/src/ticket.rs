use roxmltree::{Document, Node};

use crate::{
    DMBIN_AUTO, PrintTicketScope, PrntvptError, Ticket, document_collate_from_option,
    media_to_paper, page_orientation_from_option, page_output_color_from_option,
    page_scaling_from_option,
};

const PRINT_TICKET_ROOT: &str = "psf:PrintTicket";

/// Verifies the XML root and direct-child structure accepted by Wine's ticket parser.
///
/// Whitespace-only text between elements is permitted; other text, comments, and direct
/// child elements outside `psf:Feature` and `psf:ParameterInit` are rejected.
///
/// # Errors
/// Returns [`PrntvptError::Xml`] for malformed XML and [`PrntvptError::TicketFormat`] for
/// a structurally invalid PrintTicket.
pub fn verify_print_ticket(xml: &str) -> Result<(), PrntvptError> {
    let document = Document::parse(xml)?;
    verify_document(&document, xml)
}

pub(crate) fn parse_ticket(
    xml: &str,
    scope: PrintTicketScope,
    ticket: &mut Ticket,
) -> Result<(), PrntvptError> {
    let document = Document::parse(xml)?;
    verify_document(&document, xml)?;
    let root = document.root_element();
    let framework_namespace = root.lookup_namespace_uri(Some("psf"));
    let xsi_namespace = root.lookup_namespace_uri(Some("xsi"));

    read_page_media_size(root, framework_namespace, xsi_namespace, ticket);
    read_page_output_color(root, framework_namespace, ticket);
    read_page_scaling(root, framework_namespace, xsi_namespace, ticket);
    read_page_resolution(root, framework_namespace, xsi_namespace, ticket);
    read_page_orientation(root, framework_namespace, ticket);

    if scope > PrintTicketScope::Page {
        read_document_collate(root, framework_namespace, ticket);
    }
    if scope > PrintTicketScope::Document {
        read_job_input_bin(root, framework_namespace, ticket);
        read_job_copies(root, framework_namespace, xsi_namespace, ticket);
    }

    Ok(())
}

fn verify_document(document: &Document<'_>, xml: &str) -> Result<(), PrntvptError> {
    let root = document.root_element();
    if qualified_name(xml, root) != Some(PRINT_TICKET_ROOT) {
        return Err(PrntvptError::TicketFormat);
    }

    for child in root.children() {
        if child.is_text() && child.text().is_some_and(|text| text.trim().is_empty()) {
            continue;
        }
        if !matches!(
            qualified_name(xml, child),
            Some("psf:Feature" | "psf:ParameterInit")
        ) || attribute(child, "name").is_none()
        {
            return Err(PrntvptError::TicketFormat);
        }
    }
    Ok(())
}

// Wine compares the literal `nodeName` (prefix included), which roxmltree does not expose,
// so the prefix is read from the source text that starts at the element's `<`.
fn qualified_name<'a>(xml: &'a str, node: Node<'_, '_>) -> Option<&'a str> {
    let tag = xml.get(node.range().start..)?.strip_prefix('<')?;
    tag.split([' ', '\t', '\n', '\r', '/', '>']).next()
}

fn attribute<'a, 'input>(node: Node<'a, 'input>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|attribute| attribute.name() == name && attribute.namespace().is_none())
        .map(|attribute| attribute.value())
}

fn is_psf_node(node: Node<'_, '_>, namespace: Option<&str>, local_name: &str) -> bool {
    namespace.is_some_and(|uri| node.is_element() && node.tag_name().namespace() == Some(uri))
        && node.tag_name().name() == local_name
}

fn direct_child<'a, 'input>(
    parent: Node<'a, 'input>,
    namespace: Option<&str>,
    local_name: &str,
) -> Option<Node<'a, 'input>> {
    parent
        .children()
        .find(|child| is_psf_node(*child, namespace, local_name))
}

fn named_direct_child<'a, 'input>(
    parent: Node<'a, 'input>,
    namespace: Option<&str>,
    local_name: &str,
    expected_name: &str,
) -> Option<Node<'a, 'input>> {
    parent.children().find(|child| {
        is_psf_node(*child, namespace, local_name)
            && attribute(*child, "name") == Some(expected_name)
    })
}

fn int_value(
    node: Node<'_, '_>,
    framework_namespace: Option<&str>,
    xsi_namespace: Option<&str>,
) -> Option<i32> {
    let xsi_binding = xsi_namespace?;
    let value_node = node.children().find(|child| {
        is_psf_node(*child, framework_namespace, "Value")
            && child.attributes().any(|attribute| {
                attribute.name() == "type"
                    && attribute.namespace() == Some(xsi_binding)
                    && attribute.value() == "xsd:integer"
            })
    })?;
    let value_text = value_node.text()?.trim();
    // Wine treats a failed typed-value read as absent and retains the initialized field value.
    value_text.parse::<i32>().ok()
}

fn scored_property<'a, 'input>(
    option: Node<'a, 'input>,
    namespace: Option<&str>,
    name: &str,
) -> Option<Node<'a, 'input>> {
    named_direct_child(option, namespace, "ScoredProperty", name)
}

fn read_page_media_size(
    root: Node<'_, '_>,
    framework_namespace: Option<&str>,
    xsi_namespace: Option<&str>,
    ticket: &mut Ticket,
) {
    let Some(feature) =
        named_direct_child(root, framework_namespace, "Feature", "psk:PageMediaSize")
    else {
        return;
    };
    let Some(option) = direct_child(feature, framework_namespace, "Option") else {
        return;
    };

    if let Some(name) = attribute(option, "name") {
        ticket.page.media.paper = media_to_paper(name);
    }
    if let Some(width) = scored_property(option, framework_namespace, "psk:MediaSizeWidth")
        .and_then(|node| int_value(node, framework_namespace, xsi_namespace))
    {
        ticket.page.media.size.width = width;
    }
    if let Some(height) = scored_property(option, framework_namespace, "psk:MediaSizeHeight")
        .and_then(|node| int_value(node, framework_namespace, xsi_namespace))
    {
        ticket.page.media.size.height = height;
    }
}

fn read_page_output_color(
    root: Node<'_, '_>,
    framework_namespace: Option<&str>,
    ticket: &mut Ticket,
) {
    let Some(feature) =
        named_direct_child(root, framework_namespace, "Feature", "psk:PageOutputColor")
    else {
        return;
    };
    let Some(option) = direct_child(feature, framework_namespace, "Option") else {
        return;
    };
    if let Some(name) = attribute(option, "name") {
        ticket.page.color = page_output_color_from_option(name);
    }
}

fn read_page_scaling(
    root: Node<'_, '_>,
    framework_namespace: Option<&str>,
    xsi_namespace: Option<&str>,
    ticket: &mut Ticket,
) {
    let Some(feature) = named_direct_child(root, framework_namespace, "Feature", "psk:PageScaling")
    else {
        return;
    };
    let option_name = direct_child(feature, framework_namespace, "Option")
        .and_then(|option| attribute(option, "name"));
    let scale_parameter = if option_name == Some("psk:None") {
        None
    } else {
        named_direct_child(
            root,
            framework_namespace,
            "ParameterInit",
            "psk:PageScalingScale",
        )
        .and_then(|node| int_value(node, framework_namespace, xsi_namespace))
    };
    ticket.page.scaling = page_scaling_from_option(option_name, scale_parameter);
}

fn read_page_resolution(
    root: Node<'_, '_>,
    framework_namespace: Option<&str>,
    xsi_namespace: Option<&str>,
    ticket: &mut Ticket,
) {
    let Some(feature) =
        named_direct_child(root, framework_namespace, "Feature", "psk:PageResolution")
    else {
        return;
    };
    let Some(option) = direct_child(feature, framework_namespace, "Option") else {
        return;
    };
    if let Some(x) = scored_property(option, framework_namespace, "psk:ResolutionX")
        .and_then(|node| int_value(node, framework_namespace, xsi_namespace))
    {
        ticket.page.resolution.x = x;
    }
    if let Some(y) = scored_property(option, framework_namespace, "psk:ResolutionY")
        .and_then(|node| int_value(node, framework_namespace, xsi_namespace))
    {
        ticket.page.resolution.y = y;
    }
}

fn read_page_orientation(
    root: Node<'_, '_>,
    framework_namespace: Option<&str>,
    ticket: &mut Ticket,
) {
    let Some(feature) =
        named_direct_child(root, framework_namespace, "Feature", "psk:PageOrientation")
    else {
        return;
    };
    let Some(option) = direct_child(feature, framework_namespace, "Option") else {
        return;
    };
    if let Some(name) = attribute(option, "name") {
        ticket.page.orientation = page_orientation_from_option(name);
    }
}

fn read_document_collate(
    root: Node<'_, '_>,
    framework_namespace: Option<&str>,
    ticket: &mut Ticket,
) {
    let Some(feature) =
        named_direct_child(root, framework_namespace, "Feature", "psk:DocumentCollate")
    else {
        return;
    };
    let Some(option) = direct_child(feature, framework_namespace, "Option") else {
        return;
    };
    if let Some(name) = attribute(option, "name") {
        ticket.document.collate = document_collate_from_option(name);
    }
}

fn read_job_input_bin(root: Node<'_, '_>, framework_namespace: Option<&str>, ticket: &mut Ticket) {
    let Some(feature) = named_direct_child(root, framework_namespace, "Feature", "psk:JobInputBin")
    else {
        return;
    };
    let Some(option) = direct_child(feature, framework_namespace, "Option") else {
        return;
    };
    if attribute(option, "name").is_some() {
        ticket.job.input_bin = DMBIN_AUTO;
    }
}

fn read_job_copies(
    root: Node<'_, '_>,
    framework_namespace: Option<&str>,
    xsi_namespace: Option<&str>,
    ticket: &mut Ticket,
) {
    if let Some(parameter) = named_direct_child(
        root,
        framework_namespace,
        "ParameterInit",
        "psk:JobCopiesAllDocuments",
    )
    .and_then(|node| int_value(node, framework_namespace, xsi_namespace))
    {
        ticket.job.copies = parameter;
    }
}
