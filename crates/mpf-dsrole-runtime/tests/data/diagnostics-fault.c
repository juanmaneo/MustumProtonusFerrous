/* Native-only helper faults: the builtin does not resolve these through its IAT. */
#include "diagnostics-helpers.h"
#include "caller_seh.h"

static get_fn get_fault;
static free_fn free_fault;
static FARPROC (WINAPI *lookup_real)(HMODULE, LPCSTR);
static unsigned fault_mode, site, freeing, event_count;
static char events[8];
static BYTE *out;
static void event(char value)
{
    if (event_count + 1 >= sizeof(events)) die("too many fault events");
    events[event_count++] = value; events[event_count] = 0;
}
static void raise_at(unsigned current)
{
    ULONG_PTR tag = 0x12345678;
    if (fault_mode != current) return;
    site = current;
    RaiseException(0xe0423344, EXCEPTION_NONCONTINUABLE, 1, &tag);
    ExitProcess(92);
}
static int __cdecl header_fault(int cls, void *ch, const char *fn)
{
    if (!ch || cls != (freeing ? 3 : 0) ||
        strcmp(fn, freeing ? "DsRoleFreeMemory" : "DsRoleGetPrimaryDomainInformation")) die("header arguments");
    event('H'); raise_at(1);
    return 0;
}
static int __cdecl output_fault(const char *message)
{
    if (!message || !strchr(message, '\n')) die("output argument");
    event('P'); raise_at(2);
    return 0;
}
static NTSTATUS WINAPI open_fail(PLSA_UNICODE_STRING s, PLSA_OBJECT_ATTRIBUTES a, ACCESS_MASK m, PLSA_HANDLE h)
{
    (void)s; (void)a; (void)m; (void)h;
    if (out) die("open before output clearing");
    event('O');
    return (NTSTATUS)0xc0000022;
}
static ULONG WINAPI conversion_fault(NTSTATUS status)
{
    if (status != (NTSTATUS)0xc0000022 || out) die("conversion argument/output");
    event('T'); raise_at(3);
    return 5;
}
static FARPROC WINAPI lookup(HMODULE module, LPCSTR name)
{
    if ((ULONG_PTR)name >> 16) {
        if (!strcmp(name, "__wine_dbg_header")) return (FARPROC)header_fault;
        if (!strcmp(name, "__wine_dbg_output")) return (FARPROC)output_fault;
    }
    return lookup_real(module, name);
}
static void action(void)
{
    if (freeing) free_fault(NULL);
    else get_fault((WCHAR *)(uintptr_t)1, 1, &out);
}
static void control(void) { raise_at(9); }
int main(int argc, char **argv)
{
    HMODULE module;
    unsigned i;
    static const char *expected[] = {"H", "HP", "HPOT", "H", "HP"};
    if (argc != 2) die("arguments");
    module = load(argv[1]);
    get_fault = (get_fn)GetProcAddress(module, "DsRoleGetPrimaryDomainInformation");
    free_fault = (free_fn)GetProcAddress(module, "DsRoleFreeMemory");
    lookup_real = (void *)hook(module, "GetProcAddress", lookup);
    if (!get_fault || !free_fault || !lookup_real) die("exports/lookup");
    hook(module, "LsaOpenPolicy", open_fail);
    hook(module, "LsaNtStatusToWinError", conversion_fault);
    fault_mode = 9; seh_expect(control, 0xe0423344, 0, 0x12345678);
    puts("seh-control caller-catch-finally-stack-guards=ok");
    for (i = 1; i <= 5; ++i) {
        freeing = i > 3; fault_mode = freeing ? i - 3 : i;
        site = event_count = 0; events[0] = 0; out = (BYTE *)(uintptr_t)0xabcdef;
        seh_expect(action, 0xe0423344, 0, 0x12345678);
        if (site != fault_mode || strcmp(events, expected[i - 1]) ||
            out != (!freeing && fault_mode == 3 ? NULL : (BYTE *)(uintptr_t)0xabcdef))
            die("fault site/order/output");
        printf("%s site=%u events=%s output=1 caller-catch-finally-stack-guards=ok\n",
               freeing ? "free" : "get", site, events);
    }
    restore_imports();
    if (!FreeLibrary(module)) die("unload");
    puts("hooks-restored unload=ok");
    return 0;
}
