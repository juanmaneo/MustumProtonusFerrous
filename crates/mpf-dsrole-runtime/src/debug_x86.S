// Wine 11.22 debug.h macro ordering, with native calls outside Rust frames.
.data
.p2align 4
.Ldsrole_channel:
    .byte 0xff
    .asciz "dsrole"
    .zero 8
.p2align 2
.Ldsrole_header_proc:
    .long 0
.Ldsrole_output_proc:
    .long 0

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
// Match Wine winecrt0/debug.c load_func: preserve last-error around lookup and
// atomically publish each helper before restoring it. No Rust frame is active
// during any service call. Aligned loads / memory xchg need no separate lock.
// The cached missing-export sentinel 1 is decoded to NULL for the logger.
.def _mpf_dsrole_resolve_debug; .scl 3; .type 32; .endef
_mpf_dsrole_resolve_debug:
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    lea ebx, [.Ldsrole_header_proc]
    lea esi, [.Ldsrole_header_name]
    cmp dword ptr [ebp + 8], 0
    je .Ldsrole_resolve_load
    lea ebx, [.Ldsrole_output_proc]
    lea esi, [.Ldsrole_output_name]
.Ldsrole_resolve_load:
    mov eax, [ebx]
    test eax, eax
    jnz .Ldsrole_resolve_decode
    call dword ptr [__imp__GetLastError@0]
    mov edi, eax
    lea eax, [.Ldsrole_ntdll]
    push eax
    call dword ptr [__imp__GetModuleHandleW@4]
    push esi
    push eax
    call dword ptr [__imp__GetProcAddress@8]
    test eax, eax
    jnz .Ldsrole_resolve_publish
    mov eax, 1
.Ldsrole_resolve_publish:
    mov esi, eax
    xchg dword ptr [ebx], eax
    push edi
    call dword ptr [__imp__SetLastError@4]
    mov eax, esi
.Ldsrole_resolve_decode:
    cmp eax, 1
    jne .Ldsrole_resolve_done
    xor eax, eax
.Ldsrole_resolve_done:
    lea esp, [ebp - 12]
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret
.globl _mpf_dsrole_debug_get_info
.def _mpf_dsrole_debug_get_info; .scl 2; .type 32; .endef
_mpf_dsrole_debug_get_info:
    xor eax, eax
    jmp .Ldsrole_debug_common

.globl _mpf_dsrole_debug_free
.def _mpf_dsrole_debug_free; .scl 2; .type 32; .endef
_mpf_dsrole_debug_free:
    mov eax, 1
    jmp .Ldsrole_debug_common

.globl _mpf_dsrole_debug_open_failure
.def _mpf_dsrole_debug_open_failure; .scl 2; .type 32; .endef
_mpf_dsrole_debug_open_failure:
    mov eax, 2
    jmp .Ldsrole_debug_common

.Ldsrole_debug_common:
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    sub esp, 128
    mov ebx, eax
    mov esi, [ebp + 8]
    mov eax, 1
    test ebx, ebx
    jz .Ldsrole_guard
    mov eax, 8
.Ldsrole_guard:
    test byte ptr [.Ldsrole_channel], al
    jz .Ldsrole_done
    cmp ebx, 2
    jne .Ldsrole_header
    // Evaluate the argument before __wine_dbg_header, not after its filtering.
    // INIT-bearing dynamic options may keep ff cached with effective TRACE off.
    // The real advapi32 conversion updates TEB.LastStatusValue through ntdll.
    push esi
    call dword ptr [__imp__LsaNtStatusToWinError@4]
    mov esi, eax
.Ldsrole_header:
    push 0
    call _mpf_dsrole_resolve_debug
    add esp, 4
    test eax, eax
    jz .Ldsrole_no_backend
    mov edi, eax
    lea eax, [.Ldsrole_get_info]
    cmp ebx, 1
    jne .Ldsrole_header_args
    lea eax, [.Ldsrole_free]
.Ldsrole_header_args:
    push eax
    lea eax, [.Ldsrole_channel]
    push eax
    xor eax, eax
    test ebx, ebx
    jz .Ldsrole_header_call
    mov eax, 3
.Ldsrole_header_call:
    push eax
    call edi
    add esp, 12
    cmp eax, -1
    je .Ldsrole_done
    xor ecx, ecx
    xor edx, edx
    test ebx, ebx
    jne .Ldsrole_format
    mov ecx, [ebp + 12]
    mov edx, [ebp + 16]
.Ldsrole_format:
    lea eax, [ebp - 140]
    push eax
    push edx
    push ecx
    push esi
    push ebx
    call _mpf_dsrole_format_debug
    add esp, 20
    push 1
    call _mpf_dsrole_resolve_debug
    add esp, 4
    test eax, eax
    jz .Ldsrole_done
    lea edx, [ebp - 140]
    push edx
    call eax
    add esp, 4
    jmp .Ldsrole_done
.Ldsrole_no_backend:
    // Native Windows fallback: disable diagnostics, no synthetic Wine backend.
    mov byte ptr [.Ldsrole_channel], 0
.Ldsrole_done:
    lea esp, [ebp - 12]
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret
