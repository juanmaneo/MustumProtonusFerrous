.data
.p2align 4
.Lchannel:
    .byte 0xff
    .asciz "ginput"
    .zero 8
.p2align 3
.Lheader: .quad 0
.Loutput: .quad 0
.Lstrdup: .quad 0

.section .rdata,"dr"
.Lntdll: .short 110,116,100,108,108,46,100,108,108,0
.Lheader_name: .asciz "__wine_dbg_header"
.Loutput_name: .asciz "__wine_dbg_output"
.Lstrdup_name: .asciz "__wine_dbg_strdup"
.Lcreate_name: .asciz "GameInputCreate"
.Lclass_name: .asciz "DllGetClassObject"
.Lnull_guid: .asciz "(null)"

.text
// ecx: 0 header, 1 output, 2 strdup. Returns null for cached/resolved miss.
.def mpf_ginput_resolve; .scl 3; .type 32; .endef
.seh_proc mpf_ginput_resolve
mpf_ginput_resolve:
    push rbx
    .seh_pushreg rbx
    push rsi
    .seh_pushreg rsi
    push rdi
    .seh_pushreg rdi
    sub rsp, 32
    .seh_stackalloc 32
    .seh_endprologue
    lea rbx, [rip + .Lheader]
    lea rsi, [rip + .Lheader_name]
    test ecx, ecx
    jz .Lresolve_slot
    lea rbx, [rip + .Loutput]
    lea rsi, [rip + .Loutput_name]
    cmp ecx, 1
    je .Lresolve_slot
    lea rbx, [rip + .Lstrdup]
    lea rsi, [rip + .Lstrdup_name]
.Lresolve_slot:
    mov rax, [rbx]
    test rax, rax
    jnz .Lresolve_return
    call qword ptr [rip + __imp_GetLastError]
    mov edi, eax
    lea rcx, [rip + .Lntdll]
    call qword ptr [rip + __imp_GetModuleHandleW]
    mov rcx, rax
    mov rdx, rsi
    call qword ptr [rip + __imp_GetProcAddress]
    test rax, rax
    jnz .Lresolve_store
    mov eax, 1
.Lresolve_store:
    mov rsi, rax
    xchg qword ptr [rbx], rax
    mov ecx, edi
    call qword ptr [rip + __imp_SetLastError]
    mov rax, rsi
.Lresolve_return:
    cmp rax, 1
    jne .Lresolve_done
    xor eax, eax
.Lresolve_done:
    add rsp, 32
    pop rdi
    pop rsi
    pop rbx
    ret
.seh_endproc

.globl mpf_GameInputCreate
.def mpf_GameInputCreate; .scl 2; .type 32; .endef
.seh_proc mpf_GameInputCreate
mpf_GameInputCreate:
    push rbx
    .seh_pushreg rbx
    sub rsp, 96
    .seh_stackalloc 96
    .seh_endprologue
    mov rbx, rcx
    test byte ptr [rip + .Lchannel], 1
    jz .Lcreate_done
    xor ecx, ecx
    call mpf_ginput_resolve
    test rax, rax
    jz .Lno_backend
    xor ecx, ecx
    lea rdx, [rip + .Lchannel]
    lea r8, [rip + .Lcreate_name]
    call rax
    cmp eax, -1
    je .Lcreate_done
    mov rcx, rbx
    lea rdx, [rsp + 32]
    call mpf_ginput_format_create
    mov ecx, 1
    call mpf_ginput_resolve
    test rax, rax
    jz .Lcreate_done
    lea rcx, [rsp + 32]
    call rax
    jmp .Lcreate_done
.Lno_backend:
    mov byte ptr [rip + .Lchannel], 0
.Lcreate_done:
    mov eax, 0x80004001
    add rsp, 96
    pop rbx
    ret
.seh_endproc

.globl mpf_DllGetClassObject
.def mpf_DllGetClassObject; .scl 2; .type 32; .endef
.seh_proc mpf_DllGetClassObject
mpf_DllGetClassObject:
    push rbx
    .seh_pushreg rbx
    push rsi
    .seh_pushreg rsi
    push rdi
    .seh_pushreg rdi
    push r12
    .seh_pushreg r12
    push r13
    .seh_pushreg r13
    sub rsp, 688
    .seh_stackalloc 688
    .seh_endprologue
    mov rbx, rcx
    mov rsi, rdx
    mov rdi, r8
    test byte ptr [rip + .Lchannel], 1
    jz .Lclass_done
    // Wine evaluates debugstr_guid(riid) first, including strdup side effects.
    test rsi, rsi
    jnz .Lriid_nonnull
    lea r12, [rip + .Lnull_guid]
    jmp .Lriid_done
.Lriid_nonnull:
    mov rax, rsi
    shr rax, 16
    jz .Lriid_format
    movzx eax, byte ptr [rsi + 15]
    mov [rsp + 80], eax
    mov eax, [rsi]
    mov [rsp + 40], eax
    movzx eax, byte ptr [rsi + 14]
    mov [rsp + 76], eax
    movzx eax, byte ptr [rsi + 13]
    mov [rsp + 72], eax
    movzx eax, byte ptr [rsi + 12]
    mov [rsp + 68], eax
    movzx eax, byte ptr [rsi + 11]
    mov [rsp + 64], eax
    movzx eax, byte ptr [rsi + 10]
    mov [rsp + 60], eax
    movzx eax, byte ptr [rsi + 9]
    mov [rsp + 56], eax
    movzx eax, byte ptr [rsi + 8]
    mov [rsp + 52], eax
    movzx eax, word ptr [rsi + 6]
    mov [rsp + 48], eax
    movzx eax, word ptr [rsi + 4]
    mov [rsp + 44], eax
.Lriid_format:
    mov rcx, rsi
    lea rdx, [rsp + 40]
    lea r8, [rsp + 96]
    call mpf_ginput_format_guid
    mov ecx, 2
    call mpf_ginput_resolve
    test rax, rax
    jz .Lclass_no_backend
    lea rcx, [rsp + 96]
    call rax
    mov r12, rax
.Lriid_done:
    // Only after riid formatting/duplication does Wine evaluate clsid.
    test rbx, rbx
    jnz .Lclsid_nonnull
    lea r13, [rip + .Lnull_guid]
    jmp .Lclsid_done
.Lclsid_nonnull:
    mov rax, rbx
    shr rax, 16
    jz .Lclsid_format
    movzx eax, byte ptr [rbx + 15]
    mov [rsp + 204], eax
    mov eax, [rbx]
    mov [rsp + 164], eax
    movzx eax, byte ptr [rbx + 14]
    mov [rsp + 200], eax
    movzx eax, byte ptr [rbx + 13]
    mov [rsp + 196], eax
    movzx eax, byte ptr [rbx + 12]
    mov [rsp + 192], eax
    movzx eax, byte ptr [rbx + 11]
    mov [rsp + 188], eax
    movzx eax, byte ptr [rbx + 10]
    mov [rsp + 184], eax
    movzx eax, byte ptr [rbx + 9]
    mov [rsp + 180], eax
    movzx eax, byte ptr [rbx + 8]
    mov [rsp + 176], eax
    movzx eax, word ptr [rbx + 6]
    mov [rsp + 172], eax
    movzx eax, word ptr [rbx + 4]
    mov [rsp + 168], eax
.Lclsid_format:
    mov rcx, rbx
    lea rdx, [rsp + 164]
    lea r8, [rsp + 224]
    call mpf_ginput_format_guid
    mov ecx, 2
    call mpf_ginput_resolve
    test rax, rax
    jz .Lclass_no_backend
    lea rcx, [rsp + 224]
    call rax
    mov r13, rax
.Lclsid_done:
    xor ecx, ecx
    call mpf_ginput_resolve
    test rax, rax
    jz .Lclass_no_backend
    xor ecx, ecx
    lea rdx, [rip + .Lchannel]
    lea r8, [rip + .Lclass_name]
    call rax
    cmp eax, -1
    je .Lclass_done
    mov rcx, r13
    mov rdx, r12
    mov r8, rdi
    lea r9, [rsp + 304]
    call mpf_ginput_format_class
    mov ecx, 1
    call mpf_ginput_resolve
    test rax, rax
    jz .Lclass_done
    lea rcx, [rsp + 304]
    call rax
    jmp .Lclass_done
.Lclass_no_backend:
    mov byte ptr [rip + .Lchannel], 0
.Lclass_done:
    mov eax, 0x80040111
    add rsp, 688
    pop r13
    pop r12
    pop rdi
    pop rsi
    pop rbx
    ret
.seh_endproc
