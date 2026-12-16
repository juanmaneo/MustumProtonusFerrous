/* Wine 11.22 dsrole ABI probe. It deliberately does not link dsrole. */
#include <windows.h>
#include <ntsecapi.h>
#include <dsrole.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
typedef DWORD (WINAPI *get_fn)(LPCWSTR, DSROLE_PRIMARY_DOMAIN_INFO_LEVEL, PBYTE *);
typedef void (WINAPI *free_fn)(void *);

#ifndef _WIN64
struct call_frame { FARPROC fn; void *arg[3]; unsigned count; LONG result, delta; };
void __cdecl stack_call(struct call_frame *frame);
__asm__(
    ".text\n.globl _stack_call\n.def _stack_call; .scl 2; .type 32; .endef\n"
    "_stack_call:\n push %ebp\n mov %esp,%ebp\n push %ebx\n push %esi\n push %edi\n sub $4,%esp\n"
    "mov 8(%ebp),%edx\n cmpl $3,16(%edx)\n jne 1f\n push 12(%edx)\n push 8(%edx)\n"
    "1: push 4(%edx)\n call *(%edx)\n"
    "mov 8(%ebp),%edx\n mov %eax,20(%edx)\n lea -16(%ebp),%ecx\n sub %esp,%ecx\n mov %ecx,24(%edx)\n"
    "lea -12(%ebp),%esp\n pop %edi\n pop %esi\n pop %ebx\n pop %ebp\n ret\n");
static DWORD __cdecl wrong_pop(void *a, void *b, void *c)
{ (void)a; (void)b; (void)c; return 0; }
static DWORD __cdecl wrong_pop_one(void *a)
{ (void)a; return 0; }
#endif
static void die(const char *message)
{
    fprintf(stderr, "probe failure: %s last-error=%lu\n", message, (unsigned long)GetLastError());
    ExitProcess(90);
}
static DWORD call_get(FARPROC proc, LPCWSTR server, int level, PBYTE *output)
{
#ifdef _WIN64
    get_fn fn; memcpy(&fn, &proc, sizeof(fn));
    return fn(server, (DSROLE_PRIMARY_DOMAIN_INFO_LEVEL)level, output);
#else
    struct call_frame frame = {0};
    frame.fn = proc; frame.arg[0] = (void *)server; frame.arg[1] = (void *)(intptr_t)level;
    frame.arg[2] = output; frame.count = 3; stack_call(&frame);
    if (frame.delta) die("get stdcall stack imbalance");
    return (DWORD)frame.result;
#endif
}
static void call_free(FARPROC proc, void *ptr)
{
#ifdef _WIN64
    free_fn fn; memcpy(&fn, &proc, sizeof(fn)); fn(ptr);
#else
    struct call_frame frame = {0};
    frame.fn = proc; frame.arg[0] = ptr; frame.count = 1; stack_call(&frame);
    if (frame.delta) die("free stdcall stack imbalance");
#endif
}
static void exports(HMODULE module, FARPROC *f)
{
    static const char *names[] = {"DsRoleFreeMemory", "DsRoleGetPrimaryDomainInformation"};
    static const char *missing[] = {"dsrolefreememory", "dsrolegetprimarydomaininformation",
        "DsRoleFreeMemory@4", "_DsRoleFreeMemory@4", "DsRoleGetPrimaryDomainInformation@12",
        "_DsRoleGetPrimaryDomainInformation@12", "NoSuchExport"};
    const BYTE *base = (const BYTE *)module;
    const IMAGE_DOS_HEADER *dos = (const IMAGE_DOS_HEADER *)base;
    const IMAGE_NT_HEADERS *nt = (const IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    const IMAGE_DATA_DIRECTORY *dir = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    const IMAGE_EXPORT_DIRECTORY *exp = (const IMAGE_EXPORT_DIRECTORY *)(base + dir->VirtualAddress);
    const DWORD *names_rva = (const DWORD *)(base + exp->AddressOfNames);
    const WORD *indices = (const WORD *)(base + exp->AddressOfNameOrdinals);
    const DWORD *functions = (const DWORD *)(base + exp->AddressOfFunctions);
    unsigned i;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || nt->Signature != IMAGE_NT_SIGNATURE ||
        exp->Base != 1 || exp->NumberOfFunctions != 2 || exp->NumberOfNames != 2)
        die("export directory shape");
    for (i = 0; i < 2; ++i) {
        if (strcmp((const char *)base + names_rva[i], names[i]) || indices[i] != i ||
            !functions[i] || (functions[i] >= dir->VirtualAddress &&
            functions[i] < dir->VirtualAddress + dir->Size)) die("export metadata");
        f[i] = GetProcAddress(module, names[i]);
        if (!f[i] || f[i] != GetProcAddress(module, MAKEINTRESOURCEA(i + 1)) ||
            (const BYTE *)f[i] != base + functions[i]) die("export resolution");
    }
    for (i = 0; i < COUNT(missing); ++i) if (GetProcAddress(module, missing[i])) die("unexpected export");
    if (GetProcAddress(module, MAKEINTRESOURCEA(3)) || GetProcAddress(module, MAKEINTRESOURCEA(65535)))
        die("unexpected ordinal");
    puts("exports exact=1 missing=9");
}
static void empty_resources(HMODULE module)
{
    const BYTE *base = (const BYTE *)module;
    const IMAGE_DOS_HEADER *dos = (const IMAGE_DOS_HEADER *)base;
    const IMAGE_NT_HEADERS *nt = (const IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    const IMAGE_DATA_DIRECTORY *resource = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE];
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || nt->Signature != IMAGE_NT_SIGNATURE ||
        nt->OptionalHeader.NumberOfRvaAndSizes <= IMAGE_DIRECTORY_ENTRY_RESOURCE ||
        resource->VirtualAddress || resource->Size) die("expected empty PE resource directory");
}
struct versions { unsigned count; };
static BOOL CALLBACK version_language(HMODULE module, LPCWSTR type, LPCWSTR name, WORD language, LONG_PTR parameter)
{
    struct versions *versions = (struct versions *)parameter;
    HRSRC resource = FindResourceExW(module, type, name, language);
    HGLOBAL loaded; DWORD length, i; const BYTE *data;
    if (!resource || !(length = SizeofResource(module, resource)) || length > 4 * 1024 * 1024 ||
        !(loaded = LoadResource(module, resource)) || !(data = LockResource(loaded))) die("load version resource");
    if (++versions->count > 128) die("too many version resources");
    printf("version id=");
    if (IS_INTRESOURCE(name)) printf("i%04x", (unsigned)(uintptr_t)name);
    else { size_t n; putchar('s'); for (n = 0; n < 256 && name[n]; ++n) printf("%04x", (unsigned)name[n]);
        if (n == 256) die("version resource name too long"); }
    printf(" lang=%04x len=%lu data=", (unsigned)language, (unsigned long)length);
    for (i = 0; i < length; ++i) printf("%02x", data[i]);
    putchar('\n'); return TRUE;
}
static BOOL CALLBACK version_name(HMODULE module, LPCWSTR type, LPWSTR name, LONG_PTR parameter)
{
    if (!EnumResourceLanguagesW(module, type, name, version_language, parameter)) die("enumerate version languages");
    return TRUE;
}
static void version_resources(HMODULE module)
{
    struct versions versions = {0}; DWORD error;
    SetLastError(ERROR_SUCCESS);
    if (!EnumResourceNamesW(module, MAKEINTRESOURCEW(16), version_name, (LONG_PTR)&versions)) {
        error = GetLastError();
        if (error != ERROR_RESOURCE_TYPE_NOT_FOUND && error != ERROR_RESOURCE_DATA_NOT_FOUND)
            die("enumerate version names");
    }
    printf("versions count=%u\n", versions.count);
}
static size_t lsa_domain(WCHAR *domain, size_t capacity)
{
    LSA_OBJECT_ATTRIBUTES attributes; LSA_HANDLE policy; PPOLICY_ACCOUNT_DOMAIN_INFO info = NULL;
    NTSTATUS status; size_t n;
    memset(&attributes, 0, sizeof(attributes));
    status = LsaOpenPolicy(NULL, &attributes, POLICY_VIEW_LOCAL_INFORMATION, &policy);
    if (status) die("LSA open");
    status = LsaQueryInformationPolicy(policy, PolicyAccountDomainInformation, (void **)&info);
    if (status || !info || !info->DomainName.Buffer) die("LSA query");
    n = (size_t)lstrlenW(info->DomainName.Buffer);
    if (n >= capacity || info->DomainName.Length != n * sizeof(WCHAR) ||
        info->DomainName.MaximumLength < info->DomainName.Length) die("LSA domain length");
    memcpy(domain, info->DomainName.Buffer, (n + 1) * sizeof(WCHAR));
    fprintf(stderr, "LSA account domain utf16-length=%lu hex=", (unsigned long)n);
    { size_t i; for (i = 0; i < n; ++i) fprintf(stderr, "%04x", (unsigned)domain[i]); }
    fprintf(stderr, "\n");
    if (LsaFreeMemory(info) || LsaClose(policy)) die("LSA cleanup");
    return n;
}
#include "fault_cases.h"
#include "seh_cases.h"

struct guarded { uintptr_t before; PBYTE out; uintptr_t after; };
static void guard_check(const struct guarded *g)
{ if (g->before != (uintptr_t)0x13579bdf || g->after != (uintptr_t)0x2468ace0) die("output guard"); }
int main(int argc, char **argv)
{
    HMODULE module, again; FARPROC f[2]; char path[MAX_PATH]; WCHAR domain[1024]; size_t len;
    BYTE *inaccessible; unsigned i; DWORD error_control, error_actual;
    static const int invalid[] = {0, 4, -1, 0x7fffffff, (int)0x80000000u};
    if (argc != 3) die("expected mode and absolute DLL path");
    module = LoadLibraryA(argv[2]);
    if (!module || !GetModuleFileNameA(module, path, sizeof(path))) die("load/path");
    fprintf(stderr, "loaded module: %s\n", path);
    empty_resources(module);
    if (!strcmp(argv[1], "--versions")) { version_resources(module); if (!FreeLibrary(module)) die("unload"); return 0; }
    if (strcmp(argv[1], "--probe")) die("mode");
    again = LoadLibraryA(argv[2]);
    if (again != module || !FreeLibrary(again)) die("repeat load");
    puts("loader repeat=1"); exports(module, f);
    puts("resources directory-empty=1");
#ifndef _WIN64
    { struct call_frame c = {0}; DWORD (__cdecl *bad)(void *, void *, void *) = wrong_pop;
      memcpy(&c.fn, &bad, sizeof(c.fn)); c.count = 3; stack_call(&c);
      if (c.delta != 12) die("stack negative control");
      { DWORD (__cdecl *bad_one)(void *) = wrong_pop_one;
        memset(&c, 0, sizeof(c)); memcpy(&c.fn, &bad_one, sizeof(c.fn)); c.count = 1; stack_call(&c);
        if (c.delta != 4) die("one-argument stack negative control"); }
      puts("stack-control cdecl-delta=12,4"); }
#else
    puts("stack-control x64-not-applicable");
#endif
    if (sizeof(WCHAR) != 2 || offsetof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC, MachineRole) != 0 ||
        offsetof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC, Flags) != 4 ||
        offsetof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC, DomainNameFlat) != 8 ||
        offsetof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC, DomainNameDns) != 8 + sizeof(void *) ||
        offsetof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC, DomainForestName) != 8 + 2 * sizeof(void *) ||
        offsetof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC, DomainGuid) != 8 + 3 * sizeof(void *) ||
        sizeof(DSROLE_PRIMARY_DOMAIN_INFO_BASIC) != 24 + 3 * sizeof(void *)) die("header ABI layout");
    puts("abi offsets=1");
    inaccessible = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_NOACCESS);
    if (!inaccessible) die("VirtualAlloc");
    for (i = 0; i < COUNT(invalid); ++i) {
        struct guarded g = {(uintptr_t)0x13579bdf, (PBYTE)(uintptr_t)0x1234, (uintptr_t)0x2468ace0};
        if (call_get(f[1], (LPCWSTR)inaccessible, invalid[i], &g.out) != ERROR_INVALID_PARAMETER ||
            g.out != (PBYTE)(uintptr_t)0x1234) die("invalid level must not write output");
        guard_check(&g);
        if (call_get(f[1], (LPCWSTR)inaccessible, invalid[i], NULL) != ERROR_INVALID_PARAMETER ||
            call_get(f[1], (LPCWSTR)inaccessible, invalid[i], (PBYTE *)inaccessible) != ERROR_INVALID_PARAMETER)
            die("invalid argument validation order");
        printf("invalid %u untouched=1 null=1 noaccess=1 stack=0\n", i);
    }
    for (i = 1; i <= 3; ++i) {
        if (call_get(f[1], (LPCWSTR)inaccessible, (int)i, NULL) != ERROR_INVALID_PARAMETER)
            die("null output");
        printf("null-output %u invalid-parameter=1 stack=0\n", i);
    }
    for (i = 2; i <= 3; ++i) {
        struct guarded g = {(uintptr_t)0x13579bdf, (PBYTE)(uintptr_t)0x1234, (uintptr_t)0x2468ace0};
        if (call_get(f[1], (LPCWSTR)inaccessible, (int)i, &g.out) != ERROR_CALL_NOT_IMPLEMENTED || g.out)
            die("unimplemented level");
        guard_check(&g); printf("level %u not-implemented=1 null=1 stack=0\n", i);
    }
    len = lsa_domain(domain, COUNT(domain));
    for (i = 0; i < 12; ++i) {
        static const WCHAR remote[] = L"\\\\nonexistent.invalid";
        LPCWSTR server = i % 3 == 0 ? NULL : i % 3 == 1 ? remote : (LPCWSTR)inaccessible;
        struct guarded g = {(uintptr_t)0x13579bdf, (PBYTE)(uintptr_t)0x1234, (uintptr_t)0x2468ace0};
        DSROLE_PRIMARY_DOMAIN_INFO_BASIC *b; GUID zero = {0}; SIZE_T expected;
        if (call_get(f[1], server, 1, &g.out) != ERROR_SUCCESS || !g.out) die("basic result");
        guard_check(&g); b = (DSROLE_PRIMARY_DOMAIN_INFO_BASIC *)g.out;
        expected = sizeof(*b) + (len + 1) * sizeof(WCHAR);
        if (b->MachineRole != DsRole_RoleStandaloneWorkstation || b->Flags ||
            b->DomainNameFlat != (WCHAR *)(g.out + sizeof(*b)) || b->DomainNameDns ||
            b->DomainForestName || memcmp(&b->DomainGuid, &zero, sizeof(zero)) ||
            memcmp(b->DomainNameFlat, domain, (len + 1) * sizeof(WCHAR)) ||
            lstrlenW(b->DomainNameFlat) != (int)len ||
            !HeapValidate(GetProcessHeap(), 0, g.out) || HeapSize(GetProcessHeap(), 0, g.out) != expected)
            die("basic layout/content/heap");
        call_free(f[0], g.out);
        if (HeapValidate(GetProcessHeap(), 0, g.out)) die("free did not release process heap block");
        printf("basic %u lsa=1 len=1 offset=1 zero=1 heap=1 free=1 stack=0\n", i);
    }
    SetLastError(0x12345678); HeapFree(GetProcessHeap(), 0, NULL); error_control = GetLastError();
    SetLastError(0x12345678); call_free(f[0], NULL); error_actual = GetLastError();
    if (error_actual != error_control) die("null free must match HeapFree");
    puts("free-null matches-process-heap=1 stack=0");
    fault_cases(module, f);
    seh_cases(module, f);
    if (!VirtualFree(inaccessible, 0, MEM_RELEASE) || !FreeLibrary(module)) die("cleanup");
    if (GetModuleHandleA("dsrole.dll")) die("module still loaded");
    module = LoadLibraryA(argv[2]);
    if (!module || !FreeLibrary(module) || GetModuleHandleA("dsrole.dll")) die("reload");
    puts("loader reload=1");
    return 0;
}
