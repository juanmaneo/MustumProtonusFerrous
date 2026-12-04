//! Check the modeled xapofx1_3 export metadata against the Wine spec and any prebuilt oracle PE.

use super::{ExportEntry, EXPORTS};
use mpf_pe::{PeImage, DIR_EXPORT, MACHINE_AMD64};
use std::fs;
use std::path::{Path, PathBuf};

const SPEC_ROW: &str = "@ cdecl CreateFX(ptr ptr)";
const ORACLE_PE_PATHS: &[&str] = &[
    "target/oracle/wine-build/dlls/xapofx1_3/x86_64-windows/xapofx1_3.dll",
    "target/oracle/prefix/drive_c/windows/system32/xapofx1_3.dll",
    "target/oracle/prefix/drive_c/windows/syswow64/xapofx1_3.dll",
];

#[test]
fn export_metadata_matches_spec_and_available_oracle_pes() {
    let repo_root = repository_root();
    let spec_path = repo_root.join("target/wine/dlls/xapofx1_3/xapofx1_3.spec");
    let spec = fs::read_to_string(&spec_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", spec_path.display()));
    let rows = spec
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect::<Vec<_>>();
    assert_eq!(rows, [SPEC_ROW], "unexpected xapofx1_3.spec inventory");
    assert_eq!(
        EXPORTS,
        [ExportEntry {
            name: "CreateFX",
            ordinal: 1,
            calling_convention: "cdecl",
            arg_count: 2,
            forwarder: None,
        }]
    );

    let mut oracle_count = 0;
    for relative_path in ORACLE_PE_PATHS {
        let dll_path = repo_root.join(relative_path);
        let bytes = match fs::read(&dll_path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => panic!("failed to read {}: {error}", dll_path.display()),
        };
        let image = PeImage::parse(&bytes)
            .unwrap_or_else(|error| panic!("{} is not a valid PE: {error}", dll_path.display()));
        if relative_path.ends_with("x86_64-windows/xapofx1_3.dll") {
            assert_eq!(image.machine(), MACHINE_AMD64, "{}", dll_path.display());
            assert!(image.is_64bit(), "{}", dll_path.display());
        }
        assert_pe_exports(&image, &dll_path);
        oracle_count += 1;
    }

    if oracle_count == 0 {
        eprintln!("no prebuilt xapofx1_3 oracle PE found; PE comparison skipped");
    }
}

fn assert_pe_exports(image: &PeImage<'_>, dll_path: &Path) {
    let directory = image
        .directory(DIR_EXPORT)
        .unwrap_or_else(|| panic!("{} has no export directory", dll_path.display()));
    assert_ne!(directory.virtual_address, 0, "{}", dll_path.display());
    assert_ne!(directory.size, 0, "{}", dll_path.display());
    let export_directory_offset = image
        .rva_to_offset(directory.virtual_address)
        .unwrap_or_else(|| panic!("{} export directory RVA is invalid", dll_path.display()));
    let raw = image.raw_data();
    assert_eq!(
        read_u32(raw, export_directory_offset + 16),
        1,
        "{} ordinal base",
        dll_path.display()
    );
    assert_eq!(
        read_u32(raw, export_directory_offset + 20),
        EXPORTS.len() as u32,
        "{} function count",
        dll_path.display()
    );
    assert_eq!(
        read_u32(raw, export_directory_offset + 24),
        EXPORTS.len() as u32,
        "{} named-export count",
        dll_path.display()
    );

    let actual = image
        .exports()
        .unwrap_or_else(|error| panic!("{} export table is invalid: {error}", dll_path.display()))
        .into_iter()
        .map(|export| {
            (
                export.name,
                export.ordinal,
                forwarder_target(image, export.rva, directory),
            )
        })
        .collect::<Vec<_>>();
    let expected = EXPORTS
        .iter()
        .map(|export| {
            (
                export.name.to_owned(),
                export.ordinal,
                export.forwarder.map(str::to_owned),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(actual, expected, "{} export metadata", dll_path.display());
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("CARGO_MANIFEST_DIR must be <repo>/crates/mpf-xapofx1_3")
        .to_path_buf()
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    let end = offset.checked_add(4).expect("PE offset overflow");
    let bytes = bytes
        .get(offset..end)
        .expect("export directory field must be present");
    u32::from_le_bytes(bytes.try_into().expect("four-byte field"))
}

fn forwarder_target(
    image: &PeImage<'_>,
    rva: u32,
    directory: mpf_pe::DataDirectory,
) -> Option<String> {
    let end_rva = directory
        .virtual_address
        .checked_add(directory.size)
        .expect("export directory RVA range must not overflow");
    if !(directory.virtual_address..end_rva).contains(&rva) {
        return None;
    }

    let offset = image
        .rva_to_offset(rva)
        .expect("forwarder RVA must map to file data");
    let available = image
        .raw_data()
        .get(offset..)
        .expect("forwarder offset must be within the PE file");
    let directory_remaining =
        usize::try_from(end_rva - rva).expect("forwarder range must fit the host address space");
    let bounded = available.get(..directory_remaining).unwrap_or(available);
    let nul = bounded
        .iter()
        .position(|&byte| byte == 0)
        .expect("forwarder string must terminate inside the export directory");
    Some(
        std::str::from_utf8(&bounded[..nul])
            .expect("forwarder target must be UTF-8/ASCII")
            .to_owned(),
    )
}
