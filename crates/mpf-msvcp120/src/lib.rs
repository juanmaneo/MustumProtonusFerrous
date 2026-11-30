//! Source-grounded subset of Wine's `dlls/msvcp120` (`msvcp120.spec`, sources shared with
//! `dlls/msvcp90` through `PARENTSRC`).
//!
//! Ported:
//! - The 33 `_Yarn<char>` rows of `msvcp120.spec` as the `YARN_CHAR_EXPORTS` data table, with
//!   their argument list, architecture, calling convention, and implementation name.
//! - `_Yarn_char` behavior from `msvcp90/string.c`: a nullable owned buffer where `NULL` means
//!   empty. Covered entry points: `_Yarn_char_ctor`, `_Yarn_char_ctor_cstr`,
//!   `_Yarn_char_copy_ctor`, `_Yarn_char_op_assign`, `_Yarn_char_op_assign_cstr`,
//!   `_Yarn_char_c_str`, `_Yarn_char_empty`, `_Yarn_char__Tidy`, and `_Yarn_char_dtor`.
//!
//! Skipped:
//! - All other msvcp120 exports (`basic_ios`, `basic_istream`, locale, exception, and the rest),
//!   the `_Yarn<wchar_t>` family, and `@ stub` rows. They have no portable behavior ported here.
//! - Heap allocation: `operator new`/`operator delete` are replaced by an owned `Vec<u8>`.
//! - The self-assignment early-out in `_Yarn_char_op_assign_cstr` (`str != this->str`). It is a
//!   pointer-identity optimization; skipping it leaves the observable string content unchanged.
//! - The `this` pointer, `__thiscall`/`__cdecl` stack layout, and `ret64`/`norelay` details of
//!   the export rows: they are recorded in the table but not executed.

/// Target architecture of an export row in `msvcp120.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arch {
    Arm,
    I386,
    Win64,
}

/// Calling convention of an export row in `msvcp120.spec`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Convention {
    Cdecl,
    Thiscall,
}

/// One `@ cdecl`/`@ thiscall` row of `msvcp120.spec`, split at the argument list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Export {
    pub decorated: &'static str,
    pub arguments: &'static str,
    pub arch: Arch,
    pub convention: Convention,
    pub implementation: &'static str,
}

/// Every `_Yarn<char>` row of `msvcp120.spec` (33 rows: 11 per architecture).
pub const YARN_CHAR_EXPORTS: &[Export] = &[
    Export {
        decorated: "??0?$_Yarn@D@std@@QAA@ABV01@@Z",
        arguments: "ptr ptr",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_copy_ctor",
    },
    Export {
        decorated: "??0?$_Yarn@D@std@@QAE@ABV01@@Z",
        arguments: "ptr ptr",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char_copy_ctor",
    },
    Export {
        decorated: "??0?$_Yarn@D@std@@QEAA@AEBV01@@Z",
        arguments: "ptr ptr",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_copy_ctor",
    },
    Export {
        decorated: "??0?$_Yarn@D@std@@QAA@PBD@Z",
        arguments: "ptr str",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_ctor_cstr",
    },
    Export {
        decorated: "??0?$_Yarn@D@std@@QAE@PBD@Z",
        arguments: "ptr str",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char_ctor_cstr",
    },
    Export {
        decorated: "??0?$_Yarn@D@std@@QEAA@PEBD@Z",
        arguments: "ptr str",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_ctor_cstr",
    },
    Export {
        decorated: "??0?$_Yarn@D@std@@QAA@XZ",
        arguments: "ptr",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_ctor",
    },
    Export {
        decorated: "??0?$_Yarn@D@std@@QAE@XZ",
        arguments: "ptr",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char_ctor",
    },
    Export {
        decorated: "??0?$_Yarn@D@std@@QEAA@XZ",
        arguments: "ptr",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_ctor",
    },
    Export {
        decorated: "??1?$_Yarn@D@std@@QAA@XZ",
        arguments: "ptr",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_dtor",
    },
    Export {
        decorated: "??1?$_Yarn@D@std@@QAE@XZ",
        arguments: "ptr",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char_dtor",
    },
    Export {
        decorated: "??1?$_Yarn@D@std@@QEAA@XZ",
        arguments: "ptr",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_dtor",
    },
    Export {
        decorated: "??4?$_Yarn@D@std@@QAAAAV01@ABV01@@Z",
        arguments: "ptr ptr",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_op_assign",
    },
    Export {
        decorated: "??4?$_Yarn@D@std@@QAEAAV01@ABV01@@Z",
        arguments: "ptr ptr",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char_op_assign",
    },
    Export {
        decorated: "??4?$_Yarn@D@std@@QEAAAEAV01@AEBV01@@Z",
        arguments: "ptr ptr",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_op_assign",
    },
    Export {
        decorated: "??4?$_Yarn@D@std@@QAAAAV01@PBD@Z",
        arguments: "ptr str",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_op_assign_cstr",
    },
    Export {
        decorated: "??4?$_Yarn@D@std@@QAEAAV01@PBD@Z",
        arguments: "ptr str",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char_op_assign_cstr",
    },
    Export {
        decorated: "??4?$_Yarn@D@std@@QEAAAEAV01@PEBD@Z",
        arguments: "ptr str",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_op_assign_cstr",
    },
    Export {
        decorated: "?_C_str@?$_Yarn@D@std@@QBAPBDXZ",
        arguments: "ptr",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_c_str",
    },
    Export {
        decorated: "?_C_str@?$_Yarn@D@std@@QBEPBDXZ",
        arguments: "ptr",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char_c_str",
    },
    Export {
        decorated: "?_C_str@?$_Yarn@D@std@@QEBAPEBDXZ",
        arguments: "ptr",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_c_str",
    },
    Export {
        decorated: "?_Empty@?$_Yarn@D@std@@QBA_NXZ",
        arguments: "ptr",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_empty",
    },
    Export {
        decorated: "?_Empty@?$_Yarn@D@std@@QBE_NXZ",
        arguments: "ptr",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char_empty",
    },
    Export {
        decorated: "?_Empty@?$_Yarn@D@std@@QEBA_NXZ",
        arguments: "ptr",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_empty",
    },
    Export {
        decorated: "?_Tidy@?$_Yarn@D@std@@AAAXXZ",
        arguments: "ptr",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char__Tidy",
    },
    Export {
        decorated: "?_Tidy@?$_Yarn@D@std@@AAEXXZ",
        arguments: "ptr",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char__Tidy",
    },
    Export {
        decorated: "?_Tidy@?$_Yarn@D@std@@AEAAXXZ",
        arguments: "ptr",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char__Tidy",
    },
    Export {
        decorated: "?c_str@?$_Yarn@D@std@@QBAPBDXZ",
        arguments: "ptr",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_c_str",
    },
    Export {
        decorated: "?c_str@?$_Yarn@D@std@@QBEPBDXZ",
        arguments: "ptr",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char_c_str",
    },
    Export {
        decorated: "?c_str@?$_Yarn@D@std@@QEBAPEBDXZ",
        arguments: "ptr",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_c_str",
    },
    Export {
        decorated: "?empty@?$_Yarn@D@std@@QBA_NXZ",
        arguments: "ptr",
        arch: Arch::Arm,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_empty",
    },
    Export {
        decorated: "?empty@?$_Yarn@D@std@@QBE_NXZ",
        arguments: "ptr",
        arch: Arch::I386,
        convention: Convention::Thiscall,
        implementation: "_Yarn_char_empty",
    },
    Export {
        decorated: "?empty@?$_Yarn@D@std@@QEBA_NXZ",
        arguments: "ptr",
        arch: Arch::Win64,
        convention: Convention::Cdecl,
        implementation: "_Yarn_char_empty",
    },
];

/// Return the implementation name for a decorated `_Yarn<char>` export on `arch`, if the spec
/// lists one.
pub fn implementation(decorated: &str, arch: Arch) -> Option<&'static str> {
    YARN_CHAR_EXPORTS
        .iter()
        .find(|export| export.decorated == decorated && export.arch == arch)
        .map(|export| export.implementation)
}

/// Rust model of msvcp90's `_Yarn_char`: `None` is a `NULL` `str`, otherwise an owned buffer
/// holding the string bytes followed by a NUL terminator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Yarn {
    data: Option<Vec<u8>>,
}

impl Default for Yarn {
    fn default() -> Self {
        Self::new()
    }
}

impl Yarn {
    /// Model `_Yarn_char_ctor`: an empty string.
    pub fn new() -> Self {
        Self { data: None }
    }

    /// Model `_Yarn_char_ctor_cstr`: construct from a C string, or an empty one for `None`.
    pub fn from_cstr(s: Option<&[u8]>) -> Self {
        let mut yarn = Self::new();
        yarn.assign_cstr(s);
        yarn
    }

    /// Model `_Yarn_char_copy_ctor`: an independent copy of `rhs`.
    pub fn copy(rhs: &Yarn) -> Self {
        let mut yarn = Self::new();
        yarn.assign(rhs);
        yarn
    }

    /// Model `_Yarn_char_op_assign`: replace the contents with a copy of `rhs`.
    pub fn assign(&mut self, rhs: &Yarn) {
        self.assign_cstr(rhs.data.as_deref());
    }

    /// Model `_Yarn_char_op_assign_cstr`: replace the contents with the C string `s`, copying up
    /// to (not including) its first NUL. `None` leaves the string empty.
    pub fn assign_cstr(&mut self, s: Option<&[u8]>) {
        self.tidy();
        if let Some(s) = s {
            let len = s.iter().position(|&byte| byte == 0).unwrap_or(s.len());
            let mut buf = Vec::with_capacity(len + 1);
            buf.extend_from_slice(&s[..len]);
            buf.push(0);
            self.data = Some(buf);
        }
    }

    /// Model `_Yarn_char_c_str`: the NUL-terminated bytes, or a static `""` when empty.
    pub fn c_str(&self) -> &[u8] {
        self.data.as_deref().unwrap_or(b"\0")
    }

    /// Model `_Yarn_char_empty`: true when the string is `NULL`.
    pub fn empty(&self) -> bool {
        self.data.is_none()
    }

    /// Model `_Yarn_char__Tidy`: release the buffer and return to the empty state.
    fn tidy(&mut self) {
        self.data = None;
    }

    /// Model `_Yarn_char_dtor`: release the buffer.
    pub fn dtor(mut self) {
        self.tidy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_table_has_33_yarn_char_rows_with_11_per_architecture() {
        assert_eq!(YARN_CHAR_EXPORTS.len(), 33);
        for arch in [Arch::Arm, Arch::I386, Arch::Win64] {
            let count = YARN_CHAR_EXPORTS.iter().filter(|e| e.arch == arch).count();
            assert_eq!(count, 11, "{arch:?}");
        }
    }

    #[test]
    fn export_rows_name_only_the_implemented_yarn_char_functions() {
        let implemented = [
            "_Yarn_char_copy_ctor",
            "_Yarn_char_ctor_cstr",
            "_Yarn_char_ctor",
            "_Yarn_char_dtor",
            "_Yarn_char_op_assign",
            "_Yarn_char_op_assign_cstr",
            "_Yarn_char_c_str",
            "_Yarn_char_empty",
            "_Yarn_char__Tidy",
        ];
        for export in YARN_CHAR_EXPORTS {
            assert!(implemented.contains(&export.implementation), "{export:?}");
            assert!(export.decorated.contains("_Yarn@D@std@@"), "{export:?}");
            assert!(!export.decorated.contains('('), "{export:?}");
        }
    }

    #[test]
    fn implementation_lookup_matches_arch_and_decorated_name() {
        assert_eq!(
            implementation("?empty@?$_Yarn@D@std@@QEBA_NXZ", Arch::Win64),
            Some("_Yarn_char_empty")
        );
        assert_eq!(
            implementation("??1?$_Yarn@D@std@@QAE@XZ", Arch::I386),
            Some("_Yarn_char_dtor")
        );
        assert_eq!(
            implementation("??1?$_Yarn@D@std@@QAE@XZ", Arch::Win64),
            None
        );
        assert_eq!(implementation("not_an_export", Arch::Arm), None);
    }

    #[test]
    fn export_debug_and_copy_forms_are_usable() {
        let export = YARN_CHAR_EXPORTS[0];
        let copied = export;
        assert_eq!(copied, export);
        assert!(format!("{export:?}").contains("_Yarn_char_copy_ctor"));
        assert_eq!(format!("{:?}", Arch::I386), "I386");
        assert_eq!(format!("{:?}", Convention::Thiscall), "Thiscall");
    }

    #[test]
    fn new_and_from_cstr_none_are_empty_with_static_empty_string() {
        let fresh = Yarn::new();
        assert!(fresh.empty());
        assert_eq!(fresh.c_str(), b"\0");

        let from_null = Yarn::from_cstr(None);
        assert!(from_null.empty());
        assert_eq!(from_null.c_str(), b"\0");
    }

    #[test]
    fn default_is_the_empty_string() {
        assert_eq!(Yarn::default(), Yarn::new());
    }

    #[test]
    fn from_cstr_copies_bytes_and_terminates_them() {
        let yarn = Yarn::from_cstr(Some(b"abc\0"));
        assert!(!yarn.empty());
        assert_eq!(yarn.c_str(), b"abc\0");
    }

    #[test]
    fn from_cstr_stops_at_the_first_nul_like_strlen() {
        let yarn = Yarn::from_cstr(Some(b"ab\0cd"));
        assert_eq!(yarn.c_str(), b"ab\0");
    }

    #[test]
    fn from_cstr_without_a_nul_copies_the_whole_slice() {
        let yarn = Yarn::from_cstr(Some(b"xy"));
        assert_eq!(yarn.c_str(), b"xy\0");
    }

    #[test]
    fn from_empty_slice_is_non_null_and_empty_text() {
        let yarn = Yarn::from_cstr(Some(b""));
        assert!(!yarn.empty());
        assert_eq!(yarn.c_str(), b"\0");
    }

    #[test]
    fn assign_cstr_none_releases_previous_contents() {
        let mut yarn = Yarn::from_cstr(Some(b"old"));
        yarn.assign_cstr(None);
        assert!(yarn.empty());
        assert_eq!(yarn.c_str(), b"\0");
    }

    #[test]
    fn assign_cstr_replaces_previous_contents() {
        let mut yarn = Yarn::from_cstr(Some(b"old value"));
        yarn.assign_cstr(Some(b"new\0tail"));
        assert_eq!(yarn.c_str(), b"new\0");
    }

    #[test]
    fn copy_of_empty_is_empty() {
        let source = Yarn::new();
        let copied = Yarn::copy(&source);
        assert!(copied.empty());
        assert_eq!(copied, Yarn::new());
    }

    #[test]
    fn copy_of_text_is_an_equal_independent_value() {
        let source = Yarn::from_cstr(Some(b"shared"));
        let copied = Yarn::copy(&source);
        assert_eq!(copied.c_str(), b"shared\0");
        assert_eq!(copied, source);
    }

    #[test]
    fn assign_from_empty_clears_and_assign_from_text_copies() {
        let mut target = Yarn::from_cstr(Some(b"before"));
        target.assign(&Yarn::new());
        assert!(target.empty());

        let source = Yarn::from_cstr(Some(b"after"));
        target.assign(&source);
        assert_eq!(target.c_str(), b"after\0");
        assert_eq!(target, source);
    }

    #[test]
    fn empty_reflects_null_versus_allocated_state() {
        let mut yarn = Yarn::new();
        assert!(yarn.empty());
        yarn.assign_cstr(Some(b"x"));
        assert!(!yarn.empty());
        yarn.assign_cstr(None);
        assert!(yarn.empty());
    }

    #[test]
    fn dtor_consumes_the_value_and_releases_its_buffer() {
        Yarn::from_cstr(Some(b"released")).dtor();
        Yarn::new().dtor();
    }
}
