//! Actual code exports, not PE forwarders: preserve the incoming Windows x64
//! registers, stack arguments and last-error state by jumping through the IAT.

macro_rules! thunk {
    ($name:ident) => {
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
    };
}

thunk!(GetFileVersionInfoA);
thunk!(GetFileVersionInfoExA);
thunk!(GetFileVersionInfoExW);
thunk!(GetFileVersionInfoSizeA);
thunk!(GetFileVersionInfoSizeExA);
thunk!(GetFileVersionInfoSizeExW);
thunk!(GetFileVersionInfoSizeW);
thunk!(GetFileVersionInfoW);
thunk!(VerFindFileA);
thunk!(VerFindFileW);
thunk!(VerQueryValueA);
thunk!(VerQueryValueW);
