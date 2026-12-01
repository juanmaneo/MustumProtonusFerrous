//! In-memory SAX/MX writer output from `mxwriter.c` (no COM or stream I/O).
use crate::{HResult, E_INVALIDARG, S_OK};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Version {
    #[default]
    Default,
    Msxml2,
    Msxml26,
    Msxml3,
    Msxml4,
    Msxml6,
}

/// Wine's `get_codepage_for_encoding` map, with case-insensitive names.
pub fn codepage_for_encoding(name: &str) -> u32 {
    let lower = name.to_ascii_lowercase();
    if lower == "unicode" || lower == "utf-16" {
        return u32::MAX;
    }
    if lower == "utf-8" {
        return 65001;
    }
    if let Some(suffix) = lower.strip_prefix("windows-125") {
        if let [digit @ b'0'..=b'8'] = suffix.as_bytes() {
            return 1250 + u32::from(*digit - b'0');
        }
    }
    if let Some(suffix) = lower.strip_prefix("iso-8859-") {
        return match suffix {
            "1" => 28591,
            "2" => 28592,
            "3" => 28593,
            "4" => 28594,
            "5" => 28595,
            "7" => 28597,
            "9" => 28599,
            "13" => 28603,
            "15" => 28605,
            _ => 0,
        };
    }
    0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Property {
    ByteOrderMark,
    DisableOutputEscaping,
    Indent,
    OmitXmlDeclaration,
    Standalone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attribute<'a> {
    pub qname: &'a str,
    pub value: &'a str,
}

/// `get_output` closes a pending start tag, exactly as Wine's in-memory output does.
#[derive(Debug, Clone)]
pub struct MxWriter {
    class_version: Version,
    output: String,
    encoding: String,
    version: String,
    props: [bool; 5],
    prop_changed: bool,
    cdata: bool,
    text: bool,
    newline: bool,
    indent: usize,
    element: Option<String>,
}

impl Default for MxWriter {
    fn default() -> Self {
        Self::new(Version::Default)
    }
}

impl MxWriter {
    pub fn new(class_version: Version) -> Self {
        Self {
            class_version,
            output: String::new(),
            encoding: "UTF-16".into(),
            version: "1.0".into(),
            props: [true, false, false, false, false],
            prop_changed: false,
            cdata: false,
            text: false,
            newline: true,
            indent: 0,
            element: None,
        }
    }
    pub fn property(&self, property: Property) -> bool {
        self.props[property as usize]
    }
    pub fn set_property(&mut self, property: Property, value: bool) {
        self.props[property as usize] = value;
        self.prop_changed = true;
    }
    pub fn encoding(&self) -> &str {
        &self.encoding
    }
    pub fn set_encoding(&mut self, encoding: &str) -> HResult {
        if codepage_for_encoding(encoding) == 0 {
            return E_INVALIDARG;
        }
        self.flush();
        self.encoding = encoding.into();
        self.output.clear();
        S_OK
    }
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn set_version(&mut self, version: Option<&str>) -> HResult {
        let Some(version) = version else {
            return E_INVALIDARG;
        };
        self.version = version.into();
        S_OK
    }
    pub fn start_document(&mut self) {
        if self.prop_changed {
            self.output.clear();
            self.prop_changed = false;
        }
        if self.property(Property::OmitXmlDeclaration) {
            return;
        }
        self.output.push_str("<?xml version=\"");
        self.output.push_str(&self.version);
        self.output.push_str("\" encoding=\"UTF-16\" standalone=\"");
        self.output
            .push_str(if self.property(Property::Standalone) {
                "yes"
            } else {
                "no"
            });
        self.output.push_str("\"?>\r\n");
        self.newline = true;
    }
    pub fn end_document(&mut self) {
        self.prop_changed = false;
        self.flush();
    }
    pub fn flush(&mut self) {
        self.close_start_tag();
        self.element = None;
        self.cdata = false;
    }
    pub fn output(&mut self) -> &str {
        self.flush();
        &self.output
    }
    /// Equivalent to assigning VT_EMPTY to the output property.
    pub fn reset_output(&mut self) {
        self.flush();
        self.output.clear();
    }
    fn close_start_tag(&mut self) {
        if self.element.is_some() {
            self.output.push('>');
        }
    }
    fn node_indent(&mut self) {
        if !self.property(Property::Indent) || self.text {
            self.text = false;
            return;
        }
        if !self.newline {
            self.output.push_str("\r\n");
        }
        for _ in 0..self.indent {
            self.output.push('\t');
        }
        self.newline = false;
        self.text = false;
    }
    fn valid_element(&self, uri: Option<&str>, local: Option<&str>, qname: Option<&str>) -> bool {
        if self.class_version == Version::Msxml6 {
            true
        } else {
            uri.is_some() && local.is_some() && qname.is_some()
        }
    }
    pub fn start_element(
        &mut self,
        uri: Option<&str>,
        local: Option<&str>,
        qname: Option<&str>,
        attributes: &[Attribute<'_>],
    ) -> HResult {
        if !self.valid_element(uri, local, qname) {
            return E_INVALIDARG;
        }
        let qname = qname.unwrap_or("");
        self.close_start_tag();
        self.element = Some(qname.into());
        self.node_indent();
        self.output.push('<');
        self.output.push_str(qname);
        self.indent += 1;
        let escape = !self.property(Property::DisableOutputEscaping)
            || matches!(self.class_version, Version::Msxml4 | Version::Msxml6);
        for attr in attributes {
            self.output.push(' ');
            self.output.push_str(attr.qname);
            self.output.push_str("=\"");
            self.append_escaped(attr.value, escape, true);
            self.output.push('"');
        }
        S_OK
    }
    pub fn end_element(
        &mut self,
        uri: Option<&str>,
        local: Option<&str>,
        qname: Option<&str>,
    ) -> HResult {
        if !self.valid_element(uri, local, qname) {
            return E_INVALIDARG;
        }
        self.indent = self.indent.saturating_sub(1);
        if self.element.is_some() {
            self.output.push_str("/>");
        } else {
            self.node_indent();
            self.output.push_str("</");
            self.output.push_str(qname.unwrap_or(""));
            self.output.push('>');
        }
        self.element = None;
        S_OK
    }
    /// `None` models a NULL SAX pointer; empty text still closes the pending start tag.
    pub fn characters(&mut self, chars: Option<&str>) -> HResult {
        let Some(chars) = chars else {
            return E_INVALIDARG;
        };
        self.close_start_tag();
        self.element = None;
        if !self.cdata {
            self.text = true;
        }
        if self.cdata {
            self.append_escaped(chars, false, false);
        } else if self.property(Property::DisableOutputEscaping) {
            self.output.push_str(chars);
        } else {
            self.append_escaped(chars, true, false);
        }
        S_OK
    }
    pub fn ignorable_whitespace(&mut self, chars: Option<&str>) -> HResult {
        let Some(chars) = chars else {
            return E_INVALIDARG;
        };
        self.output.push_str(chars);
        S_OK
    }
    pub fn processing_instruction(&mut self, target: Option<&str>, data: Option<&str>) -> HResult {
        let Some(target) = target else {
            return E_INVALIDARG;
        };
        self.node_indent();
        self.output.push_str("<?");
        self.output.push_str(target);
        if let Some(data) = data.filter(|s| !s.is_empty()) {
            self.output.push(' ');
            self.output.push_str(data);
        }
        self.output.push_str("?>\r\n");
        self.newline = true;
        S_OK
    }
    pub fn start_dtd(
        &mut self,
        name: Option<&str>,
        public_id: Option<&str>,
        system_id: Option<&str>,
    ) -> HResult {
        let Some(name) = name else {
            return E_INVALIDARG;
        };
        self.output.push_str("<!DOCTYPE ");
        self.append_spaced(name);
        if let Some(public) = public_id {
            self.output.push_str("PUBLIC \"");
            self.output.push_str(public);
            self.output.push('"');
            let Some(system) = system_id else {
                return E_INVALIDARG;
            };
            if !public.is_empty() {
                self.output.push(' ');
            }
            self.append_quoted_spaced(system);
        } else if let Some(system) = system_id {
            self.output.push_str("SYSTEM ");
            self.append_quoted_spaced(system);
        }
        self.output.push_str("[\r\n");
        S_OK
    }
    pub fn end_dtd(&mut self) {
        self.output.push_str("]>\r\n");
    }
    pub fn start_cdata(&mut self) {
        self.node_indent();
        self.output.push_str("<![CDATA[");
        self.cdata = true;
    }
    pub fn end_cdata(&mut self) {
        self.output.push_str("]]>");
        self.cdata = false;
    }
    pub fn comment(&mut self, chars: Option<&str>) -> HResult {
        let Some(chars) = chars else {
            return E_INVALIDARG;
        };
        self.close_start_tag();
        self.node_indent();
        self.output.push_str("<!--");
        self.output.push_str(chars);
        self.output.push_str("-->\r\n");
        S_OK
    }
    pub fn element_decl(&mut self, name: Option<&str>, model: Option<&str>) -> HResult {
        let (Some(name), Some(model)) = (name, model) else {
            return E_INVALIDARG;
        };
        self.output.push_str("<!ELEMENT ");
        self.append_spaced(name);
        self.output.push_str(model);
        self.output.push_str(">\r\n");
        S_OK
    }
    pub fn attribute_decl(
        &mut self,
        element: &str,
        attr: &str,
        typ: &str,
        default: &str,
        value: &str,
    ) {
        self.output.push_str("<!ATTLIST ");
        for part in [element, attr, typ, default] {
            self.append_spaced(part);
        }
        if !value.is_empty() {
            self.output.push('"');
            self.output.push_str(value);
            self.output.push('"');
        }
        self.output.push_str(">\r\n");
    }
    pub fn internal_entity_decl(&mut self, name: Option<&str>, value: Option<&str>) -> HResult {
        let (Some(name), Some(value)) = (name, value) else {
            return E_INVALIDARG;
        };
        self.output.push_str("<!ENTITY ");
        self.append_spaced(name);
        if !value.is_empty() {
            self.output.push('"');
            self.output.push_str(value);
            self.output.push('"');
        }
        self.output.push_str(">\r\n");
        S_OK
    }
    pub fn external_entity_decl(
        &mut self,
        name: Option<&str>,
        public_id: Option<&str>,
        system_id: Option<&str>,
    ) -> HResult {
        let (Some(name), Some(system)) = (name, system_id) else {
            return E_INVALIDARG;
        };
        self.output.push_str("<!ENTITY ");
        self.append_spaced(name);
        if let Some(public) = public_id {
            self.output.push_str("PUBLIC \"");
            self.output.push_str(public);
            self.output.push_str("\" ");
        } else {
            self.output.push_str("SYSTEM ");
        }
        self.output.push('"');
        self.output.push_str(system);
        self.output.push_str("\">\r\n");
        S_OK
    }
    pub fn notation_decl(
        &mut self,
        name: Option<&str>,
        public_id: Option<&str>,
        system_id: Option<&str>,
    ) -> HResult {
        let Some(name) = name.filter(|s| !s.is_empty()) else {
            return E_INVALIDARG;
        };
        self.output.push_str("<!NOTATION ");
        self.output.push_str(name);
        if public_id.is_none() && system_id.is_none() {
            return E_INVALIDARG;
        }
        if let Some(public) = public_id {
            self.output.push_str(" PUBLIC \"");
            self.output.push_str(public);
            self.output.push('"');
            if let Some(system) = system_id {
                self.output.push_str(" \"");
                self.output.push_str(system);
                self.output.push('"');
            }
        } else if let Some(system) = system_id {
            self.output.push_str(" SYSTEM \"");
            self.output.push_str(system);
            self.output.push('"');
        }
        self.output.push_str(">\r\n");
        S_OK
    }
    fn append_spaced(&mut self, part: &str) {
        if !part.is_empty() {
            self.output.push_str(part);
            self.output.push(' ');
        }
    }
    fn append_quoted_spaced(&mut self, part: &str) {
        self.output.push('"');
        self.output.push_str(part);
        self.output.push('"');
        if !part.is_empty() {
            self.output.push(' ');
        }
    }
    fn append_escaped(&mut self, input: &str, escape: bool, attribute: bool) {
        let mut chars = input.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    self.append_newline(escape && attribute);
                }
                '\n' => self.append_newline(escape && attribute),
                '<' if escape => self.output.push_str("&lt;"),
                '&' if escape => self.output.push_str("&amp;"),
                '>' if escape => self.output.push_str("&gt;"),
                '"' if escape && attribute => self.output.push_str("&quot;"),
                _ => self.output.push(c),
            }
        }
    }
    fn append_newline(&mut self, attribute: bool) {
        if attribute && matches!(self.class_version, Version::Msxml4 | Version::Msxml6) {
            self.output.push_str("&#xA;");
        } else {
            self.output.push_str("\r\n");
        }
    }
}
