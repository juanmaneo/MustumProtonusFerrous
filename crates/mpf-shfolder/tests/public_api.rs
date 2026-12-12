//! Public-API conformance for the shfolder port, seeded from `dlls/shfolder/shfolder.spec`
//! and the `winebuild --def` output of the pinned Wine 11.22 tree.
//!
//! Every expectation here is observable from the reference: the spec file, and the
//! `winebuild` run on it (`winebuild -b <target> --def -E shfolder.spec`).

use mpf_shfolder::{
    def_file, def_line, export_by_name, export_by_ordinal, forwarder_by_name, forwarder_by_ordinal,
    get_args_size, ArgType, Cpu, Export, EXPORTS, EXTRA_DLL_FLAGS, FILE_DESCRIPTION, IMPORT_LIB,
    MODULE_NAME, PRODUCT_VERSION, SOURCES,
};

const SPEC_SIGNATURE: [ArgType; 5] = [
    ArgType::Long,
    ArgType::Long,
    ArgType::Long,
    ArgType::Long,
    ArgType::Ptr,
];

const ALL_CPUS: [Cpu; 4] = [Cpu::I386, Cpu::X86_64, Cpu::Arm, Cpu::Arm64];

#[test]
fn export_table_lists_both_spec_lines_in_order() {
    let names: Vec<(&str, u32)> = EXPORTS.iter().map(|e| (e.name, e.ordinal)).collect();
    assert_eq!(
        names,
        [("SHGetFolderPathA", 1), ("SHGetFolderPathW", 2)],
        "shfolder.spec declares SHGetFolderPathA then SHGetFolderPathW, ordinals 1 and 2"
    );
}

#[test]
fn every_export_has_the_spec_signature() {
    for export in EXPORTS.iter() {
        assert_eq!(
            export.args, SPEC_SIGNATURE,
            "{} takes `long long long long ptr` in shfolder.spec",
            export.name
        );
    }
}

#[test]
fn every_export_forwards_to_shell32_under_its_own_name() {
    for export in EXPORTS.iter() {
        assert_eq!(
            export.forward.split_once('.'),
            Some(("shell32", export.name)),
            "{} must forward to shell32.{}",
            export.name,
            export.name
        );
    }
}

#[test]
fn export_by_name_returns_the_table_entry() {
    for export in EXPORTS.iter() {
        assert_eq!(
            export_by_name(export.name),
            Some(export),
            "lookup of {} must return its table row",
            export.name
        );
    }
}

#[test]
fn export_by_name_rejects_names_the_spec_does_not_export() {
    assert_eq!(
        export_by_name("shgetfolderpathw"),
        None,
        "names are case-sensitive"
    );
    assert_eq!(
        export_by_name("SHGetFolderPath"),
        None,
        "no bare prefix match"
    );
    assert_eq!(
        export_by_name("SHGetFolderPathEx"),
        None,
        "shell32 has it, shfolder does not"
    );
    assert_eq!(export_by_name(""), None, "the empty name is not an export");
}

#[test]
fn ordinal_and_forwarder_lookups_map_only_declared_exports() {
    for export in &EXPORTS {
        assert_eq!(export_by_ordinal(export.ordinal), Some(export));
        assert_eq!(forwarder_by_name(export.name), Some(export.forward));
        assert_eq!(forwarder_by_ordinal(export.ordinal), Some(export.forward));
    }

    assert_eq!(export_by_ordinal(0), None);
    assert_eq!(export_by_ordinal(3), None);
    assert_eq!(forwarder_by_name("shgetfolderpatha"), None);
    assert_eq!(forwarder_by_ordinal(3), None);
}

#[test]
fn spec_signature_takes_20_bytes_on_32_bit_and_40_on_64_bit() {
    assert_eq!(
        get_args_size(&SPEC_SIGNATURE, Cpu::I386),
        20,
        "i386 stdcall"
    );
    assert_eq!(get_args_size(&SPEC_SIGNATURE, Cpu::Arm), 20, "arm");
    assert_eq!(get_args_size(&SPEC_SIGNATURE, Cpu::X86_64), 40, "x86_64");
    assert_eq!(get_args_size(&SPEC_SIGNATURE, Cpu::Arm64), 40, "arm64");
}

#[test]
fn no_arguments_take_no_bytes_on_any_cpu() {
    for cpu in ALL_CPUS {
        assert_eq!(get_args_size(&[], cpu), 0, "empty signature on {cpu:?}");
    }
}

#[test]
fn pointer_size_is_4_on_32_bit_and_8_on_64_bit_targets() {
    assert_eq!(Cpu::I386.ptr_size(), 4);
    assert_eq!(Cpu::Arm.ptr_size(), 4);
    assert_eq!(Cpu::X86_64.ptr_size(), 8);
    assert_eq!(Cpu::Arm64.ptr_size(), 8);
}

#[test]
fn makefile_metadata_is_preserved() {
    assert_eq!(MODULE_NAME, "shfolder.dll");
    assert_eq!(IMPORT_LIB, "shfolder");
    assert_eq!(EXTRA_DLL_FLAGS, ["-Wb,--data-only"]);
    assert_eq!(FILE_DESCRIPTION, "Wine Shell Folder Service");
    assert_eq!(PRODUCT_VERSION, [6, 0, 2800, 1106]);

    assert_eq!(SOURCES, ["shfolder.spec"]);
}

#[test]
fn i386_def_line_carries_the_stdcall_byte_count() {
    assert_eq!(
        def_line(&EXPORTS[0], Cpu::I386),
        "  SHGetFolderPathA@20=shell32.SHGetFolderPathA @1"
    );
    assert_eq!(
        def_line(&EXPORTS[1], Cpu::I386),
        "  SHGetFolderPathW@20=shell32.SHGetFolderPathW @2"
    );
}

#[test]
fn non_i386_def_line_is_undecorated() {
    for cpu in [Cpu::X86_64, Cpu::Arm, Cpu::Arm64] {
        assert_eq!(
            def_line(&EXPORTS[0], cpu),
            "  SHGetFolderPathA=shell32.SHGetFolderPathA @1",
            "{cpu:?} export line"
        );
    }
}

#[test]
fn def_line_for_a_forward_names_the_shell32_target() {
    for export in EXPORTS.iter() {
        for cpu in ALL_CPUS {
            assert!(
                def_line(export, cpu).contains(&format!("={}", export.forward)),
                "{cpu:?} line for {} must name {}",
                export.name,
                export.forward
            );
        }
    }
}

#[test]
fn def_file_matches_winebuild_output_for_every_cpu() {
    let header = "; File generated automatically from shfolder.spec; do not edit!\n\nLIBRARY shfolder.dll\n\nEXPORTS\n";
    let decorated = "  SHGetFolderPathA@20=shell32.SHGetFolderPathA @1\n  SHGetFolderPathW@20=shell32.SHGetFolderPathW @2\n";
    let undecorated = "  SHGetFolderPathA=shell32.SHGetFolderPathA @1\n  SHGetFolderPathW=shell32.SHGetFolderPathW @2\n";

    assert_eq!(def_file(Cpu::I386), format!("{header}{decorated}"));
    for cpu in [Cpu::X86_64, Cpu::Arm, Cpu::Arm64] {
        assert_eq!(
            def_file(cpu),
            format!("{header}{undecorated}"),
            "{cpu:?} def file"
        );
    }
}

#[test]
fn def_file_has_one_export_line_per_table_row() {
    for cpu in ALL_CPUS {
        let export_lines = def_file(cpu)
            .lines()
            .skip_while(|line| *line != "EXPORTS")
            .skip(1)
            .count();
        assert_eq!(
            export_lines,
            EXPORTS.len(),
            "{cpu:?} must list every export once"
        );
    }
}

#[test]
fn a_zero_argument_export_on_i386_is_decorated_with_at_zero() {
    let zero_args = Export {
        name: "Z",
        ordinal: 1,
        args: &[],
        forward: "ntdll.Z",
    };
    assert_eq!(
        def_line(&zero_args, Cpu::I386),
        "  Z@0=ntdll.Z @1",
        "winebuild -b i686-windows on `@ stdcall Z() ntdll.Z`"
    );
}
