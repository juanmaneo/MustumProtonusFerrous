/* Fault injection through this module's IAT only; hooks are restored before unload. */
struct patch { ULONG_PTR *slot, original, replacement; DWORD protection; };
static struct patch patches[6];
static unsigned patch_count, mode, opens, queries, closes, allocations, releases, frees, faults;
static SIZE_T requested;
static PBYTE *observed_output;
static POLICY_ACCOUNT_DOMAIN_INFO fake_domain;
static WCHAR fake_name[] = {'A', 'B', 0, 'X', 0};

static NTSTATUS WINAPI fake_open(PLSA_UNICODE_STRING server, PLSA_OBJECT_ATTRIBUTES attributes,
                                ACCESS_MASK access, PLSA_HANDLE handle)
{
    LSA_OBJECT_ATTRIBUTES zero;
    memset(&zero, 0, sizeof(zero)); ++opens;
    if (server || !attributes || memcmp(attributes, &zero, sizeof(zero)) || access != POLICY_VIEW_LOCAL_INFORMATION ||
        !handle || *observed_output || queries || closes || allocations || releases) ++faults;
    if (mode == 0) return (NTSTATUS)0xc0000022u;
    *handle = (LSA_HANDLE)(uintptr_t)0x1357;
    return 0;
}
static NTSTATUS WINAPI fake_query(LSA_HANDLE handle, POLICY_INFORMATION_CLASS cls, PVOID *out)
{
    ++queries;
    if ((uintptr_t)handle != 0x1357 || cls != PolicyAccountDomainInformation || !out ||
        opens != 1 || closes || allocations || releases || *observed_output) ++faults;
    *out = &fake_domain;
    return (NTSTATUS)0xc0000001u;
}
static NTSTATUS WINAPI fake_close(LSA_HANDLE handle)
{
    ++closes;
    if ((uintptr_t)handle != 0x1357 || opens != 1 || queries != 1 || allocations || releases || *observed_output) ++faults;
    return 0;
}
static PVOID WINAPI fake_alloc(HANDLE heap, DWORD flags, SIZE_T size)
{
    ++allocations; requested = size;
    if (opens != 1 || queries != 1 || closes != 1 || releases || *observed_output ||
        flags != HEAP_ZERO_MEMORY || (mode == 3 ? heap != NULL : heap != GetProcessHeap())) ++faults;
    if (mode != 1) return NULL;
    return HeapAlloc(heap, flags, size);
}
static NTSTATUS WINAPI fake_release(PVOID info)
{
    ++releases;
    if (info != &fake_domain || opens != 1 || queries != 1 || closes != 1 || allocations != 1 ||
        (mode == 1 ? !*observed_output : *observed_output != NULL)) ++faults;
    return 0;
}
static BOOL WINAPI fake_free(HANDLE heap, DWORD flags, PVOID ptr)
{
    ++frees;
    if (heap || flags || ptr != (PVOID)(uintptr_t)0x1234) ++faults;
    return FALSE;
}
static void patch_import(HMODULE module, const char *name, ULONG_PTR replacement)
{
    BYTE *base = (BYTE *)module;
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base;
    IMAGE_NT_HEADERS *nt = (IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    IMAGE_IMPORT_DESCRIPTOR *desc = (IMAGE_IMPORT_DESCRIPTOR *)(base + nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT].VirtualAddress);
    ULONG_PTR *slot = NULL; unsigned matches = 0;
    DWORD old, ignored;
    for (; desc->Name; ++desc) {
        IMAGE_THUNK_DATA *lookup = (IMAGE_THUNK_DATA *)(base + desc->OriginalFirstThunk);
        IMAGE_THUNK_DATA *iat = (IMAGE_THUNK_DATA *)(base + desc->FirstThunk);
        if (!desc->OriginalFirstThunk) die("import lookup absent");
        for (; lookup->u1.AddressOfData; ++lookup, ++iat) {
            IMAGE_IMPORT_BY_NAME *entry;
            if (IMAGE_SNAP_BY_ORDINAL(lookup->u1.Ordinal)) continue;
            entry = (IMAGE_IMPORT_BY_NAME *)(base + lookup->u1.AddressOfData);
            if (!strcmp((const char *)entry->Name, name)) { slot = (ULONG_PTR *)&iat->u1.Function; ++matches; }
        }
    }
    if (matches != 1 || !slot || !*slot || patch_count >= COUNT(patches)) die("missing or ambiguous import");
    if (!VirtualProtect(slot, sizeof(*slot), PAGE_READWRITE, &old)) die("unprotect IAT");
    patches[patch_count].slot = slot; patches[patch_count].original = *slot;
    patches[patch_count].replacement = replacement; patches[patch_count].protection = old;
    ++patch_count; *slot = replacement;
    if (!VirtualProtect(slot, sizeof(*slot), old, &ignored)) die("protect IAT");
}
static void restore_imports(void)
{
    while (patch_count) {
        struct patch *p = &patches[--patch_count]; DWORD old, ignored;
        if (*p->slot != p->replacement || !VirtualProtect(p->slot, sizeof(*p->slot), PAGE_READWRITE, &old) || old != p->protection)
            die("IAT hook or protection changed");
        *p->slot = p->original;
        if (!VirtualProtect(p->slot, sizeof(*p->slot), old, &ignored) || *p->slot != p->original) die("IAT restore");
    }
}
static void **process_heap_slot(void)
{
    BYTE *peb;
#ifdef _WIN64
    __asm__ volatile("movq %%gs:0x60,%0" : "=r"(peb));
    return (void **)(peb + 0x30);
#else
    __asm__ volatile("movl %%fs:0x30,%0" : "=r"(peb));
    return (void **)(peb + 0x18);
#endif
}
static void fault_cases(HMODULE module, FARPROC *f)
{
    PBYTE out; DWORD result; void **heap_slot; void *saved_heap;
    patch_import(module, "LsaOpenPolicy", (ULONG_PTR)fake_open);
    patch_import(module, "LsaQueryInformationPolicy", (ULONG_PTR)fake_query);
    patch_import(module, "LsaClose", (ULONG_PTR)fake_close);
    patch_import(module, "LsaFreeMemory", (ULONG_PTR)fake_release);
    patch_import(module, "HeapAlloc", (ULONG_PTR)fake_alloc);
    patch_import(module, "HeapFree", (ULONG_PTR)fake_free);
    memset(&fake_domain, 0, sizeof(fake_domain)); fake_domain.DomainName.Buffer = fake_name;
    fake_domain.DomainName.Length = 0; fake_domain.DomainName.MaximumLength = sizeof(fake_name);
    observed_output = &out; heap_slot = process_heap_slot(); saved_heap = *heap_slot;
    if (!saved_heap || saved_heap != GetProcessHeap()) die("PEB process heap control");
    for (mode = 0; mode < 4; ++mode) {
        opens = queries = closes = allocations = releases = frees = faults = 0; requested = 0;
        out = (PBYTE)(uintptr_t)0x1234;
        if (mode == 3) *heap_slot = NULL;
        result = call_get(f[1], (LPCWSTR)(uintptr_t)1, 1, &out);
        if (mode == 3) *heap_slot = saved_heap;
        if (faults || opens != 1 || (mode == 0 ? (queries || closes || allocations || releases) :
            (queries != 1 || closes != 1 || allocations != 1 || releases != 1 ||
             requested != sizeof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC) + 3 * sizeof(WCHAR)))) die("fault hooks/order/size");
        if (mode == 1) {
            DSROLE_PRIMARY_DOMAIN_INFO_BASIC *basic = (DSROLE_PRIMARY_DOMAIN_INFO_BASIC *)out;
            if (result != ERROR_SUCCESS || !basic || basic->DomainNameFlat != (WCHAR *)(out + sizeof(*basic)) ||
                basic->DomainNameFlat[0] != 'A' || basic->DomainNameFlat[1] != 'B' || basic->DomainNameFlat[2])
                die("ignored query failure / lstrlen");
            if (!HeapFree(saved_heap, 0, out)) die("free mock result");
        } else if (result != ERROR_OUTOFMEMORY || out != NULL) die("injected failure result/output");
        printf("fault %u sequence=1 result=1 output=1 length=1 stack=0\n", mode);
    }
    faults = frees = 0;
    *heap_slot = NULL;
    call_free(f[0], (void *)(uintptr_t)0x1234);
    *heap_slot = saved_heap;
    if (faults || frees != 1) die("null process heap forwarding");
    puts("free-null-heap forwarded=1 stack=0");
    restore_imports(); puts("fault-hooks restored=1");
}
