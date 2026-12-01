//! Oracles: Wine dlls/msxml3/tests/domdoc.c (test_mxnamespacemanager,
//! test_mxnamespacemanager_override), tests/saxreader.c (test_mxattr_addAttribute,
//! test_mxattr_clear, test_mxattr_localname). Additional boundaries cite C helpers.
use crate::mxattributes::{MxAttribute, MxAttributes};
use crate::mxwriter::Version;
use crate::namespace::{NamespaceManager, E_XML_BUFFERTOOSMALL, XML_URI};
use crate::node_type::{fixed_node_name, node_type_from_typestring, node_type_string};
use crate::*;

const VERSIONS: [Version; 6] = [
    Version::Default,
    Version::Msxml2,
    Version::Msxml26,
    Version::Msxml3,
    Version::Msxml4,
    Version::Msxml6,
];

#[test]
fn node_type_names_and_boundaries() {
    // domdoc.c::get_node_type_from_typestring, DOMNodeType in include/msxml.idl.
    let names = [
        "element",
        "attribute",
        "text",
        "cdatasection",
        "entityreference",
        "entity",
        "processinginstruction",
        "comment",
        "document",
        "documenttype",
        "documentfragment",
        "notation",
    ];
    for (index, name) in names.into_iter().enumerate() {
        let kind = index as i32 + 1;
        assert_eq!(node_type_from_typestring(name), Some(kind));
        assert_eq!(node_type_from_typestring(&name.to_uppercase()), Some(kind));
        assert_eq!(node_type_string(kind), Some(name));
    }
    for unknown in ["", "1", " element", "CDATA", "element ", "élément"] {
        assert_eq!(node_type_from_typestring(unknown), None);
    }
    for kind in [i32::MIN, -1, 0, 13, i32::MAX] {
        assert_eq!(node_type_string(kind), None);
    }
    // tests/domdoc.c fixed nodeName checks at 1715, 6499, 15763, 16353, 17356;
    // text.c, cdata.c, comment.c, domdoc.c and docfrag.c get_nodeName.
    for (kind, name) in [
        (3, "#text"),
        (4, "#cdata-section"),
        (8, "#comment"),
        (9, "#document"),
        (11, "#document-fragment"),
    ] {
        assert_eq!(fixed_node_name(kind), Some(name));
    }
    for kind in [-1, 0, 1, 2, 5, 6, 7, 10, 12, 13] {
        assert_eq!(fixed_node_name(kind), None);
    }
}

#[test]
fn namespace_default_context_and_buffers() {
    let mut n = NamespaceManager::default();
    assert!(n.allow_override());
    assert_eq!(n.pop_context(), E_FAIL);
    assert_eq!(n.declared_prefix(0), Ok("xml"));
    for index in [-1, 1, i32::MAX] {
        assert_eq!(n.declared_prefix(index), Err(E_FAIL));
    }
    assert_eq!(n.declared_prefix_buffer(0, None), Ok(("xml", 3)));
    assert_eq!(
        n.declared_prefix_buffer(0, Some(2)),
        Err(E_XML_BUFFERTOOSMALL)
    );
    assert_eq!(n.declared_prefix_buffer(0, Some(3)), Ok(("xml", 3)));
    assert_eq!(n.declared_prefix_buffer(-1, None), Err(E_FAIL));
    assert_eq!(n.uri(Some("xml"), false), Ok(Some(XML_URI)));
    assert_eq!(n.uri(Some("xml1"), false), Ok(None));
    assert_eq!(n.uri(None, false), Err(E_INVALIDARG));
    assert_eq!(n.uri(Some("xml"), true), Err(E_NOTIMPL));
    // Count excluding terminator: literal XML namespace is 36 UTF-16 units.
    assert_eq!(
        n.uri_buffer(Some("xml"), false, None),
        Ok((Some(XML_URI), 36))
    );
    assert_eq!(
        n.uri_buffer(Some("xml"), false, Some(35)),
        Err(E_XML_BUFFERTOOSMALL)
    );
    assert_eq!(
        n.uri_buffer(Some("xml"), false, Some(36)),
        Ok((Some(XML_URI), 36))
    );
    assert_eq!(n.uri_buffer(Some("missing"), false, Some(0)), Ok((None, 0)));
    assert_eq!(n.uri_buffer(None, false, None), Err(E_INVALIDARG));
    assert_eq!(n.prefix(None, 0), Err(E_INVALIDARG));
    assert_eq!(n.prefix(Some(""), 0), Err(E_INVALIDARG));
    assert_eq!(n.prefix(Some("ns0 uri"), 0), Err(E_FAIL));
    assert_eq!(n.prefix(Some(XML_URI), 0), Ok("xml"));
    for index in [-1, 1, 2] {
        assert_eq!(n.prefix(Some(XML_URI), index), Err(E_FAIL));
    }
    assert_eq!(n.prefix_buffer(Some(XML_URI), 0, None), Ok(("xml", 3)));
    assert_eq!(
        n.prefix_buffer(Some(XML_URI), 0, Some(2)),
        Err(E_XML_BUFFERTOOSMALL)
    );
    assert_eq!(n.prefix_buffer(Some(XML_URI), 0, Some(3)), Ok(("xml", 3)));
    assert_eq!(n.prefix_buffer(None, 0, None), Err(E_INVALIDARG));
}

#[test]
fn namespace_declarations_and_override_order() {
    let mut n = NamespaceManager::default();
    assert_eq!(n.declare_prefix(None, None), S_OK);
    // Safe handling of C's stored NULL URI (documented divergence).
    assert_eq!(n.uri(Some(""), false), Ok(Some("")));
    assert_eq!(n.prefix(Some("missing"), 0), Err(E_FAIL));
    assert_eq!(n.declare_prefix(None, Some("ns0 uri")), S_FALSE);
    for prefix in ["ns0", "", "xml", "xmlns"] {
        assert_eq!(n.declare_prefix(Some(prefix), None), E_INVALIDARG);
    }
    for prefix in ["xml", "xmlns"] {
        assert_eq!(n.declare_prefix(Some(prefix), Some("uri1")), E_INVALIDARG);
    }
    assert_eq!(n.declare_prefix(Some("ns1"), Some("ns1 uri")), S_OK);
    assert_eq!(n.declared_prefix(1), Ok("ns1"));
    assert_eq!(n.declared_prefix(2), Ok(""));
    assert_eq!(n.prefix(Some("ns0 uri"), 0), Ok(""));
    n.set_allow_override(false);
    assert!(!n.allow_override());
    assert_eq!(n.declare_prefix(Some("ns1"), Some("replacement")), E_FAIL);
    assert_eq!(n.uri(Some("ns1"), false), Ok(Some("ns1 uri")));
    n.set_allow_override(true);
    assert_eq!(n.declare_prefix(Some("ns1"), Some("replacement")), S_FALSE);
    assert_eq!(n.uri(Some("ns1"), false), Ok(Some("replacement")));
    assert_eq!(n.declared_prefix(1), Ok("ns1"));
    assert_eq!(n.declare_prefix(Some(""), Some("")), S_FALSE);
    assert_eq!(n.uri_buffer(Some(""), false, Some(0)), Ok((Some(""), 0)));
}

#[test]
fn namespace_contexts_and_utf16_lengths() {
    let mut n = NamespaceManager::default();
    assert_eq!(n.declare_prefix(Some("ns1"), Some("uri")), S_OK);
    n.push_context();
    assert_eq!(n.declared_prefix(1), Err(E_FAIL));
    assert_eq!(n.uri(Some("ns1"), false), Ok(None));
    assert_eq!(n.prefix(Some("uri"), 0), Ok("ns1"));
    assert_eq!(n.declare_prefix(Some("ns2"), Some("uri")), S_OK);
    assert_eq!(n.prefix(Some("uri"), 0), Ok("ns2"));
    assert_eq!(n.pop_context(), S_OK);
    assert_eq!(n.uri(Some("ns2"), false), Ok(None));
    assert_eq!(n.prefix(Some("uri"), 0), Ok("ns1"));
    // mxnamespace.c uses SysStringLen, not bytes or Unicode scalar counts.
    assert_eq!(n.declare_prefix(Some("😀"), Some("é😀")), S_OK);
    assert_eq!(n.declared_prefix_buffer(1, Some(2)), Ok(("😀", 2)));
    assert_eq!(
        n.prefix_buffer(Some("é😀"), 0, Some(1)),
        Err(E_XML_BUFFERTOOSMALL)
    );
    assert_eq!(
        n.uri_buffer(Some("😀"), false, Some(3)),
        Ok((Some("é😀"), 3))
    );
    // Lookup uses wcscmp, so casing is significant (unlike type-name parsing).
    assert_eq!(n.declare_prefix(Some("XML"), Some("uri")), S_OK);
    assert_eq!(n.prefix(Some("URI"), 0), Err(E_FAIL));
}

#[test]
fn attribute_addition_and_version_checks() {
    assert!(MxAttributes::default().is_empty());
    for version in VERSIONS {
        let mut attrs = MxAttributes::new(version);
        assert_eq!(attrs.length_hr(true), Ok(0));
        assert_eq!(attrs.length_hr(false), Err(E_POINTER));
        for index in [-1, 0, i32::MAX] {
            assert_eq!(attrs.get(index), Err(E_INVALIDARG));
            assert_eq!(attrs.type_hr(index, false), Err(E_INVALIDARG));
            assert_eq!(attrs.value_hr(index, false), Err(E_INVALIDARG));
        }
        for null_index in 0..5 {
            let mut args = [
                Some("uri"),
                Some("local"),
                Some("ns:qname"),
                Some("type"),
                Some("value"),
            ];
            args[null_index] = None;
            let hr = attrs.add_attribute(args[0], args[1], args[2], args[3], args[4]);
            assert_eq!(
                hr,
                if version == Version::Msxml6 {
                    S_OK
                } else {
                    E_INVALIDARG
                }
            );
            attrs.clear();
        }
        assert_eq!(
            attrs.add_attribute(
                Some("uri"),
                Some("local"),
                Some("ns:qname"),
                Some("type"),
                Some("value")
            ),
            S_OK
        );
        assert_eq!(attrs.len(), 1);
        assert!(!attrs.is_empty());
        assert_eq!(
            attrs.get(0).unwrap(),
            &MxAttribute {
                uri: "uri".into(),
                local: "local".into(),
                qname: "ns:qname".into(),
                type_: "type".into(),
                value: "value".into()
            }
        );
        assert_eq!(attrs.type_hr(0, true), Ok("type"));
        assert_eq!(attrs.value_hr(0, true), Ok("value"));
        // On versions other than default/3, NULL out pointers would crash C;
        // this safe API deliberately uses the default/3 E_POINTER result.
        assert_eq!(attrs.type_hr(0, false), Err(E_POINTER));
        assert_eq!(attrs.value_hr(0, false), Err(E_POINTER));
    }
    let mut attrs = MxAttributes::new(Version::Msxml6);
    assert_eq!(attrs.add_attribute(None, None, None, None, None), S_OK);
    assert_eq!(attrs.get(0), Ok(&MxAttribute::default()));
}

#[test]
fn attribute_search_errors_and_first_match() {
    // mxwriter.c SAXAttributes_getIndexFrom*, getValueFrom*: first match, exact case.
    for version in VERSIONS {
        let mut attrs = MxAttributes::new(version);
        let strict = matches!(version, Version::Default | Version::Msxml3);
        let pointer_error = if strict { E_POINTER } else { E_INVALIDARG };
        for value in ["first", "second"] {
            assert_eq!(
                attrs.add_attribute(
                    Some("uri"),
                    Some("local"),
                    Some("ns:qname"),
                    Some("type"),
                    Some(value)
                ),
                S_OK
            );
        }
        assert_eq!(
            attrs.index_from_name(Some("uri"), Some("local"), true),
            Ok(0)
        );
        assert_eq!(attrs.index_from_qname(Some("ns:qname"), true), Ok(0));
        assert_eq!(
            attrs.value_from_name(Some("uri"), Some("local"), true),
            Ok("first")
        );
        assert_eq!(attrs.value_from_qname(Some("ns:qname"), true), Ok("first"));
        for (uri, local) in [
            (None, Some("local")),
            (Some("uri"), None),
            (Some("URI"), Some("local")),
            (Some("uri"), Some("LOCAL")),
        ] {
            assert_eq!(attrs.index_from_name(uri, local, true), Err(E_INVALIDARG));
            assert_eq!(
                attrs.value_from_name(uri, local, true),
                Err(if uri.is_none() || local.is_none() {
                    pointer_error
                } else {
                    E_INVALIDARG
                })
            );
        }
        for qname in [None, Some(""), Some("NS:qname"), Some("missing")] {
            assert_eq!(attrs.index_from_qname(qname, true), Err(E_INVALIDARG));
            assert_eq!(
                attrs.value_from_qname(qname, true),
                Err(if qname.is_none() {
                    pointer_error
                } else {
                    E_INVALIDARG
                })
            );
        }
        assert_eq!(
            attrs.index_from_name(Some("uri"), Some("local"), false),
            Err(pointer_error)
        );
        assert_eq!(
            attrs.index_from_qname(Some("ns:qname"), false),
            Err(pointer_error)
        );
        assert_eq!(
            attrs.value_from_name(Some("uri"), Some("local"), false),
            Err(pointer_error)
        );
        assert_eq!(
            attrs.value_from_qname(Some("ns:qname"), false),
            Err(pointer_error)
        );
        assert_eq!(
            attrs.add_attribute(Some(""), Some(""), Some(""), Some(""), Some("")),
            S_OK
        );
        assert_eq!(attrs.index_from_name(Some(""), Some(""), true), Ok(2));
        assert_eq!(attrs.index_from_qname(Some(""), true), Err(E_INVALIDARG));
    }
}

#[test]
fn attribute_mutation_removal_and_clear() {
    // tests/saxreader.c test_mxattr_clear/localname; mxwriter.c MXAttributes_set* / removeAttribute.
    let mut attrs = MxAttributes::default();
    for index in [-1, 0, i32::MAX] {
        assert_eq!(attrs.set_local_name(index, "local"), E_INVALIDARG);
        assert_eq!(attrs.set_qname(index, "qname"), E_INVALIDARG);
        assert_eq!(attrs.set_uri(index, "uri"), E_INVALIDARG);
        assert_eq!(attrs.set_value(index, "value"), E_INVALIDARG);
        assert_eq!(attrs.remove_attribute(index), E_INVALIDARG);
    }
    for value in ["one", "two", "three"] {
        assert_eq!(
            attrs.add_attribute(Some(""), Some(""), Some(""), Some("CDATA"), Some(value)),
            S_OK
        );
    }
    assert_eq!(attrs.set_local_name(0, "local"), S_OK);
    assert_eq!(attrs.set_qname(0, "qname"), S_OK);
    assert_eq!(attrs.set_uri(0, "uri"), S_OK);
    assert_eq!(attrs.set_value(0, "new"), S_OK);
    assert_eq!(
        attrs.value_from_name(Some("uri"), Some("local"), true),
        Ok("new")
    );
    assert_eq!(attrs.value_from_qname(Some("qname"), true), Ok("new"));
    assert_eq!(attrs.remove_attribute(1), S_OK);
    assert_eq!(attrs.value_hr(1, true), Ok("three"));
    assert_eq!(attrs.remove_attribute(1), S_OK);
    assert_eq!(attrs.len(), 1);
    attrs.clear();
    attrs.clear();
    assert!(attrs.is_empty());
}
