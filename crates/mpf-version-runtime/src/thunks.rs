//! Actual code exports, not PE forwarders: preserve the incoming Windows x86/x64
//! registers, stack arguments and last-error state by jumping through the IAT.

macro_rules! thunk {
    ($name:ident, $bytes:literal) => {
        #[cfg(target_arch = "x86_64")]
        core::arch::global_asm!(concat!(
            ".text\n.p2align 4\n.globl mpf_",
            stringify!($name),
            "\n",
            ".def mpf_",
            stringify!($name),
            "; .scl 2; .type 32; .endef\n",
            "mpf_",
            stringify!($name),
            ":\n",
            "jmp qword ptr [rip + __imp_",
            stringify!($name),
            "]\n",
        ));
        #[cfg(target_arch = "x86")]
        core::arch::global_asm!(concat!(
            ".text\n.p2align 4\n.globl _mpf_",
            stringify!($name),
            "@",
            stringify!($bytes),
            "\n.def _mpf_",
            stringify!($name),
            "@",
            stringify!($bytes),
            "; .scl 2; .type 32; .endef\n",
            "_mpf_",
            stringify!($name),
            "@",
            stringify!($bytes),
            ":\n",
            "jmp dword ptr [__imp__",
            stringify!($name),
            "@",
            stringify!($bytes),
            "]\n",
        ));
    };
}

// i686 stdcall argument bytes, from dlls/version/version.spec.
thunk!(GetFileVersionInfoA, 16);
thunk!(GetFileVersionInfoExA, 20);
thunk!(GetFileVersionInfoExW, 20);
thunk!(GetFileVersionInfoSizeA, 8);
thunk!(GetFileVersionInfoSizeExA, 12);
thunk!(GetFileVersionInfoSizeExW, 12);
thunk!(GetFileVersionInfoSizeW, 8);
thunk!(GetFileVersionInfoW, 16);
thunk!(VerFindFileA, 32);
thunk!(VerFindFileW, 32);
thunk!(VerQueryValueA, 16);
thunk!(VerQueryValueW, 16);
