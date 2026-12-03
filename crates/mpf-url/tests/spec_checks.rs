//! Checks the public export table against a snapshot of Wine 11.22 `dlls/url/url.spec`.

use mpf_url::*;

/// The export name and its kind as text, so the spec line and the table compare directly.
/// `stdcall` with a target becomes `alias TARGET`, `stdcall` without one becomes `stdcall`.
fn parse_spec_line(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("@ ")?;
    let (kind, decl) = rest.split_once(' ')?;
    let name_end = decl.find(['(', ' ']).unwrap_or(decl.len());
    let name = decl[..name_end].to_owned();
    match kind {
        "stub" => Some((name, "stub".to_owned())),
        "stdcall" => {
            let target = decl
                .rsplit_once(')')
                .map(|(_, after)| after.trim())
                .filter(|after| !after.is_empty());
            let label = match target {
                Some(target) => format!("alias {target}"),
                None => "stdcall".to_owned(),
            };
            Some((name, label))
        }
        _ => None,
    }
}

fn label(kind: ExportKind) -> String {
    match kind {
        ExportKind::Stdcall => "stdcall".to_owned(),
        ExportKind::Alias(target) => format!("alias {target}"),
        ExportKind::Stub => "stub".to_owned(),
    }
}

#[test]
fn export_table_matches_url_spec_in_order() {
    let text = include_str!("url.spec");
    let spec: Vec<(String, String)> = text
        .lines()
        .map(|line| parse_spec_line(line).expect("every url.spec line should parse"))
        .collect();
    let table: Vec<(String, String)> = EXPORTS
        .iter()
        .map(|&(name, kind)| (name.to_owned(), label(kind)))
        .collect();
    assert_eq!(
        table, spec,
        "EXPORTS should match url.spec name by name and kind"
    );
}

#[test]
fn every_stub_export_has_a_helper_with_its_name() {
    let helpers: [(&str, StubException); 13] = [
        ("AutodialHookCallback", autodial_hook_callback()),
        ("DummyEntryPoint", dummy_entry_point()),
        ("DummyEntryPointA", dummy_entry_point_a()),
        ("MIMEAssociationDialogA", mime_association_dialog_a()),
        ("MIMEAssociationDialogW", mime_association_dialog_w()),
        ("MailToProtocolHandler", mail_to_protocol_handler()),
        ("MailToProtocolHandlerA", mail_to_protocol_handler_a()),
        ("NewsProtocolHandler", news_protocol_handler()),
        ("NewsProtocolHandlerA", news_protocol_handler_a()),
        ("TranslateURLA", translate_url_a()),
        ("TranslateURLW", translate_url_w()),
        ("URLAssociationDialogA", url_association_dialog_a()),
        ("URLAssociationDialogW", url_association_dialog_w()),
    ];
    let stubs: Vec<&str> = EXPORTS
        .iter()
        .filter(|(_, kind)| *kind == ExportKind::Stub)
        .map(|(name, _)| *name)
        .collect();
    let named: Vec<&str> = helpers.iter().map(|(name, _)| *name).collect();
    assert_eq!(named, stubs, "one helper per @ stub export, in table order");
    for (name, record) in helpers {
        assert_eq!(
            record.function, name,
            "helper for {name} records its own name"
        );
    }
}
