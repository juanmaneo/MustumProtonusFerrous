.data
.p2align 4
.Lchannel:
    .byte 0xff
    .asciz "ginput"
    .zero 8
.p2align 2
.Lheader: .long 0
.Loutput: .long 0
.Lstrdup: .long 0

.section .rdata,"dr"
.Lntdll: .short 110,116,100,108,108,46,100,108,108,0
.Lheader_name: .asciz "__wine_dbg_header"
.Loutput_name: .asciz "__wine_dbg_output"
.Lstrdup_name: .asciz "__wine_dbg_strdup"
.Lcreate_name: .asciz "GameInputCreate"
.Lclass_name: .asciz "DllGetClassObject"
.Lnull_guid: .asciz "(null)"

.text
// cdecl resolver(which)
_mpf_ginput_resolve:
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    mov ecx, [ebp + 8]
    mov ebx, offset .Lheader
    mov esi, offset .Lheader_name
    test ecx, ecx
    jz .Lresolve_slot
    mov ebx, offset .Loutput
    mov esi, offset .Loutput_name
    cmp ecx, 1
    je .Lresolve_slot
    mov ebx, offset .Lstrdup
    mov esi, offset .Lstrdup_name
.Lresolve_slot:
    mov eax, [ebx]
    test eax, eax
    jnz .Lresolve_return
    call dword ptr [__imp__GetLastError@0]
    mov edi, eax
    mov eax, offset .Lntdll
    push eax
    call dword ptr [__imp__GetModuleHandleW@4]
    push esi
    push eax
    call dword ptr [__imp__GetProcAddress@8]
    test eax, eax
    jnz .Lresolve_store
    mov eax, 1
.Lresolve_store:
    mov esi, eax
    xchg [ebx], eax
    push edi
    call dword ptr [__imp__SetLastError@4]
    mov eax, esi
.Lresolve_return:
    cmp eax, 1
    jne .Lresolve_done
    xor eax, eax
.Lresolve_done:
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret

.globl _mpf_GameInputCreate@4
.def _mpf_GameInputCreate@4; .scl 2; .type 32; .endef
_mpf_GameInputCreate@4:
    push ebp
    mov ebp, esp
    sub esp, 64
    test byte ptr [.Lchannel], 1
    jz .Lcreate_done
    push 0
    call _mpf_ginput_resolve
    add esp, 4
    test eax, eax
    jz .Lno_backend
    mov edx, eax
    mov eax, offset .Lcreate_name
    push eax
    mov eax, offset .Lchannel
    push eax
    push 0
    call edx
    add esp, 12
    cmp eax, -1
    je .Lcreate_done
    lea eax, [ebp - 64]
    push eax
    push dword ptr [ebp + 8]
    call _mpf_ginput_format_create
    add esp, 8
    push 1
    call _mpf_ginput_resolve
    add esp, 4
    test eax, eax
    jz .Lcreate_done
    lea ecx, [ebp - 64]
    push ecx
    call eax
    add esp, 4
    jmp .Lcreate_done
.Lno_backend:
    mov byte ptr [.Lchannel], 0
.Lcreate_done:
    mov eax, 0x80004001
    mov esp, ebp
    pop ebp
    ret 4

.globl _mpf_DllGetClassObject@12
.def _mpf_DllGetClassObject@12; .scl 2; .type 32; .endef
_mpf_DllGetClassObject@12:
    push ebp
    mov ebp, esp
    push ebx
    push esi
    push edi
    sub esp, 560
    mov ebx, [ebp + 8]
    mov esi, [ebp + 12]
    mov edi, [ebp + 16]
    test byte ptr [.Lchannel], 1
    jz .Lclass_done
    test esi, esi
    jnz .Lriid_nonnull
    mov esi, offset .Lnull_guid
    jmp .Lriid_done
.Lriid_nonnull:
    mov eax, esi
    shr eax, 16
    jz .Lriid_format
    movzx eax, byte ptr [esi + 15]
    mov [ebp - 16], eax
    movzx eax, byte ptr [esi + 14]
    mov [ebp - 20], eax
    movzx eax, byte ptr [esi + 13]
    mov [ebp - 24], eax
    movzx eax, byte ptr [esi + 12]
    mov [ebp - 28], eax
    movzx eax, byte ptr [esi + 11]
    mov [ebp - 32], eax
    movzx eax, byte ptr [esi + 10]
    mov [ebp - 36], eax
    movzx eax, byte ptr [esi + 9]
    mov [ebp - 40], eax
    movzx eax, byte ptr [esi + 8]
    mov [ebp - 44], eax
    movzx eax, word ptr [esi + 6]
    mov [ebp - 48], eax
    movzx eax, word ptr [esi + 4]
    mov [ebp - 52], eax
    mov eax, [esi]
    mov [ebp - 56], eax
.Lriid_format:
    lea eax, [ebp - 120]
    push eax
    lea eax, [ebp - 56]
    push eax
    push esi
    call _mpf_ginput_format_guid
    add esp, 12
    push 2
    call _mpf_ginput_resolve
    add esp, 4
    test eax, eax
    jz .Lclass_no_backend
    lea ecx, [ebp - 120]
    push ecx
    call eax
    add esp, 4
    mov esi, eax
.Lriid_done:
    test ebx, ebx
    jnz .Lclsid_nonnull
    mov ebx, offset .Lnull_guid
    jmp .Lclsid_done
.Lclsid_nonnull:
    mov eax, ebx
    shr eax, 16
    jz .Lclsid_format
    movzx eax, byte ptr [ebx + 15]
    mov [ebp - 136], eax
    movzx eax, byte ptr [ebx + 14]
    mov [ebp - 140], eax
    movzx eax, byte ptr [ebx + 13]
    mov [ebp - 144], eax
    movzx eax, byte ptr [ebx + 12]
    mov [ebp - 148], eax
    movzx eax, byte ptr [ebx + 11]
    mov [ebp - 152], eax
    movzx eax, byte ptr [ebx + 10]
    mov [ebp - 156], eax
    movzx eax, byte ptr [ebx + 9]
    mov [ebp - 160], eax
    movzx eax, byte ptr [ebx + 8]
    mov [ebp - 164], eax
    movzx eax, word ptr [ebx + 6]
    mov [ebp - 168], eax
    movzx eax, word ptr [ebx + 4]
    mov [ebp - 172], eax
    mov eax, [ebx]
    mov [ebp - 176], eax
.Lclsid_format:
    lea eax, [ebp - 240]
    push eax
    lea eax, [ebp - 176]
    push eax
    push ebx
    call _mpf_ginput_format_guid
    add esp, 12
    push 2
    call _mpf_ginput_resolve
    add esp, 4
    test eax, eax
    jz .Lclass_no_backend
    lea ecx, [ebp - 240]
    push ecx
    call eax
    add esp, 4
    mov ebx, eax
.Lclsid_done:
    push 0
    call _mpf_ginput_resolve
    add esp, 4
    test eax, eax
    jz .Lclass_no_backend
    mov edx, eax
    mov eax, offset .Lclass_name
    push eax
    mov eax, offset .Lchannel
    push eax
    push 0
    call edx
    add esp, 12
    cmp eax, -1
    je .Lclass_done
    lea eax, [ebp - 496]
    push eax
    push edi
    push esi
    push ebx
    call _mpf_ginput_format_class
    add esp, 16
    push 1
    call _mpf_ginput_resolve
    add esp, 4
    test eax, eax
    jz .Lclass_done
    lea ecx, [ebp - 496]
    push ecx
    call eax
    add esp, 4
    jmp .Lclass_done
.Lclass_no_backend:
    mov byte ptr [.Lchannel], 0
.Lclass_done:
    mov eax, 0x80040111
    lea esp, [ebp - 12]
    pop edi
    pop esi
    pop ebx
    pop ebp
    ret 12
