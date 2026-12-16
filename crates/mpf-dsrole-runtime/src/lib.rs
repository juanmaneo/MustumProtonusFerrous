//! Native x86/x64 implementation of Wine 11.22 dsrole.dll at commit
//! 9f8c4ae4d35c7ff4153267aba9618c026f5f5583. Diagnostics use Wine ntdll's
//! lazily resolved helpers; native Windows falls back to disabled diagnostics.
//!
//! These functions are in assembly so invalid pointers and native exceptions can
//! unwind through the DLL without Rust's panic-abort landing pads. In particular,
//! the LSA query's output slot is intentionally uninitialized and its status is
//! intentionally ignored, just as in Wine. Do not turn these into checked APIs.

#![cfg_attr(all(windows, not(test)), no_std)]
#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(all(windows, not(test), any(target_arch = "x86", target_arch = "x86_64")))]
mod debug;

#[cfg(all(windows, not(test), target_arch = "x86_64"))]
core::arch::global_asm!(include_str!("debug_x86_64.S"));
#[cfg(all(windows, not(test), target_arch = "x86"))]
core::arch::global_asm!(include_str!("debug_x86.S"));

#[cfg(all(windows, not(any(target_arch = "x86", target_arch = "x86_64"))))]
compile_error!("mpf-dsrole-runtime supports Windows x86 and x86_64 only");

// The layouts come from Wine's dsrole.h and ntsecapi.h. ObjectAttributes is
// 48/24 bytes and Basic is 48/36 bytes on x64/x86 respectively.
#[cfg(all(windows, not(test), target_arch = "x86_64"))]
core::arch::global_asm!(
    r#"
    .text
    .globl mpf_DsRoleFreeMemory
    .def mpf_DsRoleFreeMemory; .scl 2; .type 32; .endef
    .seh_proc mpf_DsRoleFreeMemory
mpf_DsRoleFreeMemory:
    push rbx
    .seh_pushreg rbx
    sub rsp, 0x20
    .seh_stackalloc 0x20
    .seh_endprologue
    mov rbx, rcx
    call mpf_dsrole_debug_free
    mov r8, rbx
    xor edx, edx
    mov rax, gs:[0x30]
    mov rax, [rax + 0x60]
    mov rcx, [rax + 0x30]
    add rsp, 0x20
    pop rbx
    jmp qword ptr [rip + __imp_HeapFree]
    .seh_endproc

    .globl mpf_DsRoleGetPrimaryDomainInformation
    .def mpf_DsRoleGetPrimaryDomainInformation; .scl 2; .type 32; .endef
    .seh_proc mpf_DsRoleGetPrimaryDomainInformation
mpf_DsRoleGetPrimaryDomainInformation:
    push rbx
    .seh_pushreg rbx
    sub rsp, 0x80
    .seh_stackalloc 0x80
    .seh_endprologue
    mov rbx, r8
    mov [rsp + 0x70], edx
    call mpf_dsrole_debug_get_info
    mov edx, [rsp + 0x70]
    test rbx, rbx
    jz 8f
    lea eax, [rdx - 1]
    cmp eax, 2
    ja 8f
    mov qword ptr [rbx], 0
    cmp edx, 1
    jne 7f

    // 48-byte, entirely zeroed LSA_OBJECT_ATTRIBUTES at rsp+0x40.
    pxor xmm0, xmm0
    movdqu [rsp + 0x40], xmm0
    movdqu [rsp + 0x50], xmm0
    movdqu [rsp + 0x60], xmm0
    xor ecx, ecx
    lea rdx, [rsp + 0x40]
    mov r8d, 1
    lea r9, [rsp + 0x20]
    call qword ptr [rip + __imp_LsaOpenPolicy]
    test eax, eax
    jnz 9f
    mov rcx, [rsp + 0x20]
    mov edx, 5
    lea r8, [rsp + 0x28]
    call qword ptr [rip + __imp_LsaQueryInformationPolicy]
    mov rax, [rsp + 0x28]
    mov rdx, [rax + 8]
    mov rax, rdx
2:  cmp word ptr [rax], 0
    je 3f
    add rax, 2
    jmp 2b
3:  sub rax, rdx
    lea eax, [rax + 50]
    mov [rsp + 0x30], eax
    mov rcx, [rsp + 0x20]
    call qword ptr [rip + __imp_LsaClose]
    mov rax, gs:[0x30]
    mov rax, [rax + 0x60]
    mov rcx, [rax + 0x30]
    mov edx, 8
    mov r8d, [rsp + 0x30]
    call qword ptr [rip + __imp_HeapAlloc]
    mov r9, [rsp + 0x28]
    test rax, rax
    jz 6f
    mov dword ptr [rax], 0
    lea rcx, [rax + 48]
    mov [rax + 8], rcx
    mov r8, [r9 + 8]
    xor edx, edx
4:  movzx r10d, word ptr [r8 + rdx]
    mov word ptr [rcx + rdx], r10w
    add rdx, 2
    test r10w, r10w
    jne 4b
    mov dword ptr [rsp + 0x38], 0
    jmp 5f
6:  mov dword ptr [rsp + 0x38], 14
5:  mov [rbx], rax
    mov rcx, r9
    call qword ptr [rip + __imp_LsaFreeMemory]
    mov eax, [rsp + 0x38]
    jmp 10f
7:  mov eax, 120
    jmp 10f
8:  mov eax, 87
    jmp 10f
9:  mov ecx, eax
    call mpf_dsrole_debug_open_failure
    mov eax, 14
10: add rsp, 0x80
    pop rbx
    ret
    .seh_endproc

    .globl mpf_dsrole_entry
    .def mpf_dsrole_entry; .scl 2; .type 32; .endef
    .seh_proc mpf_dsrole_entry
mpf_dsrole_entry:
    sub rsp, 0x28
    .seh_stackalloc 0x28
    .seh_endprologue
    cmp edx, 1
    jne 11f
    call qword ptr [rip + __imp_DisableThreadLibraryCalls]
11: mov eax, 1
    add rsp, 0x28
    ret
    .seh_endproc

    // Emit a base relocation so the loader can rebase this otherwise PIC image.
    .section .rdata,"dr"
    .quad mpf_dsrole_entry
"#
);

#[cfg(all(windows, not(test), target_arch = "x86"))]
core::arch::global_asm!(
    r#"
    .text
    .globl _mpf_DsRoleFreeMemory@4
    .def _mpf_DsRoleFreeMemory@4; .scl 2; .type 32; .endef
_mpf_DsRoleFreeMemory@4:
    push dword ptr [esp + 4]
    call _mpf_dsrole_debug_free
    add esp, 4
    mov eax, fs:[0x18]
    mov eax, [eax + 0x30]
    push dword ptr [esp + 4]
    push 0
    push dword ptr [eax + 0x18]
    call dword ptr [__imp__HeapFree@12]
    ret 4

    .globl _mpf_DsRoleGetPrimaryDomainInformation@12
    .def _mpf_DsRoleGetPrimaryDomainInformation@12; .scl 2; .type 32; .endef
_mpf_DsRoleGetPrimaryDomainInformation@12:
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    sub esp, 32
    mov ebx, [ebp + 16]
    push ebx
    push dword ptr [ebp + 12]
    push dword ptr [ebp + 8]
    call _mpf_dsrole_debug_get_info
    add esp, 12
    test ebx, ebx
    jz 8f
    mov eax, [ebp + 12]
    lea edx, [eax - 1]
    cmp edx, 2
    ja 8f
    mov dword ptr [ebx], 0
    cmp eax, 1
    jne 7f

    // 24-byte, entirely zeroed LSA_OBJECT_ATTRIBUTES at ebp-44.
    pxor xmm0, xmm0
    movdqu [ebp - 44], xmm0
    movq [ebp - 28], xmm0
    lea eax, [ebp - 16]
    push eax
    push 1
    lea eax, [ebp - 44]
    push eax
    push 0
    call dword ptr [__imp__LsaOpenPolicy@16]
    test eax, eax
    jnz 9f
    lea eax, [ebp - 20]
    push eax
    push 5
    push dword ptr [ebp - 16]
    call dword ptr [__imp__LsaQueryInformationPolicy@12]
    mov eax, [ebp - 20]
    mov edx, [eax + 4]
    mov eax, edx
2:  cmp word ptr [eax], 0
    je 3f
    add eax, 2
    jmp 2b
3:  sub eax, edx
    lea esi, [eax + 38]
    push dword ptr [ebp - 16]
    call dword ptr [__imp__LsaClose@4]
    mov eax, fs:[0x18]
    mov eax, [eax + 0x30]
    push esi
    push 8
    push dword ptr [eax + 0x18]
    call dword ptr [__imp__HeapAlloc@12]
    mov edi, [ebp - 20]
    mov esi, eax
    test esi, esi
    jz 6f
    mov dword ptr [esi], 0
    lea eax, [esi + 36]
    mov [esi + 8], eax
    mov ecx, [edi + 4]
    xor eax, eax
4:  movzx edx, word ptr [ecx + eax]
    mov word ptr [esi + eax + 36], dx
    add eax, 2
    test dx, dx
    jne 4b
    xor eax, eax
    jmp 5f
6:  mov eax, 14
5:  mov [ebx], esi
    mov esi, eax
    push edi
    call dword ptr [__imp__LsaFreeMemory@4]
    mov eax, esi
    jmp 10f
7:  mov eax, 120
    jmp 10f
8:  mov eax, 87
    jmp 10f
9:  push eax
    call _mpf_dsrole_debug_open_failure
    add esp, 4
    mov eax, 14
10: lea esp, [ebp - 12]
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret 12

    .globl _mpf_dsrole_entry@12
    .def _mpf_dsrole_entry@12; .scl 2; .type 32; .endef
_mpf_dsrole_entry@12:
    cmp dword ptr [esp + 8], 1
    jne 11f
    push dword ptr [esp + 4]
    call dword ptr [__imp__DisableThreadLibraryCalls@4]
11: mov eax, 1
    ret 12
"#
);

#[cfg(all(windows, not(test), any(target_arch = "x86", target_arch = "x86_64")))]
#[panic_handler]
fn panic(_info: &core::panic::PanicInfo<'_>) -> ! {
    unsafe { core::arch::asm!("ud2", options(noreturn, nostack)) }
}
