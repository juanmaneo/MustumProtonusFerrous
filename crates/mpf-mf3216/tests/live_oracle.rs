//! Live Wine oracle for `mf3216.dll`: verifies both architecture export tables, then calls every
//! named export in the x86-64 build DLL with the real `stubprobe.exe`.
//!
//! The live call proves that the DLL loads (default `DllMain` returns TRUE on attach) and that
//! each named stub raises the modeled `EXCEPTION_WINE_STUB` record. The 32-bit DLL is inspected
//! from Wine's prefix because this oracle build only emits the x86-64 DLL artifact. The probe
//! cannot observe `DisableThreadLibraryCalls` or `DllMain` behavior for other reasons.
//!
//! This test fails if its oracle artifacts are absent; silently skipping it would hide drift.

use mpf_mf3216::{
    dll_main, export_stub_by_name, NamedExport, StubControlFlow, DLL_PROCESS_ATTACH, NAMED_EXPORTS,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PeArchitecture {
    X86,
    X86_64,
}

#[derive(Debug)]
struct PeExports {
    architecture: PeArchitecture,
    function_count: u32,
    named_exports: Vec<(String, u32)>,
}

fn checked_range(bytes: &[u8], start: usize, length: usize) -> Result<&[u8], String> {
    let end = start
        .checked_add(length)
        .ok_or_else(|| format!("range overflow at {start:#x} for {length} bytes"))?;
    bytes
        .get(start..end)
        .ok_or_else(|| format!("file is truncated at {start:#x} for {length} bytes"))
}

fn read_u16(bytes: &[u8], offset: usize) -> Result<u16, String> {
    let raw = checked_range(bytes, offset, 2)?;
    Ok(u16::from_le_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let raw = checked_range(bytes, offset, 4)?;
    Ok(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn rva_to_offset(
    bytes: &[u8],
    section_table: usize,
    section_count: u16,
    rva: u32,
    length: usize,
) -> Result<usize, String> {
    for index in 0..usize::from(section_count) {
        let section = section_table
            .checked_add(index * 40)
            .ok_or_else(|| "section table offset overflow".to_owned())?;
        let virtual_address = read_u32(bytes, section + 12)?;
        let raw_size = read_u32(bytes, section + 16)?;
        let raw_offset = read_u32(bytes, section + 20)?;
        let Some(delta) = rva.checked_sub(virtual_address) else {
            continue;
        };
        if delta <= raw_size && length <= (raw_size - delta) as usize {
            let offset = usize::try_from(raw_offset)
                .ok()
                .and_then(|base| base.checked_add(delta as usize))
                .ok_or_else(|| "section file offset overflow".to_owned())?;
            checked_range(bytes, offset, length)?;
            return Ok(offset);
        }
    }
    Err(format!("RVA {rva:#x} is not backed by a file section"))
}

fn read_export_name(
    bytes: &[u8],
    section_table: usize,
    section_count: u16,
    rva: u32,
) -> Result<String, String> {
    let offset = rva_to_offset(bytes, section_table, section_count, rva, 1)?;
    let tail = bytes
        .get(offset..)
        .ok_or_else(|| format!("export name offset {offset:#x} is outside the file"))?;
    let end = tail
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("unterminated export name at {offset:#x}"))?;
    std::str::from_utf8(&tail[..end])
        .map(str::to_owned)
        .map_err(|error| format!("export name at {offset:#x} is not UTF-8: {error}"))
}

fn parse_pe_exports(path: &Path) -> Result<PeExports, String> {
    let bytes = fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    if checked_range(&bytes, 0, 2)? != b"MZ" {
        return Err(format!("{} has no DOS header", path.display()));
    }

    let pe_offset = usize::try_from(read_u32(&bytes, 0x3c)?)
        .map_err(|_| "PE header offset does not fit usize".to_owned())?;
    if checked_range(&bytes, pe_offset, 4)? != b"PE\0\0" {
        return Err(format!("{} has no PE signature", path.display()));
    }

    let machine = read_u16(&bytes, pe_offset + 4)?;
    let architecture = match machine {
        0x014c => PeArchitecture::X86,
        0x8664 => PeArchitecture::X86_64,
        other => return Err(format!("unsupported PE machine {other:#06x}")),
    };
    let section_count = read_u16(&bytes, pe_offset + 6)?;
    let optional_size = usize::from(read_u16(&bytes, pe_offset + 20)?);
    let optional_header = pe_offset + 24;
    checked_range(&bytes, optional_header, optional_size)?;

    let (directory_offset, directory_count_offset) = match read_u16(&bytes, optional_header)? {
        0x010b => (96, 92),   // PE32
        0x020b => (112, 108), // PE32+
        other => return Err(format!("unsupported PE optional-header magic {other:#06x}")),
    };
    if read_u32(&bytes, optional_header + directory_count_offset)? == 0 {
        return Err("PE image has no data directories".to_owned());
    }
    let export_rva = read_u32(&bytes, optional_header + directory_offset)?;
    if export_rva == 0 {
        return Err("PE image has no export directory".to_owned());
    }

    let section_table = optional_header + optional_size;
    let export = rva_to_offset(&bytes, section_table, section_count, export_rva, 40)?;
    let ordinal_base = read_u32(&bytes, export + 16)?;
    let function_count = read_u32(&bytes, export + 20)?;
    let name_count = read_u32(&bytes, export + 24)?;
    if name_count > function_count {
        return Err(format!(
            "named export count {name_count} exceeds function count {function_count}"
        ));
    }

    let functions_rva = read_u32(&bytes, export + 28)?;
    let names_rva = read_u32(&bytes, export + 32)?;
    let name_ordinals_rva = read_u32(&bytes, export + 36)?;
    let names_length = usize::try_from(name_count)
        .ok()
        .and_then(|count| count.checked_mul(4))
        .ok_or_else(|| "export-name table size overflow".to_owned())?;
    let ordinals_length = usize::try_from(name_count)
        .ok()
        .and_then(|count| count.checked_mul(2))
        .ok_or_else(|| "export-ordinal table size overflow".to_owned())?;
    let functions_length = usize::try_from(function_count)
        .ok()
        .and_then(|count| count.checked_mul(4))
        .ok_or_else(|| "export-address table size overflow".to_owned())?;
    let names = rva_to_offset(
        &bytes,
        section_table,
        section_count,
        names_rva,
        names_length,
    )?;
    let ordinals = rva_to_offset(
        &bytes,
        section_table,
        section_count,
        name_ordinals_rva,
        ordinals_length,
    )?;
    let functions = rva_to_offset(
        &bytes,
        section_table,
        section_count,
        functions_rva,
        functions_length,
    )?;

    let mut named_exports = Vec::with_capacity(name_count as usize);
    for index in 0..name_count as usize {
        let name_rva = read_u32(&bytes, names + index * 4)?;
        let function_index = u32::from(read_u16(&bytes, ordinals + index * 2)?);
        if function_index >= function_count {
            return Err(format!(
                "export ordinal index {function_index} is out of range"
            ));
        }
        if read_u32(&bytes, functions + function_index as usize * 4)? == 0 {
            return Err(format!(
                "named export at index {function_index} has no address"
            ));
        }
        let ordinal = ordinal_base
            .checked_add(function_index)
            .ok_or_else(|| "export ordinal overflow".to_owned())?;
        named_exports.push((
            read_export_name(&bytes, section_table, section_count, name_rva)?,
            ordinal,
        ));
    }
    named_exports.sort_by_key(|(_, ordinal)| *ordinal);

    Ok(PeExports {
        architecture,
        function_count,
        named_exports,
    })
}

fn probe_output() -> (bool, String) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle = root.join("target/oracle");
    let output = Command::new("timeout")
        .arg("60")
        .arg(oracle.join("wine-build/wine"))
        .arg(oracle.join("probes/stubprobe.exe"))
        .arg("mf3216.dll")
        .args(NAMED_EXPORTS.iter().map(|export| export.name))
        .env("WINEPREFIX", oracle.join("prefix"))
        .env("WINEDEBUG", "-all")
        .env("WINEDLLPATH", oracle.join("wine-build/dlls"))
        .output()
        .expect("`timeout` and the Wine oracle must be runnable");
    let stdout = String::from_utf8(output.stdout).expect("probe stdout must be UTF-8");
    // Wine's Windows-side stdout writes CRLF; the rows are compared with LF.
    (output.status.success(), stdout.replace("\r\n", "\n"))
}

#[test]
fn live_wine_exports_and_stub_behavior_match_the_model() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    let oracle = root.join("target/oracle");
    let x64_dll = oracle.join("wine-build/dlls/mf3216/x86_64-windows/mf3216.dll");
    let x86_dll = oracle.join("prefix/drive_c/windows/syswow64/mf3216.dll");
    let expected_exports: Vec<(String, u32)> = NAMED_EXPORTS
        .iter()
        .map(|NamedExport { name, ordinal }| ((*name).to_owned(), u32::from(*ordinal)))
        .collect();

    let x64 = parse_pe_exports(&x64_dll)
        .unwrap_or_else(|error| panic!("inspect x86-64 oracle DLL: {error}"));
    let x86 = parse_pe_exports(&x86_dll)
        .unwrap_or_else(|error| panic!("inspect x86 oracle DLL: {error}"));
    for (image, architecture) in [(&x64, PeArchitecture::X86_64), (&x86, PeArchitecture::X86)] {
        assert_eq!(image.architecture, architecture);
        assert_eq!(image.function_count as usize, NAMED_EXPORTS.len());
        assert_eq!(image.named_exports, expected_exports);
    }

    let (ok, stdout) = probe_output();
    assert!(
        ok,
        "probe must exit 0: LoadLibrary (DllMain attach TRUE) must succeed"
    );
    assert!(
        dll_main(DLL_PROCESS_ATTACH).ret,
        "the model must accept process attach"
    );

    let oracle_rows = concat!(
        "ConvertEmfToWmf code=0x80000100 flags=0x1 n=2 module=[mf3216.dll] function=[ConvertEmfToWmf]\n",
        "Mf3216DllInitialize code=0x80000100 flags=0x1 n=2 module=[mf3216.dll] function=[Mf3216DllInitialize]\n",
    );
    assert_eq!(
        stdout, oracle_rows,
        "live Wine must reproduce a row for every named export"
    );
    let expected: String = NAMED_EXPORTS
        .iter()
        .map(|export| {
            let exception =
                export_stub_by_name(export.name).expect("every modeled named export must resolve");
            assert_eq!(
                exception.control_flow,
                StubControlFlow::RaisesExceptionForever
            );
            format!(
                "{} code=0x{:08x} flags=0x{:x} n={} module=[{}] function=[{}]\n",
                export.name,
                exception.code,
                exception.flags,
                exception.number_parameters,
                exception.module,
                exception.function
            )
        })
        .collect();
    assert_eq!(
        oracle_rows, expected,
        "recorded Wine rows must equal the modeled stub exceptions"
    );
}
