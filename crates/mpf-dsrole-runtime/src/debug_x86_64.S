// Wine 11.22 debug.h: __WINE_DPRINTF checks the raw channel byte, evaluates
// arguments, then wine_dbg_log calls __wine_dbg_header and __wine_dbg_output.
// No Rust frame may surround a native fault or backend / conversion exception.
.data
.p2align 4
.Ldsrole_channel:
    .byte 0xff
    .asciz "dsrole"
    .zero 8
.p2align 3
.Ldsrole_header_proc:
    .quad 0
.Ldsrole_output_proc:
    .quad 0

.section .rdata,"dr"
.Ldsrole_get_info:
    .asciz "DsRoleGetPrimaryDomainInformation"
.Ldsrole_free:
    .asciz "DsRoleFreeMemory"
.Ldsrole_header_name:
    .asciz "__wine_dbg_header"
.Ldsrole_output_name:
    .asciz "__wine_dbg_output"
.p2align 1
.Ldsrole_ntdll:
    .short 110, 116, 100, 108, 108, 46, 100, 108, 108, 0

.text
// Wine winecrt0/debug.c load_func ordering: save last-error, resolve, publish
// with InterlockedExchangePointer semantics, then restore last-error. Aligned
// x86/x64 loads and memory xchg keep the per-helper caches atomic without locks.
// A missing export is cached as 1 and returned as NULL to the logger.
.def mpf_dsrole_resolve_debug; .scl 3; .type 32; .endef
.seh_proc mpf_dsrole_resolve_debug
mpf_dsrole_resolve_debug:
    push rbx
    .seh_pushreg rbx
    push rsi
    .seh_pushreg rsi
    push rdi
    .seh_pushreg rdi
    sub rsp, 0x20
    .seh_stackalloc 0x20
    .seh_endprologue
    lea rbx, [rip + .Ldsrole_header_proc]
    lea rsi, [rip + .Ldsrole_header_name]
    test ecx, ecx
    jz .Ldsrole_resolve_load
    lea rbx, [rip + .Ldsrole_output_proc]
    lea rsi, [rip + .Ldsrole_output_name]
.Ldsrole_resolve_load:
    mov rax, [rbx]
    test rax, rax
    jnz .Ldsrole_resolve_decode
    call qword ptr [rip + __imp_GetLastError]
    mov edi, eax
    lea rcx, [rip + .Ldsrole_ntdll]
    call qword ptr [rip + __imp_GetModuleHandleW]
    mov rcx, rax
    mov rdx, rsi
    call qword ptr [rip + __imp_GetProcAddress]
    test rax, rax
    jnz .Ldsrole_resolve_publish
    mov eax, 1
.Ldsrole_resolve_publish:
    mov rsi, rax
    xchg qword ptr [rbx], rax
    mov ecx, edi
    call qword ptr [rip + __imp_SetLastError]
    mov rax, rsi
.Ldsrole_resolve_decode:
    cmp rax, 1
    jne .Ldsrole_resolve_done
    xor eax, eax
.Ldsrole_resolve_done:
    add rsp, 0x20
    pop rdi
    pop rsi
    pop rbx
    ret
.seh_endproc
.globl mpf_dsrole_debug_get_info
.def mpf_dsrole_debug_get_info; .scl 2; .type 32; .endef
mpf_dsrole_debug_get_info:
    xor r9d, r9d
    jmp mpf_dsrole_debug_common

.globl mpf_dsrole_debug_free
.def mpf_dsrole_debug_free; .scl 2; .type 32; .endef
mpf_dsrole_debug_free:
    mov r9d, 1
    jmp mpf_dsrole_debug_common

.globl mpf_dsrole_debug_open_failure
.def mpf_dsrole_debug_open_failure; .scl 2; .type 32; .endef
mpf_dsrole_debug_open_failure:
    mov r9d, 2
    jmp mpf_dsrole_debug_common

.def mpf_dsrole_debug_common; .scl 3; .type 32; .endef
.seh_proc mpf_dsrole_debug_common
mpf_dsrole_debug_common:
    push rbx
    .seh_pushreg rbx
    push rsi
    .seh_pushreg rsi
    push rdi
    .seh_pushreg rdi
    push rbp
    .seh_pushreg rbp
    sub rsp, 0xb8
    .seh_stackalloc 0xb8
    .seh_endprologue
    mov rbx, rcx
    mov esi, edx
    mov rdi, r8
    mov ebp, r9d
    mov eax, 1
    test ebp, ebp
    jz .Ldsrole_guard
    mov eax, 8
.Ldsrole_guard:
    test byte ptr [rip + .Ldsrole_channel], al
    jz .Ldsrole_done
    cmp ebp, 2
    jne .Ldsrole_header
    // Evaluate the TRACE argument BEFORE the header, even if it returns -1.
    // Never replace this with TRACE_ON: INIT-bearing dynamic options can leave
    // the raw byte ff while effective TRACE is off (ntdll/thread.c).
    // advapi32's real conversion sets LastStatusValue via RtlNtStatusToDosError.
    call qword ptr [rip + __imp_LsaNtStatusToWinError]
    mov ebx, eax
.Ldsrole_header:
    xor ecx, ecx
    call mpf_dsrole_resolve_debug
    test rax, rax
    jz .Ldsrole_no_backend
    xor ecx, ecx
    test ebp, ebp
    jz .Ldsrole_header_args
    mov ecx, 3
.Ldsrole_header_args:
    lea rdx, [rip + .Ldsrole_channel]
    lea r8, [rip + .Ldsrole_get_info]
    cmp ebp, 1
    jne .Ldsrole_header_call
    lea r8, [rip + .Ldsrole_free]
.Ldsrole_header_call:
    call rax
    cmp eax, -1
    je .Ldsrole_done
    mov ecx, ebp
    mov rdx, rbx
    mov r8d, esi
    mov r9, rdi
    lea rax, [rsp + 0x30]
    mov [rsp + 0x20], rax
    call mpf_dsrole_format_debug
    mov ecx, 1
    call mpf_dsrole_resolve_debug
    test rax, rax
    jz .Ldsrole_done
    lea rcx, [rsp + 0x30]
    call rax
    jmp .Ldsrole_done
.Ldsrole_no_backend:
    // Explicit native Windows fallback: no Wine stderr fallback / env parser.
    mov byte ptr [rip + .Ldsrole_channel], 0
.Ldsrole_done:
    add rsp, 0xb8
    pop rbp
    pop rdi
    pop rsi
    pop rbx
    ret
.seh_endproc
