use crate::stdcall::{args_size, ArgType, ArgType::*, Cpu};

/// One `@ stdcall` line of `dlls/rsabase/rsabase.spec`, with its PE forwarder, ordinal and
/// flags `winebuild` gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    /// The exact name exported by the PE; it is independent of the forwarder target.
    pub name: &'static str,
    /// The exact PE forwarder string. Kept separately from `name` to model aliases without
    /// assuming the destination symbol has the same spelling as the exported name.
    pub forwarder: &'static str,
    /// The spec has no explicit ordinals, so `winebuild` numbers the lines from 1 in spec order.
    pub ordinal: u16,
    pub args: &'static [ArgType],
    /// `-private` sets `FLAG_PRIVATE`, "function is private (cannot be imported)" in `tools/winebuild/build.h`.
    pub private: bool,
}

/// The `rsabase.spec` export table, in spec order.
pub static EXPORTS: [Export; 27] = [
    Export {
        name: "CPAcquireContext",
        forwarder: "rsaenh.CPAcquireContext",
        ordinal: 1,
        args: &[Ptr, Str, Long, Ptr],
        private: false,
    },
    Export {
        name: "CPCreateHash",
        forwarder: "rsaenh.CPCreateHash",
        ordinal: 2,
        args: &[Long, Long, Ptr, Long, Ptr],
        private: false,
    },
    Export {
        name: "CPDecrypt",
        forwarder: "rsaenh.CPDecrypt",
        ordinal: 3,
        args: &[Long, Long, Long, Long, Long, Ptr, Ptr],
        private: false,
    },
    Export {
        name: "CPDeriveKey",
        forwarder: "rsaenh.CPDeriveKey",
        ordinal: 4,
        args: &[Long, Long, Long, Long, Ptr],
        private: false,
    },
    Export {
        name: "CPDestroyHash",
        forwarder: "rsaenh.CPDestroyHash",
        ordinal: 5,
        args: &[Long, Long],
        private: false,
    },
    Export {
        name: "CPDestroyKey",
        forwarder: "rsaenh.CPDestroyKey",
        ordinal: 6,
        args: &[Long, Long],
        private: false,
    },
    Export {
        name: "CPDuplicateHash",
        forwarder: "rsaenh.CPDuplicateHash",
        ordinal: 7,
        args: &[Long, Long, Ptr, Long, Ptr],
        private: false,
    },
    Export {
        name: "CPDuplicateKey",
        forwarder: "rsaenh.CPDuplicateKey",
        ordinal: 8,
        args: &[Long, Long, Ptr, Long, Ptr],
        private: false,
    },
    Export {
        name: "CPEncrypt",
        forwarder: "rsaenh.CPEncrypt",
        ordinal: 9,
        args: &[Long, Long, Long, Long, Long, Ptr, Ptr, Long],
        private: false,
    },
    Export {
        name: "CPExportKey",
        forwarder: "rsaenh.CPExportKey",
        ordinal: 10,
        args: &[Long, Long, Long, Long, Long, Ptr, Ptr],
        private: false,
    },
    Export {
        name: "CPGenKey",
        forwarder: "rsaenh.CPGenKey",
        ordinal: 11,
        args: &[Long, Long, Long, Ptr],
        private: false,
    },
    Export {
        name: "CPGenRandom",
        forwarder: "rsaenh.CPGenRandom",
        ordinal: 12,
        args: &[Long, Long, Ptr],
        private: false,
    },
    Export {
        name: "CPGetHashParam",
        forwarder: "rsaenh.CPGetHashParam",
        ordinal: 13,
        args: &[Long, Long, Long, Ptr, Ptr, Long],
        private: false,
    },
    Export {
        name: "CPGetKeyParam",
        forwarder: "rsaenh.CPGetKeyParam",
        ordinal: 14,
        args: &[Long, Long, Long, Ptr, Ptr, Long],
        private: false,
    },
    Export {
        name: "CPGetProvParam",
        forwarder: "rsaenh.CPGetProvParam",
        ordinal: 15,
        args: &[Long, Long, Ptr, Ptr, Long],
        private: false,
    },
    Export {
        name: "CPGetUserKey",
        forwarder: "rsaenh.CPGetUserKey",
        ordinal: 16,
        args: &[Long, Long, Ptr],
        private: false,
    },
    Export {
        name: "CPHashData",
        forwarder: "rsaenh.CPHashData",
        ordinal: 17,
        args: &[Long, Long, Ptr, Long, Long],
        private: false,
    },
    Export {
        name: "CPHashSessionKey",
        forwarder: "rsaenh.CPHashSessionKey",
        ordinal: 18,
        args: &[Long, Long, Long, Long],
        private: false,
    },
    Export {
        name: "CPImportKey",
        forwarder: "rsaenh.CPImportKey",
        ordinal: 19,
        args: &[Long, Ptr, Long, Long, Long, Ptr],
        private: false,
    },
    Export {
        name: "CPReleaseContext",
        forwarder: "rsaenh.CPReleaseContext",
        ordinal: 20,
        args: &[Long, Long],
        private: false,
    },
    Export {
        name: "CPSetHashParam",
        forwarder: "rsaenh.CPSetHashParam",
        ordinal: 21,
        args: &[Long, Long, Long, Ptr, Long],
        private: false,
    },
    Export {
        name: "CPSetKeyParam",
        forwarder: "rsaenh.CPSetKeyParam",
        ordinal: 22,
        args: &[Long, Long, Long, Ptr, Long],
        private: false,
    },
    Export {
        name: "CPSetProvParam",
        forwarder: "rsaenh.CPSetProvParam",
        ordinal: 23,
        args: &[Long, Long, Ptr, Long],
        private: false,
    },
    Export {
        name: "CPSignHash",
        forwarder: "rsaenh.CPSignHash",
        ordinal: 24,
        args: &[Long, Long, Long, WStr, Long, Ptr, Ptr],
        private: false,
    },
    Export {
        name: "CPVerifySignature",
        forwarder: "rsaenh.CPVerifySignature",
        ordinal: 25,
        args: &[Long, Long, Ptr, Long, Long, WStr, Long],
        private: false,
    },
    Export {
        name: "DllRegisterServer",
        forwarder: "rsaenh.DllRegisterServer",
        ordinal: 26,
        args: &[],
        private: true,
    },
    Export {
        name: "DllUnregisterServer",
        forwarder: "rsaenh.DllUnregisterServer",
        ordinal: 27,
        args: &[],
        private: true,
    },
];

/// The export named `name`, or `None` when the spec has no such line. Names are case-sensitive.
pub fn find_export(name: &str) -> Option<&'static Export> {
    EXPORTS.iter().find(|export| export.name == name)
}

/// The export with ordinal `ordinal`, or `None` when no spec entry has that ordinal.
pub fn find_export_by_ordinal(ordinal: u16) -> Option<&'static Export> {
    EXPORTS.iter().find(|export| export.ordinal == ordinal)
}

/// The exports emitted to an import library: every line except the `-private` ones.
///
/// `-private` does not remove an entry from the DLL's PE export table; both private entries are
/// still exported and forwarded at run time.
pub fn importable() -> impl Iterator<Item = &'static Export> {
    EXPORTS.iter().filter(|export| !export.private)
}

/// The `EXPORTS` line `winebuild --def` writes for `export`, from `output_def_file` in `tools/winebuild/spec32.c`.
/// The `@N` argument-size suffix is only written for i386 targets.
pub fn def_line(export: &Export, cpu: Cpu) -> String {
    let decoration = if cpu == Cpu::I386 {
        format!("@{}", args_size(export.args, cpu))
    } else {
        String::new()
    };
    let private = if export.private { " PRIVATE" } else { "" };
    format!(
        "  {}{}={} @{}{}",
        export.name, decoration, export.forwarder, export.ordinal, private
    )
}
