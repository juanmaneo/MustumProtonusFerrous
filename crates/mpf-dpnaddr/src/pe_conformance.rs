//! Conformance of the modeled `dpnaddr` forward with the Wine spec and built x86-64 PE.

use super::{forward_for, forward_for_ordinal, FORWARDS};
use mpf_pe::{PeImage, DIR_EXPORT, MACHINE_AMD64};
use std::fs;
use std::path::{Path, PathBuf};

const SPEC_ROW: &str = "@ stdcall DirectPlay8AddressCreate(ptr ptr ptr) dpnet.DirectPlay8Create";

#[test]
fn inventory_matches_the_wine_spec_and_oracle_pe() {
    let repo_root = repository_root();
    let spec_path = repo_root.join("target/wine/dlls/dpnaddr/dpnaddr.spec");
    let spec = fs::read_to_string(&spec_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", spec_path.display()));
    let rows = spec
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>();
    assert_eq!(rows, [SPEC_ROW], "unexpected dpnaddr.spec inventory");
    assert_eq!(FORWARDS.len(), 1);

    let dll_path =
        repo_root.join("target/oracle/wine-build/dlls/dpnaddr/x86_64-windows/dpnaddr.dll");
    let bytes = fs::read(&dll_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", dll_path.display()));
    let image = PeImage::parse(&bytes).expect("oracle dpnaddr.dll must parse as a PE image");
    assert_eq!(image.machine(), MACHINE_AMD64);
    assert!(image.is_64bit());

    let directory = image
        .directory(DIR_EXPORT)
        .expect("oracle PE must have an export directory");
    assert_ne!(directory.virtual_address, 0);
    assert_ne!(directory.size, 0);
    let export_directory_offset = image
        .rva_to_offset(directory.virtual_address)
        .expect("export directory RVA must map to file data");
    let raw = image.raw_data();
    assert_eq!(
        read_u32(raw, export_directory_offset + 20),
        FORWARDS.len() as u32,
        "oracle PE function count"
    );
    assert_eq!(
        read_u32(raw, export_directory_offset + 24),
        FORWARDS.len() as u32,
        "oracle PE named-export count"
    );

    let actual = image
        .exports()
        .expect("oracle PE export table must parse")
        .into_iter()
        .map(|export| {
            let target = forwarder_target(&image, export.rva, directory);
            (export.name, export.ordinal, target)
        })
        .collect::<Vec<_>>();
    let expected = FORWARDS
        .iter()
        .map(|forward| {
            (
                forward.name.to_owned(),
                forward.ordinal,
                format!("{}.{}", forward.target_dll, forward.target_name),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        actual, expected,
        "crate forward inventory differs from oracle PE"
    );

    for forward in FORWARDS {
        assert_eq!(forward_for(forward.name), Some(forward));
        assert_eq!(forward_for_ordinal(forward.ordinal), Some(forward));
    }
}

fn repository_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("CARGO_MANIFEST_DIR must be <repo>/crates/mpf-dpnaddr")
        .to_path_buf()
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    let end = offset.checked_add(4).expect("PE offset overflow");
    let bytes = bytes
        .get(offset..end)
        .expect("export directory field must be present");
    u32::from_le_bytes(bytes.try_into().expect("four-byte field"))
}

fn forwarder_target(image: &PeImage<'_>, rva: u32, directory: mpf_pe::DataDirectory) -> String {
    let end_rva = directory
        .virtual_address
        .checked_add(directory.size)
        .expect("export directory RVA range must not overflow");
    assert!(
        (directory.virtual_address..end_rva).contains(&rva),
        "export RVA {rva:#x} is not a forwarder RVA"
    );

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
    std::str::from_utf8(&bounded[..nul])
        .expect("forwarder target must be UTF-8/ASCII")
        .to_owned()
}
