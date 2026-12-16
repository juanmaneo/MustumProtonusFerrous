#include "caller_seh.h"

#define INJECTED_EXCEPTION ((DWORD)0xe0424242u)
enum seh_kind { NORMAL, ALLOC_FAIL, NULL_INFO, BAD_INFO, BAD_NAME, COPY_FAULT, OUTPUT_FAULT, RAISE_HOOK };
static enum seh_kind seh_kind;
static FARPROC seh_get, seh_free;
static PBYTE seh_out, *seh_output;
static BYTE *seh_page;
static DWORD seh_level, seh_result, seh_old_protection;
static NTSTATUS seh_query_status, seh_open_status;
static char seh_events[16];
static unsigned seh_event_count, seh_hook_faults;
static char seh_raise_at;
static void *seh_allocation;
static POLICY_ACCOUNT_DOMAIN_INFO seh_domain;
static WCHAR seh_name[] = {'T', 'e', 's', 't', 0};

static void seh_event(char event)
{
    if (seh_event_count >= sizeof(seh_events) - 1) die("too many SEH hook events");
    seh_events[seh_event_count++] = event;
    seh_events[seh_event_count] = 0;
    if (seh_kind == RAISE_HOOK && seh_raise_at == event) {
        ULONG_PTR payload = (ULONG_PTR)(unsigned char)event;
        RaiseException(INJECTED_EXCEPTION, EXCEPTION_NONCONTINUABLE, 1, &payload);
        die("RaiseException returned");
    }
}
static NTSTATUS WINAPI seh_open(PLSA_UNICODE_STRING server, PLSA_OBJECT_ATTRIBUTES attributes,
                                ACCESS_MASK access, PLSA_HANDLE handle)
{
    LSA_OBJECT_ATTRIBUTES zero;
    memset(&zero, 0, sizeof(zero));
    if (server || !attributes || memcmp(attributes, &zero, sizeof(zero)) ||
        access != POLICY_VIEW_LOCAL_INFORMATION || !handle || *seh_output) ++seh_hook_faults;
    seh_event('O');
    if (seh_open_status) return seh_open_status;
    *handle = (LSA_HANDLE)(uintptr_t)0x1357; return 0;
}
static NTSTATUS WINAPI seh_query(LSA_HANDLE handle, POLICY_INFORMATION_CLASS cls, PVOID *out)
{
    if ((uintptr_t)handle != 0x1357 || cls != PolicyAccountDomainInformation || !out || *seh_output)
        ++seh_hook_faults;
    seh_event('Q');
    *out = seh_kind == NULL_INFO ? NULL : seh_kind == BAD_INFO ? (void *)seh_page : (void *)&seh_domain;
    return seh_query_status;
}
static NTSTATUS WINAPI seh_close(LSA_HANDLE handle)
{
    if ((uintptr_t)handle != 0x1357 || *seh_output) ++seh_hook_faults;
    seh_event('C'); return (NTSTATUS)0xc0000001u;
}
static PVOID WINAPI seh_alloc(HANDLE heap, DWORD flags, SIZE_T size)
{
    if (heap != GetProcessHeap() || flags != HEAP_ZERO_MEMORY || *seh_output ||
        size != sizeof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC) + sizeof(seh_name)) ++seh_hook_faults;
    seh_event('A');
    if (seh_kind == ALLOC_FAIL) return NULL;
    seh_allocation = HeapAlloc(heap, flags, size);
    if (!seh_allocation) die("SEH mock allocation");
    if (seh_kind == COPY_FAULT) seh_domain.DomainName.Buffer = (WCHAR *)seh_page;
    if (seh_kind == OUTPUT_FAULT && !VirtualProtect(seh_output, sizeof(*seh_output), PAGE_READONLY, &seh_old_protection))
        die("protect late output");
    return seh_allocation;
}
static NTSTATUS WINAPI seh_release(PVOID info)
{
    if (info != &seh_domain || (seh_kind == ALLOC_FAIL ? *seh_output != NULL : *seh_output != seh_allocation))
        ++seh_hook_faults;
    seh_event('R'); return (NTSTATUS)0xc0000001u;
}
static BOOL WINAPI seh_heap_free(HANDLE heap, DWORD flags, PVOID ptr)
{
    if (heap != GetProcessHeap() || flags || ptr != (void *)(uintptr_t)0x1234) ++seh_hook_faults;
    seh_event('F'); return FALSE;
}
static void seh_call_get(void)
{
    seh_result = call_get(seh_get, (LPCWSTR)(uintptr_t)1, (int)seh_level, seh_output);
}
static void seh_call_free(void) { call_free(seh_free, (void *)(uintptr_t)0x1234); }
static void seh_local_raise(void)
{
    ULONG_PTR payload = 'Z';
    RaiseException(INJECTED_EXCEPTION, EXCEPTION_NONCONTINUABLE, 1, &payload);
}
static void seh_reset(enum seh_kind kind)
{
    seh_kind = kind; seh_event_count = seh_hook_faults = 0; seh_events[0] = 0;
    seh_out = (PBYTE)(uintptr_t)0x1234; seh_output = &seh_out; seh_level = 1;
    seh_allocation = NULL; seh_raise_at = 0; seh_query_status = seh_open_status = 0;
    memset(&seh_domain, 0, sizeof(seh_domain));
    seh_domain.DomainName.Buffer = seh_name;
    seh_domain.DomainName.Length = 0;
    seh_domain.DomainName.MaximumLength = sizeof(seh_name);
}
static void seh_check(const char *events)
{
    if (seh_hook_faults || strcmp(events, seh_events)) {
        fprintf(stderr, "SEH hook events expected=%s actual=%s faults=%u\n", events, seh_events, seh_hook_faults);
        die("SEH hook sequence");
    }
}
static void seh_dispose(void)
{
    if (seh_allocation && !HeapFree(GetProcessHeap(), 0, seh_allocation)) die("free SEH mock allocation");
    seh_allocation = NULL;
}
static void seh_cases(HMODULE module, FARPROC *f)
{
    static const NTSTATUS statuses[] = {0, (NTSTATUS)0x40000001u, (NTSTATUS)0x80000005u, (NTSTATUS)0xc0000001u};
    static const char hooks[] = {'O', 'Q', 'C', 'A', 'R', 'F'};
    static const char *sequences[] = {"O", "OQ", "OQC", "OQCA", "OQCAR", "F"};
    DWORD old; unsigned i, level;
    SYSTEM_INFO system; BYTE *output_page;
    GetSystemInfo(&system);
    seh_page = VirtualAlloc(NULL, system.dwPageSize, MEM_COMMIT | MEM_RESERVE, PAGE_NOACCESS);
    output_page = VirtualAlloc(NULL, system.dwPageSize, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
    if (!seh_page || !output_page) die("SEH pages");
    seh_get = f[1]; seh_free = f[0];
    patch_import(module, "LsaOpenPolicy", (ULONG_PTR)seh_open);
    patch_import(module, "LsaQueryInformationPolicy", (ULONG_PTR)seh_query);
    patch_import(module, "LsaClose", (ULONG_PTR)seh_close);
    patch_import(module, "LsaFreeMemory", (ULONG_PTR)seh_release);
    patch_import(module, "HeapAlloc", (ULONG_PTR)seh_alloc);
    patch_import(module, "HeapFree", (ULONG_PTR)seh_heap_free);
    seh_expect(seh_local_raise, INJECTED_EXCEPTION, 0, 'Z');
    puts("seh-control caller-catch-finally=1");
    for (i = 0; i < 2; ++i) for (level = 1; level <= 3; ++level) {
        seh_reset(NORMAL); seh_level = level;
        seh_output = (PBYTE *)output_page; *seh_output = (PBYTE)(uintptr_t)0x1234;
        if (!VirtualProtect(output_page, system.dwPageSize, i ? PAGE_READONLY : PAGE_NOACCESS, &old)) die("protect output");
        seh_expect(seh_call_get, EXCEPTION_ACCESS_VIOLATION, 1, (ULONG_PTR)output_page);
        if (!VirtualProtect(output_page, system.dwPageSize, PAGE_READWRITE, &old) ||
            *seh_output != (PBYTE)(uintptr_t)0x1234) die("inaccessible output changed");
        seh_check("");
        printf("seh-output %u %u write-fault=1 untouched=1 no-calls=1 unwind=1\n", i, level);
    }
    for (i = 1; i < COUNT(statuses); ++i) {
        seh_reset(NORMAL); seh_open_status = statuses[i]; seh_call_get(); seh_check("O");
        if (seh_result != ERROR_OUTOFMEMORY || seh_out) die("nonzero open status");
        printf("seh-open %u nonzero-fails=1 output-null=1 no-cleanup=1\n", i);
    }
    for (i = 0; i < COUNT(statuses); ++i) {
        DSROLE_PRIMARY_DOMAIN_INFO_BASIC *basic;
        seh_reset(NORMAL); seh_query_status = statuses[i]; seh_call_get(); seh_check("OQCAR");
        basic = (DSROLE_PRIMARY_DOMAIN_INFO_BASIC *)seh_out;
        if (seh_result != ERROR_SUCCESS || basic != seh_allocation ||
            basic->DomainNameFlat != (WCHAR *)(seh_out + sizeof(*basic)) ||
            memcmp(basic->DomainNameFlat, seh_name, sizeof(seh_name))) die("query status result");
        seh_dispose();
        printf("seh-query %u status-ignored=1 close-release-errors-ignored=1\n", i);
    }
    seh_reset(ALLOC_FAIL); seh_query_status = statuses[3]; seh_call_get(); seh_check("OQCAR");
    if (seh_result != ERROR_OUTOFMEMORY || seh_out) die("SEH allocation failure");
    puts("seh-allocation-failure null=1 release-error-ignored=1");
    /* Every query writes its slot, including null: an unwritten slot is
     * indeterminate in Wine's C and cannot support a meaningful expectation. */
    for (i = 0; i < 5; ++i) {
        ULONG_PTR address;
        seh_reset(i < 2 ? NULL_INFO : i == 2 ? BAD_INFO : BAD_NAME);
        seh_query_status = i == 0 ? statuses[0] : statuses[3];
        if (i >= 3) seh_domain.DomainName.Buffer = i == 3 ? (WCHAR *)seh_page : NULL;
        address = i < 2 ? offsetof(POLICY_ACCOUNT_DOMAIN_INFO, DomainName.Buffer) :
                  i == 4 ? 0 : (ULONG_PTR)seh_page +
                  (i == 2 ? offsetof(POLICY_ACCOUNT_DOMAIN_INFO, DomainName.Buffer) : 0);
        seh_expect(seh_call_get, EXCEPTION_ACCESS_VIOLATION, 0, address);
        seh_check("OQ"); if (seh_out) die("query fault output");
        printf("seh-query-fault %u read-fault=1 output-null=1 no-cleanup=1 unwind=1\n", i);
    }
    /* The mock retains any allocation that Wine does not reach its free for. */
    seh_reset(COPY_FAULT);
    seh_expect(seh_call_get, EXCEPTION_ACCESS_VIOLATION, 0, (ULONG_PTR)seh_page);
    seh_check("OQCA"); if (seh_out || !seh_allocation) die("copy fault state"); seh_dispose();
    puts("seh-copy-fault no-release=1 allocation-reclaimed=1 unwind=1");
    seh_reset(OUTPUT_FAULT); seh_output = (PBYTE *)output_page; *seh_output = (PBYTE)(uintptr_t)0x1234;
    seh_expect(seh_call_get, EXCEPTION_ACCESS_VIOLATION, 1, (ULONG_PTR)output_page);
    if (!VirtualProtect(output_page, system.dwPageSize, seh_old_protection, &old)) die("restore late output");
    seh_check("OQCA"); if (*seh_output || !seh_allocation) die("late output fault state"); seh_dispose();
    puts("seh-late-output no-release=1 allocation-reclaimed=1 unwind=1");
    for (i = 0; i < COUNT(hooks); ++i) {
        seh_reset(RAISE_HOOK); seh_raise_at = hooks[i];
        seh_expect(i == COUNT(hooks) - 1 ? seh_call_free : seh_call_get,
                   INJECTED_EXCEPTION, 0, (ULONG_PTR)(unsigned char)hooks[i]);
        seh_check(sequences[i]);
        if (hooks[i] != 'F' && (hooks[i] == 'O' || hooks[i] == 'Q' || hooks[i] == 'C' || hooks[i] == 'A' ?
            seh_out != NULL : seh_out != seh_allocation || !seh_allocation)) die("hook exception output state");
        seh_dispose();
        printf("seh-hook %c propagated=1 sequence=1 output=1 unwind=1\n", hooks[i]);
    }
    restore_imports();
    if (!VirtualFree(seh_page, 0, MEM_RELEASE) || !VirtualFree(output_page, 0, MEM_RELEASE)) die("SEH pages cleanup");
    puts("seh-hooks restored=1");
}
