//! Source- and PE-derived conformance checks for dpnlobby.

use super::*;
use std::path::Path;

const SOURCE_SPEC_ENTRY: &str =
    "@ stdcall DirectPlay8LobbyCreate(ptr ptr ptr) dpnet.DirectPlay8Create";

const DEF_ROWS: [(&str, bool, bool, &str); 10] = [
    (
        "i386-windows",
        true,
        false,
        "DirectPlay8LobbyCreate@12=dpnet.DirectPlay8Create @1",
    ),
    (
        "i386-windows",
        true,
        true,
        "DirectPlay8LobbyCreate=dpnet.DirectPlay8Create @1",
    ),
    (
        "x86_64-windows",
        false,
        false,
        "DirectPlay8LobbyCreate=dpnet.DirectPlay8Create @1",
    ),
    (
        "x86_64-windows",
        false,
        true,
        "DirectPlay8LobbyCreate=dpnet.DirectPlay8Create @1",
    ),
    (
        "arm-windows",
        false,
        false,
        "DirectPlay8LobbyCreate=dpnet.DirectPlay8Create @1",
    ),
    (
        "arm-windows",
        false,
        true,
        "DirectPlay8LobbyCreate=dpnet.DirectPlay8Create @1",
    ),
    (
        "aarch64-windows",
        false,
        false,
        "DirectPlay8LobbyCreate=dpnet.DirectPlay8Create @1",
    ),
    (
        "aarch64-windows",
        false,
        true,
        "DirectPlay8LobbyCreate=dpnet.DirectPlay8Create @1",
    ),
    (
        "arm64ec-windows",
        false,
        false,
        "DirectPlay8LobbyCreate=dpnet.DirectPlay8Create @1",
    ),
    (
        "arm64ec-windows",
        false,
        true,
        "DirectPlay8LobbyCreate=dpnet.DirectPlay8Create @1",
    ),
];

const PE_ROWS: [(&str, &str, u16, u16, &str, &str); 3] = [
    (
        "i386-windows",
        "dpnlobby.dll",
        1,
        1,
        "DirectPlay8LobbyCreate",
        "dpnet.DirectPlay8Create",
    ),
    (
        "x86_64-windows",
        "dpnlobby.dll",
        1,
        1,
        "DirectPlay8LobbyCreate",
        "dpnet.DirectPlay8Create",
    ),
    (
        "arm64ec-windows",
        "dpnlobby.dll",
        1,
        1,
        "DirectPlay8LobbyCreate",
        "dpnet.DirectPlay8Create",
    ),
];

const DATA_ONLY_TARGETS: [&str; 5] = [
    "i386-windows",
    "x86_64-windows",
    "arm-windows",
    "aarch64-windows",
    "arm64ec-windows",
];

#[test]
fn source_spec_and_makefile_match_the_port() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = std::fs::read_to_string(root.join("target/wine/dlls/dpnlobby/dpnlobby.spec"))
        .expect("read Wine dpnlobby.spec");
    let entries: Vec<_> = spec
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    assert_eq!(entries, [SOURCE_SPEC_ENTRY]);
    assert_eq!(FORWARDS.len(), entries.len());
    assert_eq!(FORWARDS[0].name, "DirectPlay8LobbyCreate");
    assert_eq!(FORWARDS[0].pointer_args, 3);
    assert_eq!(FORWARDS[0].forwarder_string(), "dpnet.DirectPlay8Create");

    let makefile = std::fs::read_to_string(root.join("target/wine/dlls/dpnlobby/Makefile.in"))
        .expect("read Wine dpnlobby Makefile.in");
    let assignment = |key: &str| {
        makefile.lines().find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| value.trim())
        })
    };
    assert_eq!(assignment("MODULE"), Some(MODULE));
    assert_eq!(assignment("EXTRADLLFLAGS"), Some("-Wb,--data-only"));
    assert_eq!(
        assignment("VER_FILEDESCRIPTION_STR"),
        Some("\"Wine DpnLobby dll\"")
    );
    assert_eq!(assignment("VER_PRODUCTVERSION"), Some("5,3,2600,2180"));
    assert_eq!(FILE_DESCRIPTION, "Wine DpnLobby dll");
    assert_eq!(PRODUCT_VERSION, [5, 3, 2600, 2180]);
    const { assert!(DATA_ONLY) };
}

#[test]
fn winebuild_def_lines_match_the_target_matrix() {
    for &(target, i386, kill_at, expected) in &DEF_ROWS {
        assert_eq!(
            FORWARDS[0].def_line(i386, kill_at),
            expected,
            "{target} kill_at={kill_at}"
        );
    }
}

#[test]
fn oracle_pe_rows_match_the_forwarder_table() {
    for &(target, dll, base, ordinal, name, forwarder) in &PE_ROWS {
        assert_eq!(DLL_NAME, dll, "{target}");
        assert_eq!(FORWARDS[0].ordinal, ordinal, "{target}");
        assert_eq!(FORWARDS[0].name, name, "{target}");
        assert_eq!(FORWARDS[0].forwarder_string(), forwarder, "{target}");
        assert_eq!(FORWARDS.iter().map(|entry| entry.ordinal).min(), Some(base));
    }
}

#[test]
fn winebuild_data_only_targets_accept_forwarders() {
    assert!(FORWARDS.iter().all(Forwarder::is_forward));
    for target in DATA_ONLY_TARGETS {
        assert!(data_only_accepts(true), "{target}");
    }
}

#[test]
fn built_x86_64_pe_exports_match_the_forwarder_table() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/oracle/wine-build/dlls/dpnlobby/x86_64-windows/dpnlobby.dll");
    let bytes = std::fs::read(&path)
        .unwrap_or_else(|error| panic!("read built PE {}: {error}", path.display()));
    let pe = parse_pe_exports(&bytes)
        .unwrap_or_else(|error| panic!("parse built PE {}: {error}", path.display()));

    assert_eq!(pe.machine, 0x8664, "PE machine");
    assert_eq!(pe.dll_name, DLL_NAME);
    assert_eq!(pe.ordinal_base, 1);
    assert_eq!(pe.function_count as usize, FORWARDS.len());
    assert_eq!(pe.named_export_count as usize, FORWARDS.len());
    assert_eq!(pe.exports.len(), FORWARDS.len());

    for actual in &pe.exports {
        let expected = forwarder_by_name(&actual.name)
            .unwrap_or_else(|| panic!("unexpected PE export {:?}", actual.name));
        assert_eq!(
            actual.ordinal,
            u32::from(expected.ordinal),
            "{} ordinal",
            actual.name
        );
        assert_eq!(
            actual.forwarder,
            expected.forwarder_string(),
            "{} forward target",
            actual.name
        );
        assert_eq!(forwarder_by_ordinal(actual.ordinal as u16), Some(expected));
    }

    for expected in FORWARDS {
        assert!(
            pe.exports.iter().any(|actual| {
                actual.name == expected.name
                    && actual.ordinal == u32::from(expected.ordinal)
                    && actual.forwarder == expected.forwarder_string()
            }),
            "missing PE export {}",
            expected.name
        );
    }
}

#[derive(Debug)]
struct ParsedExports {
    machine: u16,
    dll_name: String,
    ordinal_base: u32,
    function_count: u32,
    named_export_count: u32,
    exports: Vec<ParsedExport>,
}

#[derive(Debug)]
struct ParsedExport {
    name: String,
    ordinal: u32,
    forwarder: String,
}

fn parse_pe_exports(bytes: &[u8]) -> Result<ParsedExports, String> {
    if read_slice(bytes, 0, 2)? != b"MZ" {
        return Err("missing DOS signature".into());
    }
    let pe_offset = to_usize(read_u32(bytes, 0x3c)?)?;
    if read_slice(bytes, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".into());
    }

    let coff = checked_add(pe_offset, 4)?;
    let machine = read_u16(bytes, coff)?;
    let section_count = usize::from(read_u16(bytes, checked_add(coff, 2)?)?);
    let optional_size = usize::from(read_u16(bytes, checked_add(coff, 16)?)?);
    let optional = checked_add(coff, 20)?;
    let optional_bytes = read_slice(bytes, optional, optional_size)?;
    if read_u16(optional_bytes, 0)? != 0x20b {
        return Err("expected PE32+ optional header".into());
    }
    if read_u32(optional_bytes, 108)? == 0 {
        return Err("optional header has no data directories".into());
    }
    let export_rva = read_u32(optional_bytes, 112)?;
    let export_size = read_u32(optional_bytes, 116)?;
    if export_rva == 0 || export_size == 0 {
        return Err("missing export directory".into());
    }
    let headers_size = read_u32(optional_bytes, 60)?;

    let section_table = checked_add(optional, optional_size)?;
    let export_offset = rva_to_offset(
        bytes,
        export_rva,
        headers_size,
        section_table,
        section_count,
    )?;
    let dll_name_rva = read_u32(bytes, checked_add(export_offset, 12)?)?;
    let ordinal_base = read_u32(bytes, checked_add(export_offset, 16)?)?;
    let function_count = read_u32(bytes, checked_add(export_offset, 20)?)?;
    let named_export_count = read_u32(bytes, checked_add(export_offset, 24)?)?;
    let functions_rva = read_u32(bytes, checked_add(export_offset, 28)?)?;
    let names_rva = read_u32(bytes, checked_add(export_offset, 32)?)?;
    let name_ordinals_rva = read_u32(bytes, checked_add(export_offset, 36)?)?;
    let dll_name = read_rva_string(
        bytes,
        dll_name_rva,
        headers_size,
        section_table,
        section_count,
    )?;
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or_else(|| "export directory range overflows".to_string())?;
    let mut exports = Vec::with_capacity(to_usize(named_export_count)?);

    for name_index in 0..named_export_count {
        let name_entry_rva = array_entry_rva(names_rva, name_index, 4)?;
        let export_name_rva = read_rva_u32(
            bytes,
            name_entry_rva,
            headers_size,
            section_table,
            section_count,
        )?;
        let name = read_rva_string(
            bytes,
            export_name_rva,
            headers_size,
            section_table,
            section_count,
        )?;
        let ordinal_entry_rva = array_entry_rva(name_ordinals_rva, name_index, 2)?;
        let function_index = u32::from(read_rva_u16(
            bytes,
            ordinal_entry_rva,
            headers_size,
            section_table,
            section_count,
        )?);
        if function_index >= function_count {
            return Err(format!(
                "export {name:?} has an out-of-range function index"
            ));
        }

        let function_entry_rva = array_entry_rva(functions_rva, function_index, 4)?;
        let function_rva = read_rva_u32(
            bytes,
            function_entry_rva,
            headers_size,
            section_table,
            section_count,
        )?;
        if !(export_rva..export_end).contains(&function_rva) {
            return Err(format!("export {name:?} is not a forwarder"));
        }
        let forwarder = read_rva_string(
            bytes,
            function_rva,
            headers_size,
            section_table,
            section_count,
        )?;
        let ordinal = ordinal_base
            .checked_add(function_index)
            .ok_or_else(|| "export ordinal overflows".to_string())?;
        exports.push(ParsedExport {
            name,
            ordinal,
            forwarder,
        });
    }

    Ok(ParsedExports {
        machine,
        dll_name,
        ordinal_base,
        function_count,
        named_export_count,
        exports,
    })
}

fn rva_to_offset(
    bytes: &[u8],
    rva: u32,
    headers_size: u32,
    section_table: usize,
    section_count: usize,
) -> Result<usize, String> {
    if rva < headers_size {
        return to_usize(rva);
    }

    for section_index in 0..section_count {
        let section_offset = checked_add(section_table, section_index * 40)?;
        let virtual_size = read_u32(bytes, checked_add(section_offset, 8)?)?;
        let virtual_address = read_u32(bytes, checked_add(section_offset, 12)?)?;
        let raw_size = read_u32(bytes, checked_add(section_offset, 16)?)?;
        let raw_offset = read_u32(bytes, checked_add(section_offset, 20)?)?;
        let span = virtual_size.max(raw_size);
        let section_end = virtual_address
            .checked_add(span)
            .ok_or_else(|| "section RVA range overflows".to_string())?;
        if (virtual_address..section_end).contains(&rva) {
            let delta = rva - virtual_address;
            if delta >= raw_size {
                return Err("RVA points to uninitialized section data".into());
            }
            return checked_add(to_usize(raw_offset)?, to_usize(delta)?);
        }
    }
    Err(format!("RVA {rva:#x} is not backed by a PE section"))
}

fn read_rva_string(
    bytes: &[u8],
    rva: u32,
    headers_size: u32,
    section_table: usize,
    section_count: usize,
) -> Result<String, String> {
    let offset = rva_to_offset(bytes, rva, headers_size, section_table, section_count)?;
    let remaining = bytes
        .get(offset..)
        .ok_or_else(|| "string RVA is outside the file".to_string())?;
    let length = remaining
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| "unterminated PE string".to_string())?;
    String::from_utf8(remaining[..length].to_vec()).map_err(|error| error.to_string())
}

fn read_rva_u16(
    bytes: &[u8],
    rva: u32,
    headers_size: u32,
    section_table: usize,
    section_count: usize,
) -> Result<u16, String> {
    let offset = rva_to_offset(bytes, rva, headers_size, section_table, section_count)?;
    read_u16(bytes, offset)
}

fn read_rva_u32(
    bytes: &[u8],
    rva: u32,
    headers_size: u32,
    section_table: usize,
    section_count: usize,
) -> Result<u32, String> {
    let offset = rva_to_offset(bytes, rva, headers_size, section_table, section_count)?;
    read_u32(bytes, offset)
}

fn array_entry_rva(base_rva: u32, index: u32, entry_size: u32) -> Result<u32, String> {
    let displacement = index
        .checked_mul(entry_size)
        .ok_or_else(|| "export table offset overflows".to_string())?;
    base_rva
        .checked_add(displacement)
        .ok_or_else(|| "export table RVA overflows".to_string())
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let bytes = read_slice(bytes, offset, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let bytes = read_slice(bytes, offset, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn read_slice(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = checked_add(offset, length)?;
    bytes
        .get(offset..end)
        .ok_or_else(|| format!("file range {offset:#x}..{end:#x} is out of bounds"))
}

fn checked_add(left: usize, right: usize) -> Result<usize, String> {
    left.checked_add(right)
        .ok_or_else(|| "PE file offset overflows".to_string())
}

fn to_usize(value: u32) -> Result<usize, String> {
    usize::try_from(value).map_err(|_| format!("PE value {value:#x} does not fit this platform"))
}
