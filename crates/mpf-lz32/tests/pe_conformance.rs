//! Direct PE export-directory conformance check against the built Wine oracle DLL.
//!
//! This reads the DLL as data only; no DLL loading, export invocation, or `stubprobe` is involved.

use mpf_lz32::{export, export_by_ordinal, EXPORTS, MODULE_NAME};
use std::path::Path;

type ParseResult<T> = Result<T, String>;

#[derive(Debug)]
struct Section {
    virtual_address: u32,
    raw_size: u32,
    raw_pointer: u32,
}

#[derive(Debug)]
struct PeExport {
    ordinal: u32,
    names: Vec<String>,
    forwarder: Option<String>,
}

#[derive(Debug)]
struct PeExports {
    module: String,
    ordinal_base: u32,
    entries: Vec<PeExport>,
}

fn checked_slice(data: &[u8], offset: usize, length: usize) -> ParseResult<&[u8]> {
    let end = offset
        .checked_add(length)
        .ok_or_else(|| "PE offset overflow".to_owned())?;
    data.get(offset..end)
        .ok_or_else(|| format!("PE range {offset:#x}..{end:#x} is outside the file"))
}

fn read_u16(data: &[u8], offset: usize) -> ParseResult<u16> {
    let bytes = checked_slice(data, offset, 2)?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> ParseResult<u32> {
    let bytes = checked_slice(data, offset, 4)?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn rva_slice<'a>(
    image: &'a [u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> ParseResult<&'a [u8]> {
    if rva < size_of_headers {
        let offset = usize::try_from(rva).map_err(|_| "header RVA does not fit usize")?;
        let available = usize::try_from(size_of_headers - rva)
            .map_err(|_| "header range does not fit usize")?;
        let available = available.min(image.len().saturating_sub(offset));
        return checked_slice(image, offset, available);
    }

    for section in sections {
        let Some(delta) = rva.checked_sub(section.virtual_address) else {
            continue;
        };
        if delta >= section.raw_size {
            continue;
        }
        let offset = section
            .raw_pointer
            .checked_add(delta)
            .ok_or_else(|| "section file offset overflow".to_owned())?;
        let offset = usize::try_from(offset).map_err(|_| "section offset does not fit usize")?;
        let available = usize::try_from(section.raw_size - delta)
            .map_err(|_| "section size does not fit usize")?;
        return checked_slice(image, offset, available);
    }

    Err(format!("RVA {rva:#x} is not backed by PE file data"))
}

fn read_c_string(
    image: &[u8],
    rva: u32,
    size_of_headers: u32,
    sections: &[Section],
) -> ParseResult<String> {
    let bytes = rva_slice(image, rva, size_of_headers, sections)?;
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .ok_or_else(|| format!("unterminated PE string at RVA {rva:#x}"))?;
    String::from_utf8(bytes[..end].to_vec())
        .map_err(|_| format!("non-UTF-8 PE string at RVA {rva:#x}"))
}

fn parse_pe_exports(image: &[u8]) -> ParseResult<PeExports> {
    if checked_slice(image, 0, 2)? != b"MZ" {
        return Err("missing DOS MZ signature".to_owned());
    }
    let pe_offset = usize::try_from(read_u32(image, 0x3c)?)
        .map_err(|_| "PE header offset does not fit usize")?;
    if checked_slice(image, pe_offset, 4)? != b"PE\0\0" {
        return Err("missing PE signature".to_owned());
    }

    let coff_offset = pe_offset
        .checked_add(4)
        .ok_or_else(|| "COFF header offset overflow".to_owned())?;
    let coff = checked_slice(image, coff_offset, 20)?;
    let machine = read_u16(coff, 0)?;
    if machine != 0x8664 {
        return Err(format!("expected AMD64 PE, found machine {machine:#06x}"));
    }
    let section_count = usize::from(read_u16(coff, 2)?);
    let optional_size = usize::from(read_u16(coff, 16)?);
    let optional_offset = coff_offset
        .checked_add(20)
        .ok_or_else(|| "optional-header offset overflow".to_owned())?;
    let optional = checked_slice(image, optional_offset, optional_size)?;
    if read_u16(optional, 0)? != 0x20b {
        return Err("expected PE32+ optional header".to_owned());
    }
    if optional.len() < 120 || read_u32(optional, 108)? == 0 {
        return Err("PE32+ optional header has no export data directory".to_owned());
    }
    let export_rva = read_u32(optional, 112)?;
    let export_size = read_u32(optional, 116)?;
    if export_rva == 0 || export_size < 40 {
        return Err("missing or undersized PE export directory".to_owned());
    }
    let export_end = export_rva
        .checked_add(export_size)
        .ok_or_else(|| "export directory RVA range overflow".to_owned())?;
    let size_of_headers = read_u32(optional, 60)?;

    let section_table = optional_offset
        .checked_add(optional_size)
        .ok_or_else(|| "section-table offset overflow".to_owned())?;
    let mut sections = Vec::with_capacity(section_count);
    for index in 0..section_count {
        let entry_offset = section_table
            .checked_add(
                index
                    .checked_mul(40)
                    .ok_or_else(|| "section-table size overflow".to_owned())?,
            )
            .ok_or_else(|| "section-table offset overflow".to_owned())?;
        let section = checked_slice(image, entry_offset, 40)?;
        sections.push(Section {
            raw_size: read_u32(section, 16)?,
            virtual_address: read_u32(section, 12)?,
            raw_pointer: read_u32(section, 20)?,
        });
    }

    let directory = rva_slice(image, export_rva, size_of_headers, &sections)?;
    let directory = checked_slice(directory, 0, 40)?;
    let module_rva = read_u32(directory, 12)?;
    let ordinal_base = read_u32(directory, 16)?;
    let function_count = usize::try_from(read_u32(directory, 20)?)
        .map_err(|_| "function count does not fit usize")?;
    let name_count =
        usize::try_from(read_u32(directory, 24)?).map_err(|_| "name count does not fit usize")?;
    if name_count > function_count {
        return Err("export name count exceeds function count".to_owned());
    }
    let functions_rva = read_u32(directory, 28)?;
    let names_rva = read_u32(directory, 32)?;
    let name_ordinals_rva = read_u32(directory, 36)?;

    let function_bytes = function_count
        .checked_mul(4)
        .ok_or_else(|| "function table size overflow".to_owned())?;
    let functions = rva_slice(image, functions_rva, size_of_headers, &sections)?;
    checked_slice(functions, 0, function_bytes)?;

    let name_bytes = name_count
        .checked_mul(4)
        .ok_or_else(|| "name table size overflow".to_owned())?;
    let names = rva_slice(image, names_rva, size_of_headers, &sections)?;
    checked_slice(names, 0, name_bytes)?;
    let ordinal_bytes = name_count
        .checked_mul(2)
        .ok_or_else(|| "name ordinal table size overflow".to_owned())?;
    let name_ordinals = rva_slice(image, name_ordinals_rva, size_of_headers, &sections)?;
    checked_slice(name_ordinals, 0, ordinal_bytes)?;

    let mut names_by_index = vec![Vec::new(); function_count];
    for name_index in 0..name_count {
        let name_rva = read_u32(names, name_index * 4)?;
        let function_index = usize::from(read_u16(name_ordinals, name_index * 2)?);
        if function_index >= function_count {
            return Err(format!(
                "export name has invalid function index {function_index}"
            ));
        }
        names_by_index[function_index].push(read_c_string(
            image,
            name_rva,
            size_of_headers,
            &sections,
        )?);
    }

    let mut entries = Vec::with_capacity(function_count);
    for (index, names) in names_by_index.into_iter().enumerate() {
        let ordinal = ordinal_base
            .checked_add(u32::try_from(index).map_err(|_| "ordinal index does not fit u32")?)
            .ok_or_else(|| "export ordinal overflow".to_owned())?;
        let function_rva = read_u32(functions, index * 4)?;
        let forwarder = if function_rva >= export_rva && function_rva < export_end {
            Some(read_c_string(
                image,
                function_rva,
                size_of_headers,
                &sections,
            )?)
        } else {
            None
        };
        entries.push(PeExport {
            ordinal,
            names,
            forwarder,
        });
    }

    Ok(PeExports {
        module: read_c_string(image, module_rva, size_of_headers, &sections)?,
        ordinal_base,
        entries,
    })
}

fn oracle_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/oracle/wine-build/dlls/lz32/x86_64-windows/lz32.dll")
}

fn assert_spec_uses_implicit_ordinals(spec_path: &Path) {
    let contents = std::fs::read_to_string(spec_path)
        .unwrap_or_else(|error| panic!("could not read {}: {error}", spec_path.display()));
    let rows: Vec<_> = contents
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let fields: Vec<_> = line.split_whitespace().collect();
            assert_eq!(
                fields.first(),
                Some(&"@"),
                "expected implicit ordinal in {line}"
            );
            assert_eq!(
                fields.get(1),
                Some(&"stdcall"),
                "expected stdcall in {line}"
            );
            let declaration = fields.get(2).expect("spec row should have a declaration");
            let name = declaration
                .split_once('(')
                .expect("spec declaration should include its signature")
                .0;
            let target = fields
                .last()
                .expect("spec row should have a forward target");
            (name, *target)
        })
        .collect();

    assert_eq!(rows.len(), EXPORTS.len(), "spec export row count");
    for (row, export) in rows.iter().zip(EXPORTS) {
        assert_eq!(
            *row,
            (export.name, export.target),
            "spec row for {}",
            export.name
        );
    }
}

#[test]
fn oracle_pe_exports_match_every_spec_forwarder() {
    let path = oracle_path();
    let image = std::fs::read(&path)
        .unwrap_or_else(|error| panic!("could not read oracle DLL {}: {error}", path.display()));
    let pe = parse_pe_exports(&image).expect("oracle DLL should have a valid PE export directory");

    assert_eq!(pe.module, MODULE_NAME);
    assert_eq!(
        pe.ordinal_base, 1,
        "the PE ordinal base is explicit in the image"
    );
    assert_eq!(
        pe.entries.len(),
        EXPORTS.len(),
        "all PE export slots, including ordinal-only slots"
    );
    assert_spec_uses_implicit_ordinals(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/wine/dlls/lz32/lz32.spec"),
    );

    for (index, expected) in EXPORTS.iter().enumerate() {
        let actual = &pe.entries[index];
        let implicit_ordinal = pe
            .ordinal_base
            .checked_add(u32::try_from(index).expect("small export index"))
            .expect("PE ordinal range should not overflow");
        assert_eq!(
            u32::from(expected.ordinal),
            implicit_ordinal,
            "spec ordinal for {}",
            expected.name
        );
        assert_eq!(
            actual.ordinal,
            u32::from(expected.ordinal),
            "PE ordinal for {}",
            expected.name
        );
        assert_eq!(
            actual.names,
            [expected.name],
            "PE name for ordinal {}",
            actual.ordinal
        );
        assert_eq!(
            actual.forwarder.as_deref(),
            Some(expected.target),
            "PE forwarder for {}",
            expected.name
        );
        assert_eq!(
            export(expected.name),
            Some(*expected),
            "name lookup for {}",
            expected.name
        );
        assert_eq!(
            export_by_ordinal(expected.ordinal),
            Some(*expected),
            "ordinal lookup for {}",
            expected.name
        );
    }
}
