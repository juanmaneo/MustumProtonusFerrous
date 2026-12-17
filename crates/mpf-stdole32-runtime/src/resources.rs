// SPDX-License-Identifier: LGPL-2.1-or-later
// Registration serialization derived from Wine tools/widl/register.c:
// Copyright 2010 Alexandre Julliard
// Version definitions derived from Wine include/{common.ver,ntverp.h.in}:
// Copyright 2026 Alexandre Julliard
// Reference commit: 9f8c4ae4d35c7ff4153267aba9618c026f5f5583.
//
// This library is free software; you can redistribute it and/or modify it under
// the terms of the GNU Lesser General Public License as published by the Free
// Software Foundation; either version 2.1 of the License, or any later version.
// This library is distributed without any warranty; without even the implied
// warranty of merchantability or fitness for a particular purpose. See the GNU
// Lesser General Public License for more details.

//! Source-derived resources for the two PE wrappers around [`crate::typelib`].
//!
//! `dlls/stdole32.tlb/Makefile.in` selects `--oldtlb --win32` on **both** wrapper
//! architectures. `tools/widl/write_sltg.c::save_all_changes` emits TYPELIB #1,
//! then `register.c::output_typelib_regscript` emits WINE_REGISTRY. Its resource
//! name is the uppercased build-relative `_t.res` path, not a module identifier.
//! Neither the typelib nor the script changes to win64 in the x64 wrapper.
//!
//! The version model follows generated `version.ver`: `tools/makedep.c` supplies
//! the module/description, `include/common.ver` supplies the ordered blocks,
//! `include/ntverp.h.in` supplies the defaults, and `configure.ac`/`VERSION` supply Wine
//! 11.22. `tools/wrc/genres.c` writes binary (`wType = 0`) **container** blocks,
//! UTF-16 string values (`wType = 1`), and DWORD alignment between children.
//! No installed PE, opaque resource blob, external tool, or filesystem access is
//! used by these generators. The fixed IDL registration model is checked against
//! the retained IDL in the host tests, like the SLTG generator's model.
//!
//! `.res` metadata deliberately follows the producers: WIDL memory flags are 0;
//! WRC VERSIONINFO flags are MOVEABLE | PURE (0x0030), not the string-resource
//! default 0x1030. DataVersion, Version, Characteristics, and leaf language are
//! all zero. The internal version translation remains US English/Unicode
//! (0409/04b0); it does not change the neutral PE leaf language. PE codepage,
//! directory timestamps/versions and layout are linker metadata, not `.res`
//! fields, and are outside this module's contract.

/// A resource type or name. Named entries precede ordinals in the PE directory.
/// The fixed wrapper uses uppercase ASCII names, so derived string order is PE order.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResName {
    Name(String),
    Id(u16),
}

/// One PE resource leaf, independent of its eventual directory/data offsets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Resource {
    pub kind: ResName,
    pub name: ResName,
    pub language: u16,
    pub data: Vec<u8>,
}

const RT_VERSION: u16 = 16;
const MODULE: &str = "stdole32.tlb";
const FILE_DESCRIPTION: &str = "Wine stdole32";
const FILE_VERSION: [u16; 4] = [10, 0, 19045, 5796];
const PRODUCT_NAME: &str = "Wine 11.22";
const COPYRIGHT: &str =
    "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)";

// std_ole_v1.idl library attributes; no [id], [lcid], [object], or coclasses.
const LIBRARY_UUID: &str = "00020430-0000-0000-C000-000000000046";
const LIBRARY_VERSION: [u16; 2] = [1, 0];
const LIBRARY_DESCRIPTION: &str = "OLE Automation";
const LIBRARY_RESTRICTED: bool = true;

fn registry_script() -> Vec<u8> {
    // put_str() indents four spaces and excludes its formatting NUL from the
    // resource size. ODL alone does not populate reg_ifaces (is_object is false).
    format!(
        concat!(
            "HKCR\n",
            "{{\n",
            "    NoRemove Typelib\n",
            "    {{\n",
            "        NoRemove '{{{uuid}}}'\n",
            "        {{\n",
            "            '{major}.{minor}' = s '{description}'\n",
            "            {{\n",
            "                '0' {{ win32 = s '%MODULE%' }}\n",
            "                FLAGS = s '{flags}'\n",
            "            }}\n",
            "        }}\n",
            "    }}\n",
            "    NoRemove Interface\n",
            "    {{\n",
            "    }}\n",
            "    NoRemove CLSID\n",
            "    {{\n",
            "    }}\n",
            "}}\n",
        ),
        uuid = LIBRARY_UUID,
        major = LIBRARY_VERSION[0],
        minor = LIBRARY_VERSION[1],
        description = LIBRARY_DESCRIPTION,
        flags = u32::from(LIBRARY_RESTRICTED),
    )
    .into_bytes()
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect()
}

fn align4(bytes: &mut Vec<u8>) {
    bytes.resize((bytes.len() + 3) & !3, 0);
}

fn version_block(
    key: &str,
    kind: u16,
    value: &[u8],
    children: &[Vec<u8>],
) -> Result<Vec<u8>, String> {
    let value_length = u16::try_from(value.len() / if kind == 1 { 2 } else { 1 })
        .map_err(|_| format!("version value {key:?} exceeds u16 length"))?;
    let mut out = vec![0; 2];
    out.extend_from_slice(&value_length.to_le_bytes());
    out.extend_from_slice(&kind.to_le_bytes());
    out.extend(wide(key));
    align4(&mut out);
    out.extend_from_slice(value);
    for child in children {
        align4(&mut out);
        out.extend_from_slice(child);
        // WRC excludes this padding from a value's length, but includes it in
        // the enclosing container's length (versionblock2res).
        align4(&mut out);
    }
    let length = u16::try_from(out.len())
        .map_err(|_| format!("version block {key:?} exceeds u16 length"))?;
    out[..2].copy_from_slice(&length.to_le_bytes());
    Ok(out)
}

fn version_info() -> Result<Vec<u8>, String> {
    let [major, minor, build, revision] = FILE_VERSION;
    let version = format!("{major}.{minor}.{build}.{revision}");
    let strings = [
        ("CompanyName", "Microsoft Corporation"),
        ("FileDescription", FILE_DESCRIPTION),
        ("FileVersion", version.as_str()),
        ("InternalName", MODULE),
        ("LegalCopyright", COPYRIGHT),
        ("OriginalFilename", MODULE),
        ("ProductName", PRODUCT_NAME),
        ("ProductVersion", version.as_str()),
    ]
    .into_iter()
    .map(|(key, value)| version_block(key, 1, &wide(value), &[]))
    .collect::<Result<Vec<_>, _>>()?;
    let table = version_block("040904B0", 0, &[], &strings)?;
    let strings = version_block("StringFileInfo", 0, &[], &[table])?;
    let translation = version_block("Translation", 0, &[0x09, 0x04, 0xb0, 0x04], &[])?;
    let vars = version_block("VarFileInfo", 0, &[], &[translation])?;
    let ms = (u32::from(major) << 16) | u32::from(minor);
    let ls = (u32::from(build) << 16) | u32::from(revision);
    let fixed: Vec<u8> = [
        0xfeef_04bd_u32, // VS_FFI_SIGNATURE
        0x0001_0000,     // VS_FFI_STRUCVERSION
        ms,
        ls,
        ms,
        ls,
        0x3f,        // VS_FFI_FILEFLAGSMASK
        0,           // VER_FILEFLAGS
        0x0004_0004, // VOS_NT_WINDOWS32
        2,           // VFT_DLL (also for this data-only .tlb module)
        0,           // VFT2_UNKNOWN
        0,           // FileDateMS
        0,           // FileDateLS
    ]
    .into_iter()
    .flat_map(u32::to_le_bytes)
    .collect();
    version_block("VS_VERSION_INFO", 0, &fixed, &[strings, vars])
}

/// Generate all three leaves in PE order: named TYPELIB, named WINE_REGISTRY,
/// then ordinal RT_VERSION. All leaves have name #1 (except the registry build
/// path) and neutral language 0. `is_x86` selects I386 rather than X86_64.
pub fn resources(is_x86: bool) -> Result<Vec<Resource>, String> {
    let arch = if is_x86 { "I386" } else { "X86_64" };
    let mut out = vec![
        Resource {
            kind: ResName::Name("TYPELIB".into()),
            name: ResName::Id(1),
            language: 0,
            data: crate::typelib(),
        },
        Resource {
            kind: ResName::Name("WINE_REGISTRY".into()),
            name: ResName::Name(format!("DLLS/STDOLE32.TLB/{arch}-WINDOWS/STD_OLE_V1_T.RES")),
            language: 0,
            data: registry_script(),
        },
        Resource {
            kind: ResName::Id(RT_VERSION),
            name: ResName::Id(1),
            language: 0,
            data: version_info()?,
        },
    ];
    out.sort_by(|a, b| (&a.kind, &a.name, a.language).cmp(&(&b.kind, &b.name, b.language)));
    Ok(out)
}

fn put_res_name(out: &mut Vec<u8>, name: &ResName) -> Result<(), String> {
    match name {
        ResName::Id(id) => {
            out.extend_from_slice(&0xffff_u16.to_le_bytes());
            out.extend_from_slice(&id.to_le_bytes());
        }
        ResName::Name(text) => {
            if text.contains('\0') || text.starts_with('\u{ffff}') {
                return Err(format!("ambiguous .res name {text:?}"));
            }
            out.extend(wide(text));
        }
    }
    Ok(())
}

fn res_entry(out: &mut Vec<u8>, resource: &Resource, memory_flags: u16) -> Result<(), String> {
    let size = u32::try_from(resource.data.len()).map_err(|_| ".res data exceeds u32 length")?;
    let mut header = vec![0; 8];
    put_res_name(&mut header, &resource.kind)?;
    put_res_name(&mut header, &resource.name)?;
    align4(&mut header);
    header.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    header.extend_from_slice(&memory_flags.to_le_bytes());
    header.extend_from_slice(&resource.language.to_le_bytes());
    header.extend_from_slice(&0u32.to_le_bytes()); // Version
    header.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    let header_size = u32::try_from(header.len()).map_err(|_| ".res header exceeds u32 length")?;
    header[..4].copy_from_slice(&size.to_le_bytes());
    header[4..8].copy_from_slice(&header_size.to_le_bytes());
    out.extend(header);
    out.extend_from_slice(&resource.data);
    align4(out);
    Ok(())
}

/// Encode a Win32 `.res` file with the standard 32-byte null header and the
/// three leaves in [`resources`] order. Types and names can both be UTF-16
/// strings or ordinals. Payload sizes exclude their DWORD alignment padding.
pub fn res_file(is_x86: bool) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    res_entry(
        &mut out,
        &Resource {
            kind: ResName::Id(0),
            name: ResName::Id(0),
            language: 0,
            data: Vec::new(),
        },
        0,
    )?;
    for resource in resources(is_x86)? {
        let flags = if resource.kind == ResName::Id(RT_VERSION) {
            0x0030
        } else {
            0
        };
        res_entry(&mut out, &resource, flags)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(bytes: &[u8], at: usize) -> u16 {
        u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
    }

    fn dword(bytes: &[u8], at: usize) -> u32 {
        u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
    }

    fn read_wide(bytes: &[u8], at: &mut usize) -> String {
        let mut units = Vec::new();
        loop {
            let unit = word(bytes, *at);
            *at += 2;
            if unit == 0 {
                return String::from_utf16(&units).unwrap();
            }
            units.push(unit);
        }
    }

    fn skip_padding(bytes: &[u8], at: &mut usize) {
        while *at & 3 != 0 {
            assert_eq!(bytes[*at], 0, "nonzero alignment at {at:#x}");
            *at += 1;
        }
    }

    #[derive(Debug)]
    struct Block<'a> {
        key: String,
        kind: u16,
        length: usize,
        value: &'a [u8],
        children: Vec<Block<'a>>,
    }

    fn read_block(bytes: &[u8], start: usize, limit: usize) -> Block<'_> {
        assert_eq!(start % 4, 0);
        let length = usize::from(word(bytes, start));
        let end = start + length;
        assert!(length >= 8 && end <= limit);
        let kind = word(bytes, start + 4);
        assert!(kind <= 1);
        let value_size = usize::from(word(bytes, start + 2)) * if kind == 1 { 2 } else { 1 };
        let mut at = start + 6;
        let key = read_wide(bytes, &mut at);
        skip_padding(bytes, &mut at);
        let value = &bytes[at..at + value_size];
        at += value_size;
        assert!(at <= end);
        let mut children = Vec::new();
        while at < end {
            skip_padding(bytes, &mut at);
            if at == end {
                break;
            }
            let child = read_block(bytes, at, end);
            at += child.length;
            children.push(child);
        }
        assert_eq!(at, end);
        Block {
            key,
            kind,
            length,
            value,
            children,
        }
    }

    fn assert_container(block: &Block<'_>, key: &str, length: usize, children: usize) {
        assert_eq!(block.key, key);
        assert_eq!(block.kind, 0, "Wine WRC uses binary containers");
        assert_eq!(block.length, length);
        assert!(block.value.is_empty());
        assert_eq!(block.children.len(), children);
    }

    #[test]
    fn registration_model_matches_the_retained_pinned_idl() {
        assert_eq!(
            crate::WINE_COMMIT,
            "9f8c4ae4d35c7ff4153267aba9618c026f5f5583"
        );
        let idl = crate::IDL_SOURCE;
        let attrs = idl.split_once("library stdole").unwrap().0;
        assert!(attrs.contains("#pragma makedep regtypelib"));
        assert!(attrs.contains(&format!("uuid({LIBRARY_UUID})")));
        assert!(attrs.contains(&format!(
            "version({}.{})",
            LIBRARY_VERSION[0], LIBRARY_VERSION[1]
        )));
        assert!(attrs.contains(&format!("helpstring(\"{LIBRARY_DESCRIPTION}\")")));
        assert!(attrs.lines().any(|line| line.trim() == "restricted,"));
        assert!(!attrs.contains("lcid("));
        assert!(!attrs.lines().any(|line| line.trim().starts_with("id(")));
        assert!(!idl.contains("coclass "));
        assert!(!idl.lines().any(|line| line.trim().starts_with("object")));
    }

    #[test]
    fn both_architectures_have_exactly_three_sorted_neutral_leaves() {
        for is_x86 in [true, false] {
            let leaves = resources(is_x86).unwrap();
            assert_eq!(leaves.len(), 3);
            assert_eq!(leaves[0].kind, ResName::Name("TYPELIB".into()));
            assert_eq!(leaves[0].name, ResName::Id(1));
            assert_eq!(leaves[0].data.len(), 4078);
            assert_eq!(&leaves[0].data[..4], b"SLTG");
            assert_eq!(leaves[0].data, crate::typelib());
            assert_eq!(leaves[1].kind, ResName::Name("WINE_REGISTRY".into()));
            let arch = if is_x86 { "I386" } else { "X86_64" };
            assert_eq!(
                leaves[1].name,
                ResName::Name(format!("DLLS/STDOLE32.TLB/{arch}-WINDOWS/STD_OLE_V1_T.RES"))
            );
            assert_eq!(leaves[1].data.len(), 328);
            assert_eq!(leaves[2].kind, ResName::Id(16));
            assert_eq!(leaves[2].name, ResName::Id(1));
            assert_eq!(leaves[2].data.len(), 900);
            assert!(leaves.iter().all(|r| r.language == 0));
            assert!(leaves
                .windows(2)
                .all(|r| (&r[0].kind, &r[0].name, r[0].language)
                    < (&r[1].kind, &r[1].name, r[1].language)));
        }
    }

    #[test]
    fn only_the_registry_resource_name_changes_with_architecture() {
        let x86 = resources(true).unwrap();
        let x64 = resources(false).unwrap();
        for (a, b) in x86.iter().zip(&x64) {
            assert_eq!(a.kind, b.kind);
            assert_eq!(a.language, b.language);
            assert_eq!(a.data, b.data);
        }
        assert_eq!(x86[0], x64[0]);
        assert_eq!(x86[2], x64[2]);
        assert_ne!(x86[1].name, x64[1].name);
        assert_eq!(x86, resources(true).unwrap());
        assert_eq!(x64, resources(false).unwrap());
    }

    #[test]
    fn registry_script_follows_widl_whitespace_flags_and_win32_platform() {
        let script = String::from_utf8(registry_script()).unwrap();
        let expected = [
            (0, "HKCR"),
            (0, "{"),
            (1, "NoRemove Typelib"),
            (1, "{"),
            (2, "NoRemove '{00020430-0000-0000-C000-000000000046}'"),
            (2, "{"),
            (3, "'1.0' = s 'OLE Automation'"),
            (3, "{"),
            (4, "'0' { win32 = s '%MODULE%' }"),
            (4, "FLAGS = s '1'"),
            (3, "}"),
            (2, "}"),
            (1, "}"),
            (1, "NoRemove Interface"),
            (1, "{"),
            (1, "}"),
            (1, "NoRemove CLSID"),
            (1, "{"),
            (1, "}"),
            (0, "}"),
        ]
        .into_iter()
        .map(|(indent, line)| format!("{}{line}\n", "    ".repeat(indent)))
        .collect::<String>();
        assert_eq!(script, expected);
        assert_eq!(script.len(), 328);
        assert!(script.ends_with("}\n"));
        assert!(!script.contains(['\0', '\r']));
        assert!(!script.contains("win64"));
        assert!(!script.contains("ProxyStubClsid"));
    }

    #[test]
    fn version_has_all_source_ordered_strings_and_wrc_block_lengths() {
        let bytes = version_info().unwrap();
        let root = read_block(&bytes, 0, bytes.len());
        assert_eq!(root.key, "VS_VERSION_INFO");
        assert_eq!(root.kind, 0);
        assert_eq!(root.length, 900);
        assert_eq!(root.value.len(), 52);
        assert_eq!(root.children.len(), 2);
        let strings = &root.children[0];
        assert_container(strings, "StringFileInfo", 740, 1);
        let table = &strings.children[0];
        assert_container(table, "040904B0", 704, 8);
        let expected = [
            ("CompanyName", "Microsoft Corporation", 76),
            ("FileDescription", "Wine stdole32", 68),
            ("FileVersion", "10.0.19045.5796", 64),
            ("InternalName", "stdole32.tlb", 58),
            ("LegalCopyright", "Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)", 220),
            ("OriginalFilename", "stdole32.tlb", 66),
            ("ProductName", "Wine 11.22", 54),
            ("ProductVersion", "10.0.19045.5796", 68),
        ];
        for (block, (key, value, length)) in table.children.iter().zip(expected) {
            assert_eq!(block.key, key);
            assert_eq!(block.kind, 1);
            assert_eq!(block.length, length);
            assert!(block.children.is_empty());
            let mut at = 0;
            assert_eq!(read_wide(block.value, &mut at), value);
            assert_eq!(
                at,
                block.value.len(),
                "string length includes exactly one NUL"
            );
        }
        let vars = &root.children[1];
        assert_container(vars, "VarFileInfo", 68, 1);
        let translation = &vars.children[0];
        assert_eq!(translation.key, "Translation");
        assert_eq!(translation.kind, 0);
        assert_eq!(translation.length, 36);
        assert_eq!(translation.value, [0x09, 0x04, 0xb0, 0x04]);
        assert!(translation.children.is_empty());
    }

    #[test]
    fn fixed_version_has_default_nt_dll_fields_and_no_dates_or_flags() {
        let bytes = version_info().unwrap();
        let root = read_block(&bytes, 0, bytes.len());
        let fixed: Vec<u32> = root
            .value
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect();
        assert_eq!(
            fixed,
            [
                0xfeef04bd, 0x10000, 0x000a0000, 0x4a6516a4, 0x000a0000, 0x4a6516a4, 0x3f, 0,
                0x40004, 2, 0, 0, 0,
            ]
        );
    }

    #[derive(Debug)]
    struct ResRecord {
        resource: Resource,
        header_size: usize,
        memory_flags: u16,
    }

    fn read_res_name(bytes: &[u8], at: &mut usize) -> ResName {
        if word(bytes, *at) == 0xffff {
            let id = word(bytes, *at + 2);
            *at += 4;
            ResName::Id(id)
        } else {
            ResName::Name(read_wide(bytes, at))
        }
    }

    fn read_res(bytes: &[u8]) -> Vec<ResRecord> {
        let mut at = 0;
        let mut records = Vec::new();
        while at < bytes.len() {
            assert_eq!(at % 4, 0);
            let start = at;
            let size = dword(bytes, at) as usize;
            let header_size = dword(bytes, at + 4) as usize;
            assert_eq!(header_size % 4, 0);
            at += 8;
            let kind = read_res_name(bytes, &mut at);
            let name = read_res_name(bytes, &mut at);
            skip_padding(bytes, &mut at);
            assert_eq!(dword(bytes, at), 0, "DataVersion");
            let memory_flags = word(bytes, at + 4);
            let language = word(bytes, at + 6);
            assert_eq!(dword(bytes, at + 8), 0, "Version");
            assert_eq!(dword(bytes, at + 12), 0, "Characteristics");
            at += 16;
            assert_eq!(at, start + header_size);
            let data = bytes[at..at + size].to_vec();
            at += size;
            skip_padding(bytes, &mut at);
            records.push(ResRecord {
                resource: Resource {
                    kind,
                    name,
                    language,
                    data,
                },
                header_size,
                memory_flags,
            });
        }
        assert_eq!(at, bytes.len());
        records
    }

    #[test]
    fn res_files_round_trip_every_leaf_and_producer_specific_metadata() {
        for is_x86 in [true, false] {
            let bytes = res_file(is_x86).unwrap();
            assert_eq!(bytes, res_file(is_x86).unwrap());
            let records = read_res(&bytes);
            assert_eq!(records.len(), 4);
            assert_eq!(records[0].header_size, 32);
            assert_eq!(records[0].memory_flags, 0);
            assert_eq!(
                records[0].resource,
                Resource {
                    kind: ResName::Id(0),
                    name: ResName::Id(0),
                    language: 0,
                    data: vec![],
                }
            );
            assert_eq!(
                &bytes[..32],
                &[
                    0, 0, 0, 0, 32, 0, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0,
                    0, 0, 0, 0, 0, 0, 0, 0, 0,
                ]
            );
            for (record, expected) in records[1..].iter().zip(resources(is_x86).unwrap()) {
                assert_eq!(record.resource, expected);
            }
            assert_eq!(records[1].header_size, 44);
            assert_eq!(records[1].memory_flags, 0);
            assert_eq!(records[2].header_size, if is_x86 { 148 } else { 152 });
            assert_eq!(records[2].memory_flags, 0);
            assert_eq!(bytes.len(), if is_x86 { 5564 } else { 5568 });
            assert_eq!(records[3].header_size, 32);
            assert_eq!(records[3].memory_flags, 0x30);
        }
    }

    #[test]
    fn res_encoder_supports_named_types_and_names_and_utf16_surrogate_pairs() {
        for kind in [ResName::Name("Type😀".into()), ResName::Id(0xffff)] {
            for name in [ResName::Name("Nameé😀".into()), ResName::Id(0xffff)] {
                let resource = Resource {
                    kind: kind.clone(),
                    name,
                    language: 0x409,
                    data: vec![1, 2, 3],
                };
                let mut bytes = Vec::new();
                res_entry(&mut bytes, &resource, 0x1234).unwrap();
                let decoded = read_res(&bytes);
                assert_eq!(decoded.len(), 1);
                assert_eq!(decoded[0].resource, resource);
                assert_eq!(decoded[0].memory_flags, 0x1234);
                assert_eq!(bytes.len() % 4, 0);
                assert_eq!(bytes.last(), Some(&0));
            }
        }
    }

    #[test]
    fn res_encoder_rejects_names_that_would_silently_change_identity() {
        for bad in ["TYPE\0LIB", "\u{ffff}name"] {
            for bad_type in [true, false] {
                let mut resource = Resource {
                    kind: ResName::Id(1),
                    name: ResName::Id(1),
                    language: 0,
                    data: vec![],
                };
                if bad_type {
                    resource.kind = ResName::Name(bad.into());
                } else {
                    resource.name = ResName::Name(bad.into());
                }
                let mut out = vec![0xaa];
                assert!(res_entry(&mut out, &resource, 0)
                    .unwrap_err()
                    .contains("ambiguous .res name"));
                assert_eq!(out, [0xaa], "failed entry must not partially append");
            }
        }
    }

    #[test]
    fn version_lengths_are_checked_instead_of_truncated() {
        assert!(version_block("large", 0, &vec![0; 65536], &[])
            .unwrap_err()
            .contains("version value"));
        assert!(version_block("large", 1, &vec![0; 65536], &[])
            .unwrap_err()
            .contains("version block"));
        let child = version_block("small", 0, &[], &[]).unwrap();
        assert!(version_block("large", 0, &[], &vec![child; 4096])
            .unwrap_err()
            .contains("version block"));
    }
}
