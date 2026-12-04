use super::*;

#[test]
fn shared_source_helpers_follow_the_module_version() {
    assert_eq!(std::hint::black_box(X3DAUDIO1_VER), 0);
    assert_eq!(std::hint::black_box(XAUDIO2_VER), 0);
    assert_eq!(std::hint::black_box(X3DAUDIO_HANDLE_BYTESIZE), 20);
    assert!(module_calling_convention() == CallingConvention::Stdcall);
    assert_eq!(module_calculate_symbol(), "LEGACY_X3DAudioCalculate");

    let handle = [0x5a; X3DAUDIO_HANDLE_BYTESIZE];
    assert!(
        legacy_x3daudio_initialize(0x3, X3DAUDIO_SPEED_OF_SOUND, handle)
            == ForwardedCall::F3DAudioInitialize {
                chanmask: 0x3,
                speed_of_sound: X3DAUDIO_SPEED_OF_SOUND,
                handle,
            }
    );
    assert!(
        legacy_x3daudio_calculate(handle, 0x1000, 0x2000, X3DAUDIO_CALCULATE_MATRIX, 0x3000)
            == ForwardedCall::F3DAudioCalculate {
                handle,
                listener: 0x1000,
                emitter: 0x2000,
                flags: X3DAUDIO_CALCULATE_MATRIX,
                out: 0x3000,
            }
    );
}
use std::path::{Path, PathBuf};

const SPEC_ROWS: [&str; 4] = [
    "@ stdcall -arch=i386 _X3DAudioCalculate@20(ptr ptr ptr long ptr) LEGACY_X3DAudioCalculate",
    "@ stdcall -arch=i386 _X3DAudioInitialize@12(long float ptr) LEGACY_X3DAudioInitialize",
    "@ stdcall -arch=!i386 X3DAudioCalculate(ptr ptr ptr long ptr) LEGACY_X3DAudioCalculate",
    "@ stdcall -arch=!i386 X3DAudioInitialize(long float ptr) LEGACY_X3DAudioInitialize",
];

const EXPECTED_ROWS: [(u16, &str, &str, usize, &str); 4] = [
    (
        1,
        "_X3DAudioCalculate@20",
        "i386",
        5,
        "LEGACY_X3DAudioCalculate",
    ),
    (
        2,
        "_X3DAudioInitialize@12",
        "i386",
        3,
        "LEGACY_X3DAudioInitialize",
    ),
    (
        1,
        "X3DAudioCalculate",
        "!i386",
        5,
        "LEGACY_X3DAudioCalculate",
    ),
    (
        2,
        "X3DAudioInitialize",
        "!i386",
        3,
        "LEGACY_X3DAudioInitialize",
    ),
];

#[test]
fn metadata_matches_the_wine_spec_and_makefile() {
    assert_eq!(MODULE_NAME, "x3daudio1_0.dll");
    assert_eq!(EXPORTS.len(), SPEC_ROWS.len());

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let spec = std::fs::read_to_string(root.join("target/wine/dlls/x3daudio1_0/x3daudio1_0.spec"))
        .expect("read Wine x3daudio1_0.spec");
    let spec_rows: Vec<_> = spec
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    assert_eq!(spec_rows, SPEC_ROWS);

    for (entry, (ordinal, name, arch, arg_count, target)) in EXPORTS.iter().zip(EXPECTED_ROWS) {
        assert_eq!(entry.ordinal, ordinal, "{name} ordinal");
        assert_eq!(entry.name, name);
        assert_eq!(entry.calling_convention, "stdcall");
        assert_eq!(entry.arch, arch);
        assert_eq!(entry.arg_count, arg_count);
        assert_eq!(entry.target, target);
        assert_eq!(find_by_name(name), Some(entry));
    }
    assert_eq!(find_by_name("X3DAudioMissing"), None);

    let makefile = std::fs::read_to_string(root.join("target/wine/dlls/x3daudio1_0/Makefile.in"))
        .expect("read Wine x3daudio1_0 Makefile.in");
    for (key, value) in [
        ("EXTRADEFS", "-DX3DAUDIO1_VER=0 -DXAUDIO2_VER=0"),
        ("MODULE", "x3daudio1_0.dll"),
        ("PARENTSRC", "../xaudio2_7"),
        ("IMPORTS", "$(FAUDIO_PE_LIBS)"),
        ("EXTRAINCL", "$(FAUDIO_PE_CFLAGS)"),
    ] {
        assert_eq!(makefile_assignment(&makefile, key), Some(value), "{key}");
    }
    assert!(makefile.lines().any(|line| line.trim() == "x3daudio.c"));
}

fn makefile_assignment<'a>(makefile: &'a str, key: &str) -> Option<&'a str> {
    makefile.lines().find_map(|line| {
        let (name, value) = line.split_once('=')?;
        (name.trim() == key).then(|| value.trim())
    })
}

#[test]
fn available_oracle_pes_match_the_export_table() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let images = [
        (
            "i386",
            0x014c,
            root.join("target/oracle/prefix/drive_c/windows/syswow64/x3daudio1_0.dll"),
        ),
        (
            "!i386",
            0x8664,
            root.join("target/oracle/wine-build/dlls/x3daudio1_0/x86_64-windows/x3daudio1_0.dll"),
        ),
    ];

    let mut checked = 0;
    for (arch, machine, path) in images {
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("oracle PE unavailable, skipping {arch}: {}", path.display());
                continue;
            }
            Err(error) => panic!("read oracle PE {}: {error}", path.display()),
        };
        let pe = parse_pe_exports(&bytes)
            .unwrap_or_else(|error| panic!("parse oracle PE {}: {error}", path.display()));

        assert_eq!(pe.machine, machine, "{arch} PE machine");
        assert_eq!(pe.module_name, MODULE_NAME, "{arch} module name");
        assert_eq!(pe.ordinal_base, 1, "{arch} ordinal base");
        assert_eq!(pe.function_count, 2, "{arch} export address count");
        assert_eq!(pe.named_export_count, 2, "{arch} named export count");

        let expected: Vec<_> = EXPORTS
            .iter()
            .filter(|entry| entry.arch == arch)
            .map(|entry| (u32::from(entry.ordinal), entry.name))
            .collect();
        let actual: Vec<_> = pe
            .exports
            .iter()
            .map(|entry| (entry.ordinal, entry.name.as_str()))
            .collect();
        assert_eq!(actual, expected, "{arch} PE name/ordinal table");
        assert!(pe.exports.iter().all(|entry| entry.forwarder.is_none()));
        checked += 1;
    }

    if checked == 0 {
        eprintln!("no x3daudio1_0 oracle PE available; PE conformance check skipped");
    }
}

#[derive(Debug)]
struct ParsedPeExports {
    machine: u16,
    module_name: String,
    ordinal_base: u32,
    function_count: u32,
    named_export_count: u32,
    exports: Vec<ParsedExport>,
}

#[derive(Debug)]
struct ParsedExport {
    name: String,
    ordinal: u32,
    forwarder: Option<String>,
}

fn parse_pe_exports(bytes: &[u8]) -> Result<ParsedPeExports, String> {
    if read_slice(bytes, 0, 2)? != b"MZ" {
        return Err("missing DOS signature".into());
    }
    let pe_offset = usize::try_from(read_u32(bytes, 0x3c)?)
        .map_err(|_| "PE header offset does not fit usize")?;
    if read_slice(bytes, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".into());
    }

    let coff = checked_add(pe_offset, 4)?;
    let machine = read_u16(bytes, coff)?;
    let section_count = usize::from(read_u16(bytes, checked_add(coff, 2)?)?);
    let optional_size = usize::from(read_u16(bytes, checked_add(coff, 16)?)?);
    let optional = checked_add(coff, 20)?;
    let optional_header = read_slice(bytes, optional, optional_size)?;
    let (directory_count_offset, directory_offset) = match read_u16(optional_header, 0)? {
        0x10b => (92, 96),
        0x20b => (108, 112),
        _ => return Err("unsupported optional-header magic".into()),
    };
    if read_u32(optional_header, directory_count_offset)? == 0 {
        return Err("optional header has no data directories".into());
    }
    let export_rva = read_u32(optional_header, directory_offset)?;
    let export_size = read_u32(optional_header, directory_offset + 4)?;
    if export_rva == 0 || export_size == 0 {
        return Err("missing export directory".into());
    }

    let headers_size = read_u32(optional_header, 60)?;
    let section_table = checked_add(optional, optional_size)?;
    let export_offset = rva_to_offset(
        bytes,
        export_rva,
        headers_size,
        section_table,
        section_count,
    )?;
    let module_name_rva = read_u32(bytes, checked_add(export_offset, 12)?)?;
    let ordinal_base = read_u32(bytes, checked_add(export_offset, 16)?)?;
    let function_count = read_u32(bytes, checked_add(export_offset, 20)?)?;
    let named_export_count = read_u32(bytes, checked_add(export_offset, 24)?)?;
    let functions_rva = read_u32(bytes, checked_add(export_offset, 28)?)?;
    let names_rva = read_u32(bytes, checked_add(export_offset, 32)?)?;
    let name_ordinals_rva = read_u32(bytes, checked_add(export_offset, 36)?)?;
    let module_name = read_rva_string(
        bytes,
        module_name_rva,
        headers_size,
        section_table,
        section_count,
    )?;
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or_else(|| "export directory range overflows".to_string())?;
    let named_count =
        usize::try_from(named_export_count).map_err(|_| "named export count does not fit usize")?;
    let mut exports = Vec::with_capacity(named_count);

    for name_index in 0..named_export_count {
        let name_rva = read_rva_u32(
            bytes,
            array_entry_rva(names_rva, name_index, 4)?,
            headers_size,
            section_table,
            section_count,
        )?;
        let name = read_rva_string(bytes, name_rva, headers_size, section_table, section_count)?;
        let function_index = u32::from(read_rva_u16(
            bytes,
            array_entry_rva(name_ordinals_rva, name_index, 2)?,
            headers_size,
            section_table,
            section_count,
        )?);
        if function_index >= function_count {
            return Err(format!("export {name:?} has an invalid function index"));
        }
        let function_rva = read_rva_u32(
            bytes,
            array_entry_rva(functions_rva, function_index, 4)?,
            headers_size,
            section_table,
            section_count,
        )?;
        let ordinal = ordinal_base
            .checked_add(function_index)
            .ok_or_else(|| "export ordinal overflows".to_string())?;
        let forwarder = if (export_rva..export_end).contains(&function_rva) {
            Some(read_rva_string(
                bytes,
                function_rva,
                headers_size,
                section_table,
                section_count,
            )?)
        } else {
            None
        };
        exports.push(ParsedExport {
            name,
            ordinal,
            forwarder,
        });
    }

    Ok(ParsedPeExports {
        machine,
        module_name,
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
        return usize::try_from(rva).map_err(|_| "header RVA does not fit usize".into());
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
            let raw_offset = usize::try_from(raw_offset)
                .map_err(|_| "section file offset does not fit usize")?;
            let delta =
                usize::try_from(delta).map_err(|_| "section RVA delta does not fit usize")?;
            return checked_add(raw_offset, delta);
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

fn read_slice(bytes: &[u8], offset: usize, length: usize) -> Result<&[u8], String> {
    let end = checked_add(offset, length)?;
    bytes
        .get(offset..end)
        .ok_or_else(|| format!("file range {offset:#x}..{end:#x} is out of bounds"))
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let raw: [u8; 2] = read_slice(bytes, offset, 2)?
        .try_into()
        .map_err(|_| "invalid 16-bit field")?;
    Ok(u16::from_le_bytes(raw))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let raw: [u8; 4] = read_slice(bytes, offset, 4)?
        .try_into()
        .map_err(|_| "invalid 32-bit field")?;
    Ok(u32::from_le_bytes(raw))
}

fn checked_add(left: usize, right: usize) -> Result<usize, String> {
    left.checked_add(right)
        .ok_or_else(|| "file offset overflows".into())
}
