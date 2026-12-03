use mpf_wmi::EXPORTS;
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
struct PeExport {
    name: String,
    ordinal: u32,
    forwarder: String,
}

#[derive(Clone, Copy)]
struct Section {
    virtual_size: u32,
    virtual_address: u32,
    raw_size: u32,
    raw_offset: u32,
}

fn bytes_at(data: &[u8], offset: usize, length: usize) -> &[u8] {
    let end = offset.checked_add(length).expect("PE offset overflow");
    data.get(offset..end).expect("truncated PE data")
}

fn u16_at(data: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes_at(data, offset, 2).try_into().unwrap())
}

fn u32_at(data: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes_at(data, offset, 4).try_into().unwrap())
}

fn rva_to_offset(rva: u32, size_of_headers: u32, sections: &[Section], file_len: usize) -> usize {
    if rva < size_of_headers {
        let offset = rva as usize;
        assert!(offset < file_len, "header RVA is outside the PE file");
        return offset;
    }

    for section in sections {
        let span = section.virtual_size.max(section.raw_size);
        let end = section
            .virtual_address
            .checked_add(span)
            .expect("section RVA overflow");
        if (section.virtual_address..end).contains(&rva) {
            let relative = rva - section.virtual_address;
            assert!(
                relative < section.raw_size,
                "RVA is not backed by file data"
            );
            let offset = section
                .raw_offset
                .checked_add(relative)
                .expect("section file offset overflow") as usize;
            assert!(offset < file_len, "section RVA is outside the PE file");
            return offset;
        }
    }
    panic!("unmapped PE RVA {rva:#x}");
}

fn c_string_at(data: &[u8], offset: usize) -> String {
    let tail = data
        .get(offset..)
        .expect("PE string offset is out of bounds");
    let end = tail
        .iter()
        .position(|&byte| byte == 0)
        .expect("unterminated PE string");
    std::str::from_utf8(&tail[..end])
        .expect("PE export string is not UTF-8")
        .to_owned()
}

fn c_string_at_rva(data: &[u8], rva: u32, size_of_headers: u32, sections: &[Section]) -> String {
    c_string_at(
        data,
        rva_to_offset(rva, size_of_headers, sections, data.len()),
    )
}

fn pe_exports(data: &[u8]) -> Vec<PeExport> {
    assert_eq!(bytes_at(data, 0, 2), b"MZ", "bad DOS signature");
    let pe_offset = u32_at(data, 0x3c) as usize;
    assert_eq!(bytes_at(data, pe_offset, 4), b"PE\0\0", "bad PE signature");

    let coff = pe_offset + 4;
    assert_eq!(u16_at(data, coff), 0x8664, "oracle DLL must be x86-64");
    let section_count = usize::from(u16_at(data, coff + 2));
    let optional_size = usize::from(u16_at(data, coff + 16));
    let optional = coff + 20;
    assert_eq!(u16_at(data, optional), 0x20b, "oracle DLL must be PE32+");
    let size_of_headers = u32_at(data, optional + 60);
    let export_directory = optional + 112;
    let export_rva = u32_at(data, export_directory);
    let export_size = u32_at(data, export_directory + 4);
    assert_ne!(export_rva, 0, "PE has no export directory");
    assert_ne!(export_size, 0, "PE export directory has no size");

    let section_table = optional + optional_size;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let section = section_table + index * 40;
        sections.push(Section {
            virtual_size: u32_at(data, section + 8),
            virtual_address: u32_at(data, section + 12),
            raw_size: u32_at(data, section + 16),
            raw_offset: u32_at(data, section + 20),
        });
    }

    let export = rva_to_offset(export_rva, size_of_headers, &sections, data.len());
    let ordinal_base = u32_at(data, export + 16);
    let function_count = u32_at(data, export + 20) as usize;
    let name_count = u32_at(data, export + 24) as usize;
    let functions = rva_to_offset(
        u32_at(data, export + 28),
        size_of_headers,
        &sections,
        data.len(),
    );
    let names = rva_to_offset(
        u32_at(data, export + 32),
        size_of_headers,
        &sections,
        data.len(),
    );
    let name_ordinals = rva_to_offset(
        u32_at(data, export + 36),
        size_of_headers,
        &sections,
        data.len(),
    );

    assert_eq!(
        function_count,
        EXPORTS.len(),
        "unexpected PE function count"
    );
    assert_eq!(
        name_count, function_count,
        "PE has unnamed or missing exports"
    );
    let export_end = export_rva
        .checked_add(export_size)
        .expect("PE export directory range overflow");

    (0..name_count)
        .map(|index| {
            let name_rva = u32_at(data, names + index * 4);
            let function_index = usize::from(u16_at(data, name_ordinals + index * 2));
            assert!(
                function_index < function_count,
                "invalid PE export ordinal index"
            );
            let function_rva = u32_at(data, functions + function_index * 4);
            assert!(
                (export_rva..export_end).contains(&function_rva),
                "export is not a PE forwarder"
            );
            PeExport {
                name: c_string_at_rva(data, name_rva, size_of_headers, &sections),
                ordinal: ordinal_base + function_index as u32,
                forwarder: c_string_at_rva(data, function_rva, size_of_headers, &sections),
            }
        })
        .collect()
}

fn repository_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn oracle_pe_export_inventory_matches_every_modeled_alias() {
    let dll = repository_root().join("target/oracle/wine-build/dlls/wmi/x86_64-windows/wmi.dll");
    let data = std::fs::read(&dll)
        .unwrap_or_else(|error| panic!("could not read oracle PE {}: {error}", dll.display()));
    let actual = pe_exports(&data);
    let expected: Vec<_> = EXPORTS
        .iter()
        .map(|export| PeExport {
            name: export.name.to_owned(),
            ordinal: u32::from(export.ordinal),
            forwarder: export.forward.to_owned(),
        })
        .collect();

    assert_eq!(actual, expected, "wmi.dll PE export inventory mismatch");
}

#[test]
fn source_spec_matches_the_complete_export_metadata() {
    let spec = repository_root().join("target/wine/dlls/wmi/wmi.spec");
    let contents = std::fs::read_to_string(&spec)
        .unwrap_or_else(|error| panic!("could not read Wine spec {}: {error}", spec.display()));
    let mut index = 0;

    for line in contents.lines().filter(|line| !line.trim().is_empty()) {
        let body = line
            .strip_prefix("@ stdcall ")
            .unwrap_or_else(|| panic!("unexpected spec declaration: {line}"));
        let (ret64, body) = if let Some(body) = body.strip_prefix("-ret64 ") {
            (true, body)
        } else {
            (false, body)
        };
        let (declaration, forward) = body
            .rsplit_once(' ')
            .unwrap_or_else(|| panic!("missing forwarder in spec row: {line}"));
        let (name, args_with_close) = declaration
            .split_once('(')
            .unwrap_or_else(|| panic!("missing argument list in spec row: {line}"));
        let (args, after_close) = args_with_close
            .split_once(')')
            .unwrap_or_else(|| panic!("unterminated argument list in spec row: {line}"));
        assert!(
            after_close.is_empty(),
            "unexpected text after argument list: {line}"
        );

        let export = EXPORTS
            .get(index)
            .unwrap_or_else(|| panic!("spec has more than {} declarations", EXPORTS.len()));
        assert_eq!(export.ordinal, (index + 1) as u16, "spec row {line}");
        assert_eq!(name, export.name, "spec name mismatch at row {}", index + 1);
        assert_eq!(args, export.args, "spec argument mismatch for {name}");
        assert_eq!(ret64, export.ret64, "spec return flag mismatch for {name}");
        assert_eq!(forward, export.forward, "forwarder for {name}");
        index += 1;
    }

    assert_eq!(index, EXPORTS.len(), "spec declaration count mismatch");
}
