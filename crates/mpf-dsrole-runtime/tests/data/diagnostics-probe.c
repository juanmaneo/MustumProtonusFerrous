/* Independent Wine diagnostic expectations live in diagnostics.rs, not the DLL. */
#include "diagnostics-helpers.h"

static convert_fn convert_real;
static unsigned calls, event_count;
static char events[8];
static BYTE **observed_output;
static void event(char value)
{
    if (event_count + 1 >= sizeof(events)) die("too many hook calls");
    events[event_count++] = value; events[event_count] = 0;
}
static NTSTATUS WINAPI open_fail(PLSA_UNICODE_STRING s, PLSA_OBJECT_ATTRIBUTES a, ACCESS_MASK m, PLSA_HANDLE h)
{
    LSA_OBJECT_ATTRIBUTES zero;
    memset(&zero, 0, sizeof(zero));
    if (s || !a || memcmp(a, &zero, sizeof(zero)) || m != POLICY_VIEW_LOCAL_INFORMATION || !h ||
        !observed_output || *observed_output || event_count) die("open arguments/output/order");
    event('O');
    return (NTSTATUS)0xc0000022;
}
static ULONG WINAPI convert_count(NTSTATUS status)
{
    if (status != (NTSTATUS)0xc0000022 || strcmp(events, "O") || *observed_output)
        die("converter argument/output/order");
    event('T'); ++calls;
    return convert_real(status);
}
static BOOL WINAPI free_count(HANDLE heap, DWORD flags, void *ptr)
{
    if (heap != GetProcessHeap() || flags || ptr || event_count) die("free arguments/order");
    event('F');
    return FALSE; /* Isolate logger last-error effects from HeapFree(NULL). */
}
static BYTE *channel(HMODULE module)
{
    BYTE *base = (BYTE *)module, *found = NULL;
    IMAGE_NT_HEADERS *nt = (void *)(base + ((IMAGE_DOS_HEADER *)base)->e_lfanew);
    IMAGE_SECTION_HEADER *s = IMAGE_FIRST_SECTION(nt);
    unsigned i, matches = 0;
    for (i = 0; i < nt->FileHeader.NumberOfSections; ++i, ++s) {
        DWORD j;
        if (memcmp(s->Name, ".data\0\0\0", 8)) continue;
        for (j = 0; j + 16 <= s->Misc.VirtualSize; ++j)
            if (!memcmp(base + s->VirtualAddress + j + 1, "dsrole\0", 7)) {
                found = base + s->VirtualAddress + j; ++matches;
            }
    }
    if (matches != 1) die("missing/ambiguous channel");
    return found;
}
int main(int argc, char **argv)
{
    HMODULE module, ntdll = GetModuleHandleW(L"ntdll.dll");
    get_fn get;
    free_fn release;
    convert_fn seed = (convert_fn)GetProcAddress(ntdll, "RtlNtStatusToDosError");
    status_fn status = (status_fn)GetProcAddress(ntdll, "RtlGetLastNtStatus");
    BYTE *ch, *out;
    int i;
    static const int levels[] = {(int)0x80000000u, -1, 3};
    if (argc != 3 || (strcmp(argv[2], "normal") && strcmp(argv[2], "free-first"))) die("arguments");
    module = load(argv[1]);
    get = (get_fn)GetProcAddress(module, "DsRoleGetPrimaryDomainInformation");
    release = (free_fn)GetProcAddress(module, "DsRoleFreeMemory");
    ch = channel(module);
    if (!get || !release || !seed || !status) die("exports");
    hook(module, "LsaOpenPolicy", open_fail);
    convert_real = (convert_fn)hook(module, "LsaNtStatusToWinError", convert_count);
    hook(module, "HeapFree", free_count);
    observed_output = &out;
    fprintf(stderr, "diagnostic-output: %p\n", (void *)&out);
    printf("channel-initial=%02x\n", *ch);
    if (!strcmp(argv[2], "free-first")) {
        SetLastError(0x13579bdf); release(NULL);
        printf("prime calls=%u error=%08lx flags=%02x events=%s\n", calls, GetLastError(), *ch, events);
        event_count = 0; events[0] = 0;
    }
    for (i = 0; i < 2; ++i) {
        DWORD result, error; LONG last_status;
        out = (BYTE *)(uintptr_t)0xabcdef;
        seed((NTSTATUS)0xc0000001); SetLastError(0x13579bdf);
        result = get((WCHAR *)(uintptr_t)0x1234abcd, 1, &out);
        error = GetLastError(); last_status = status();
        printf("failure=%d result=%lu null=%d calls=%u status=%08lx error=%08lx flags=%02x events=%s\n",
               i, result, out == NULL, calls, (unsigned long)last_status, error, *ch, events);
        event_count = 0; events[0] = 0;
    }
    SetLastError(0x13579bdf); release(NULL);
    printf("free calls=%u error=%08lx flags=%02x events=%s\n", calls, GetLastError(), *ch, events);
    event_count = 0; events[0] = 0;
    for (i = 0; i < 3; ++i) {
        DWORD result;
        SetLastError(0x13579bdf);
        result = get(i == 2 ? NULL : (WCHAR *)(uintptr_t)0x1234abcd, levels[i], NULL);
        printf("invalid=%d result=%lu calls=%u error=%08lx flags=%02x events=%s\n",
               i, result, calls, GetLastError(), *ch, event_count ? events : "-");
    }
    restore_imports();
    if (!FreeLibrary(module)) die("unload");
    puts("hooks-restored unload=ok");
    return 0;
}
