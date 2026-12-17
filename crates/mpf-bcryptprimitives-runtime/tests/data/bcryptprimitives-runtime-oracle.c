/* Independent Wine 11.22 bcryptprimitives probe; no import library, no
 * addresses or random bytes in the trace. Builtin and native candidates must
 * print identical stdout. stderr carries only loaded-module paths. */
#include <windows.h>
#include <intrin.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define MODULE_NAME "bcryptprimitives.dll"

typedef BOOL (WINAPI *prng_fn)(BYTE *, SIZE_T);

static void die(const char *message)
{
    fprintf(stderr, "probe failure: %s last-error=%lu\n", message, (unsigned long)GetLastError());
    fflush(NULL);
    ExitProcess(90);
}

#ifndef _WIN64
/* EBP-anchored call so a callee with the wrong stack pop is measured. */
struct call_frame { FARPROC fn; void *arg[3]; unsigned count; LONG result, delta; };
void __cdecl stack_call(struct call_frame *frame);
__asm__(
    ".text\n.globl _stack_call\n.def _stack_call; .scl 2; .type 32; .endef\n"
    "_stack_call:\n push %ebp\n mov %esp,%ebp\n push %ebx\n push %esi\n push %edi\n sub $4,%esp\n"
    "mov 8(%ebp),%edx\n cmpl $3,16(%edx)\n jb 1f\n push 12(%edx)\n"
    "1: cmpl $2,16(%edx)\n jb 2f\n push 8(%edx)\n"
    "2: cmpl $1,16(%edx)\n jb 3f\n push 4(%edx)\n"
    "3: call *(%edx)\n"
    "mov 8(%ebp),%edx\n mov %eax,20(%edx)\n lea -16(%ebp),%ecx\n sub %esp,%ecx\n mov %ecx,24(%edx)\n"
    "lea -12(%ebp),%esp\n pop %edi\n pop %esi\n pop %ebx\n pop %ebp\n ret\n");
static BOOL __cdecl wrong_pop(void *a, void *b)
{ (void)a; (void)b; return TRUE; }
#endif

static FARPROC prng;

/* Calls ProcessPrng; on x86 also reports the residual stack delta. */
static LONG call_prng(void *data, SIZE_T size, LONG *delta)
{
    *delta = 0;
#ifdef _WIN64
    {
        prng_fn fn;
        memcpy(&fn, &prng, sizeof(fn));
        return fn(data, size);
    }
#else
    {
        struct call_frame c = {0};
        c.fn = prng; c.arg[0] = data; c.arg[1] = (void *)(uintptr_t)size; c.count = 2;
        stack_call(&c);
        *delta = c.delta;
        return c.result;
    }
#endif
}

static IMAGE_NT_HEADERS *headers(HMODULE module)
{
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)module;
    IMAGE_NT_HEADERS *nt;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew <= 0 || dos->e_lfanew > 0x100000)
        die("DOS header");
    nt = (IMAGE_NT_HEADERS *)((unsigned char *)module + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE || nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR_MAGIC ||
        nt->OptionalHeader.NumberOfRvaAndSizes <= IMAGE_DIRECTORY_ENTRY_TLS)
        die("PE header");
    return nt;
}

static void *image_rva(HMODULE module, SIZE_T rva, SIZE_T length)
{
    SIZE_T size = headers(module)->OptionalHeader.SizeOfImage;
    if (!rva || rva >= size || length > size - rva) die("RVA outside image");
    return (unsigned char *)module + rva;
}

static const char *image_string(HMODULE module, SIZE_T rva)
{
    SIZE_T size = headers(module)->OptionalHeader.SizeOfImage;
    const char *s = image_rva(module, rva, 1);
    if (!memchr(s, 0, size - rva)) die("unterminated image string");
    return s;
}

static const IMAGE_SECTION_HEADER *section_of(HMODULE module, SIZE_T rva)
{
    IMAGE_NT_HEADERS *nt = headers(module);
    IMAGE_SECTION_HEADER *s = IMAGE_FIRST_SECTION(nt);
    const IMAGE_SECTION_HEADER *found = NULL;
    unsigned i;
    for (i = 0; i < nt->FileHeader.NumberOfSections; ++i) {
        SIZE_T start = s[i].VirtualAddress, size = s[i].Misc.VirtualSize;
        if (rva >= start && rva - start < size) {
            if (found) die("overlapping sections");
            found = &s[i];
        }
    }
    if (!found) die("RVA outside sections");
    return found;
}

static void lower(char *s)
{
    for (; *s; ++s) if (*s >= 'A' && *s <= 'Z') *s += 'a' - 'A';
}

static FARPROC exports(HMODULE module, int print)
{
    static const char *absent[] = {
        "processprng", "PROCESSPRNG", "ProcessPrng@8", "_ProcessPrng@8", "mpf_ProcessPrng",
        "mpf_ProcessPrng@8", "DllMain", "DllMainCRTStartup", "mpf_bcryptprimitives_entry",
        "RtlGenRandom", "SystemFunction036", "BCryptGenRandom", "NoSuchExport"};
    IMAGE_NT_HEADERS *nt = headers(module);
    IMAGE_DATA_DIRECTORY *dir = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    IMAGE_EXPORT_DIRECTORY *exp = image_rva(module, dir->VirtualAddress, sizeof(*exp));
    const DWORD *functions, *names;
    const WORD *ordinals;
    FARPROC by_name, by_ordinal;
    char name[64];
    DWORD rva;
    unsigned i;
    if (dir->Size < sizeof(*exp)) die("export directory size");
    functions = image_rva(module, exp->AddressOfFunctions, sizeof(DWORD));
    names = image_rva(module, exp->AddressOfNames, sizeof(DWORD));
    ordinals = image_rva(module, exp->AddressOfNameOrdinals, sizeof(WORD));
    snprintf(name, sizeof(name), "%s", image_string(module, exp->Name));
    lower(name);
    if (exp->Base != 1 || exp->NumberOfFunctions != 1 || exp->NumberOfNames != 1 || strcmp(name, MODULE_NAME))
        die("export directory shape");
    if (strcmp(image_string(module, names[0]), "ProcessPrng") || ordinals[0] != 0) die("export name/ordinal order");
    rva = functions[0];
    if (rva >= dir->VirtualAddress && rva - dir->VirtualAddress < dir->Size) die("unexpected forwarder");
    by_name = GetProcAddress(module, "ProcessPrng");
    by_ordinal = GetProcAddress(module, MAKEINTRESOURCEA(1));
    if (!by_name || by_name != by_ordinal || (unsigned char *)by_name != (unsigned char *)module + rva)
        die("name/ordinal resolution");
    for (i = 0; i < COUNT(absent); ++i)
        if (GetProcAddress(module, absent[i])) die("unexpected named export");
    if (GetProcAddress(module, MAKEINTRESOURCEA(2)) || GetProcAddress(module, MAKEINTRESOURCEA(65535)))
        die("unexpected ordinal");
    if (print) {
        printf("exports base=1 functions=1 names=1 name=%s\n", name);
        printf("export 1 ProcessPrng executable=%d absent=%u\n",
               !!(section_of(module, rva)->Characteristics & IMAGE_SCN_MEM_EXECUTE), (unsigned)COUNT(absent) + 2);
    }
    return by_name;
}

static void metadata(HMODULE module)
{
    IMAGE_NT_HEADERS *nt = headers(module);
    IMAGE_DATA_DIRECTORY *dirs = nt->OptionalHeader.DataDirectory;
    IMAGE_IMPORT_DESCRIPTOR *imp;
    unsigned i, dlls = 0;
    printf("header machine=%04x characteristics=%04x subsystem=%u subsystem-version=%u.%u os-version=%u.%u dll-characteristics=%04x entry=%d\n",
           nt->FileHeader.Machine, nt->FileHeader.Characteristics, nt->OptionalHeader.Subsystem,
           nt->OptionalHeader.MajorSubsystemVersion, nt->OptionalHeader.MinorSubsystemVersion,
           nt->OptionalHeader.MajorOperatingSystemVersion, nt->OptionalHeader.MinorOperatingSystemVersion,
           nt->OptionalHeader.DllCharacteristics, nt->OptionalHeader.AddressOfEntryPoint != 0);
    printf("directories resource=%lu tls=%lu\n", (unsigned long)dirs[IMAGE_DIRECTORY_ENTRY_RESOURCE].Size,
           (unsigned long)dirs[IMAGE_DIRECTORY_ENTRY_TLS].Size);
    if (dirs[IMAGE_DIRECTORY_ENTRY_IMPORT].Size < sizeof(*imp)) die("import directory");
    imp = image_rva(module, dirs[IMAGE_DIRECTORY_ENTRY_IMPORT].VirtualAddress, dirs[IMAGE_DIRECTORY_ENTRY_IMPORT].Size);
    for (i = 0; i < dirs[IMAGE_DIRECTORY_ENTRY_IMPORT].Size / sizeof(*imp); ++i) {
        IMAGE_THUNK_DATA *names_table, *slots;
        char dll[64];
        unsigned j;
        if (!imp[i].Name && !imp[i].FirstThunk && !imp[i].OriginalFirstThunk) break;
        if (!imp[i].Name || !imp[i].FirstThunk || !imp[i].OriginalFirstThunk) die("import descriptor");
        snprintf(dll, sizeof(dll), "%s", image_string(module, imp[i].Name));
        lower(dll);
        ++dlls;
        names_table = image_rva(module, imp[i].OriginalFirstThunk, sizeof(*names_table));
        slots = image_rva(module, imp[i].FirstThunk, sizeof(*slots));
        for (j = 0; names_table[j].u1.AddressOfData; ++j) {
            if (IMAGE_SNAP_BY_ORDINAL(names_table[j].u1.Ordinal)) {
                printf("import %s!#%u\n", dll, (unsigned)IMAGE_ORDINAL(names_table[j].u1.Ordinal));
            } else {
                const char *fn = image_string(module, (SIZE_T)names_table[j].u1.AddressOfData + sizeof(WORD));
                FARPROC expected = GetProcAddress(GetModuleHandleA(dll), fn);
                printf("import %s!%s resolved=%d\n", dll, fn, expected && (ULONG_PTR)expected == slots[j].u1.Function);
            }
        }
    }
    printf("imports dlls=%u\n", dlls);
}

struct ldr_entry {
    LIST_ENTRY load, memory, init;
    void *base, *entry;
    ULONG size;
    struct { USHORT length, maximum; WCHAR *buffer; } full, name;
    ULONG flags;
};

static void loader_state(HMODULE module, const char *label)
{
    void **peb;
    LIST_ENTRY *head, *item;
    int found = 0;
    unsigned steps = 0;
#ifdef _WIN64
    peb = (void **)__readgsqword(0x60);
#else
    peb = (void **)__readfsdword(0x30);
#endif
    /* PEB.Ldr, then PEB_LDR_DATA.InLoadOrderModuleList (after Length, Initialized, SsHandle). */
    head = (LIST_ENTRY *)((unsigned char *)peb[3] + 8 + sizeof(void *));
    for (item = head->Flink; item != head; item = item->Flink) {
        struct ldr_entry *e = CONTAINING_RECORD(item, struct ldr_entry, load);
        if (++steps > 4096) die("loader list not terminated");
        if (e->base != module) continue;
        ++found;
        printf("ldr %s entry-matches=%d no-dll-calls=%d process-attached=%d image-dll=%d\n", label,
               (unsigned char *)e->entry == (unsigned char *)module + headers(module)->OptionalHeader.AddressOfEntryPoint,
               !!(e->flags & 0x00040000), !!(e->flags & 0x00080000), !!(e->flags & 0x00000004));
    }
    if (found != 1) die("loader entry");
}

static HMODULE load(const char *path)
{
    char actual[MAX_PATH];
    HMODULE module = LoadLibraryA(path);
    if (!module || !GetModuleFileNameA(module, actual, sizeof(actual))) die("load/path");
    fprintf(stderr, "loaded module: %s\n", actual);
    return module;
}

/* Real backend: guard bytes, last error, stack and fill checks; no random bytes printed. */
static void real_calls(void)
{
    static const SIZE_T sizes[] = {0, 1, 2, 3, 15, 16, 17, 31, 64, 4095, 4096, 65539};
    static unsigned char buffer[65539 + 64], first[64];
    unsigned i;
    for (i = 0; i < COUNT(sizes); ++i) {
        SIZE_T size = sizes[i], j, distinct = 0;
        unsigned seen[256] = {0};
        LONG delta, result;
        DWORD seed = 0x1234 + i, error;
        int guards = 1;
        memset(buffer, 0xa5, sizeof(buffer));
        SetLastError(seed);
        result = call_prng(buffer + 32, size, &delta);
        error = GetLastError();
        for (j = 0; j < 32; ++j) guards &= buffer[j] == 0xa5 && buffer[32 + size + j] == 0xa5;
        for (j = 0; j < size; ++j) if (!seen[buffer[32 + j]]++) ++distinct;
        /* For >= 64 bytes, at least 8 distinct byte values is essentially certain. */
        printf("call size=%lu result=%ld error-kept=%d guards=%d stack=%ld zero-untouched=%d random=%d\n",
               (unsigned long)size, (long)result, error == seed, guards, (long)delta,
               size ? 1 : buffer[32] == 0xa5, size >= 64 ? distinct >= 8 : 1);
        if (size == 64) memcpy(first, buffer + 32, 64);
    }
    {
        LONG delta;
        memset(buffer, 0xa5, sizeof(buffer));
        call_prng(buffer, 64, &delta);
        printf("repeat-differs=%d\n", memcmp(first, buffer, 64) != 0);
    }
}

static void main_case(const char *path)
{
    HMODULE module, again;
    if (GetModuleHandleA(MODULE_NAME)) die("module preloaded");
    module = load(path);
    metadata(module);
    prng = exports(module, 1);
    loader_state(module, "attach");
    real_calls();
    again = LoadLibraryA(path);
    printf("repeat same-handle=%d\n", again == module && exports(again, 0) == prng);
    if (!FreeLibrary(again)) die("free repeat");
    if (!FreeLibrary(module)) die("free");
    printf("unload gone=%d\n", GetModuleHandleA(MODULE_NAME) == NULL);
    module = load(path);
    prng = exports(module, 0);
    loader_state(module, "reload");
    {
        static unsigned char buffer[96];
        LONG delta, result;
        unsigned j, guards = 1;
        memset(buffer, 0xa5, sizeof(buffer));
        result = call_prng(buffer + 16, 64, &delta);
        for (j = 0; j < 16; ++j) guards &= buffer[j] == 0xa5 && buffer[80 + j] == 0xa5;
        printf("reload call result=%ld guards=%u stack=%ld\n", (long)result, guards, (long)delta);
    }
    if (!FreeLibrary(module)) die("final free");
    printf("final gone=%d\n", GetModuleHandleA(MODULE_NAME) == NULL);
}

/* IAT slot helpers shared by entry and backend hooks. */
static ULONG_PTR *import_slot(HMODULE module, const char *dll_name, const char *function)
{
    IMAGE_DATA_DIRECTORY dir = headers(module)->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    IMAGE_IMPORT_DESCRIPTOR *imp = image_rva(module, dir.VirtualAddress, dir.Size);
    ULONG_PTR *found = NULL;
    unsigned i, j;
    for (i = 0; i < dir.Size / sizeof(*imp) && imp[i].Name; ++i) {
        IMAGE_THUNK_DATA *names_table, *slots;
        if (_stricmp(image_string(module, imp[i].Name), dll_name)) continue;
        names_table = image_rva(module, imp[i].OriginalFirstThunk, sizeof(*names_table));
        slots = image_rva(module, imp[i].FirstThunk, sizeof(*slots));
        for (j = 0; names_table[j].u1.AddressOfData; ++j) {
            if (IMAGE_SNAP_BY_ORDINAL(names_table[j].u1.Ordinal)) continue;
            if (strcmp(image_string(module, (SIZE_T)names_table[j].u1.AddressOfData + sizeof(WORD)), function))
                continue;
            if (found) die("ambiguous IAT slot");
            found = &slots[j].u1.Function;
        }
    }
    if (!found || *found != (ULONG_PTR)GetProcAddress(GetModuleHandleA(dll_name), function))
        die("IAT slot");
    return found;
}

static void write_slot(ULONG_PTR *slot, ULONG_PTR value)
{
    DWORD old, ignored;
    if (!VirtualProtect(slot, sizeof(*slot), PAGE_READWRITE, &old)) die("unprotect IAT");
    *slot = value;
    if (!VirtualProtect(slot, sizeof(*slot), old, &ignored)) die("restore IAT protection");
}

/* Backend hook: records (offset from base, length) and returns full 32-bit
 * EAX values; BOOLEAN callers must look only at the low byte. */
static unsigned random_calls;
static uintptr_t random_base;
static uintptr_t random_offset[4];
static ULONG random_length[4];
static ULONG random_results[4];
static DWORD random_error;

static ULONG WINAPI record_random(void *data, ULONG length)
{
    if (random_calls < COUNT(random_offset)) {
        random_offset[random_calls] = (uintptr_t)data - random_base;
        random_length[random_calls] = length;
    }
    if (random_error) SetLastError(random_error);
    return random_results[random_calls++ % COUNT(random_results)];
}

static void hook_case(const char *path, const char *name)
{
    struct hook_spec { const char *name; SIZE_T size; ULONG results[4]; DWORD error; } specs[] = {
        {"zero", 0, {1}, 0},
        {"one", 16, {1}, 0},
        {"false", 16, {0}, 0},
        {"low-byte-zero", 16, {0x100}, 0},
        {"low-byte-one", 16, {0xffffff01}, 0},
        {"last-error", 16, {1}, 0xbeef},
        {"last-error-false", 16, {0}, 0xbeef},
        {"ulong-max", (SIZE_T)0xffffffffu, {1}, 0},
#ifdef _WIN64
        {"split", (SIZE_T)0x100000005ull, {1, 1}, 0},
        {"split-exact", (SIZE_T)0x1fffffffeull, {1, 1}, 0},
        {"split-second-false", (SIZE_T)0x100000001ull, {1, 0}, 0},
        {"split-first-false", (SIZE_T)0x100000001ull, {0, 1}, 0},
#endif
    };
    const struct hook_spec *spec = NULL;
    HMODULE module = load(path);
    ULONG_PTR *slot, original;
    LONG result, delta;
    DWORD error;
    unsigned i;
    for (i = 0; i < COUNT(specs); ++i) if (!strcmp(specs[i].name, name)) spec = &specs[i];
    if (!spec) die("unknown hook case");
    prng = exports(module, 0);
    slot = import_slot(module, "advapi32.dll", "SystemFunction036");
    original = *slot;
    memcpy(random_results, spec->results, sizeof(random_results));
    random_error = spec->error;
    /* The hook never dereferences the pointer, so an unmapped base is fine. */
    random_base = (uintptr_t)0x10000;
    write_slot(slot, (ULONG_PTR)record_random);
    SetLastError(0x4321);
    result = call_prng((void *)random_base, spec->size, &delta);
    error = GetLastError();
    write_slot(slot, original);
    printf("hook %s result=%ld calls=%u stack=%ld error=%lx restored=%d", name, (long)result, random_calls,
           (long)delta, (unsigned long)error, *slot == original);
    for (i = 0; i < random_calls && i < COUNT(random_offset); ++i)
        printf(" [%llx,%lx]", (unsigned long long)random_offset[i], (unsigned long)random_length[i]);
    printf("\n");
    fflush(NULL);
    TerminateProcess(GetCurrentProcess(), 0);
}

/* Invalid buffers reach the real backend; report the outcome, not addresses. */
static LONG WINAPI fault_filter(EXCEPTION_POINTERS *info)
{
    printf("fault exception=%08lx\n", (unsigned long)info->ExceptionRecord->ExceptionCode);
    fflush(NULL);
    TerminateProcess(GetCurrentProcess(), 77);
    return EXCEPTION_EXECUTE_HANDLER;
}

static void fault_case(const char *path, const char *kind)
{
    HMODULE module = load(path);
    void *data;
    LONG result, delta;
    DWORD old;
    prng = exports(module, 0);
    if (!strcmp(kind, "null")) data = NULL;
    else {
        data = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
        if (!data) die("VirtualAlloc");
        if (!VirtualProtect(data, 4096, !strcmp(kind, "noaccess") ? PAGE_NOACCESS : PAGE_READONLY, &old))
            die("VirtualProtect");
    }
    SetUnhandledExceptionFilter(fault_filter);
    SetLastError(0x4321);
    result = call_prng(data, 16, &delta);
    printf("fault %s returned result=%ld stack=%ld error-kept=%d\n", kind, (long)result, (long)delta,
           GetLastError() == 0x4321);
    fflush(NULL);
    TerminateProcess(GetCurrentProcess(), 0);
}

/* Synthetic entry calls with DisableThreadLibraryCalls hooked through the IAT. */
static unsigned disable_calls;
static HMODULE disable_module;
static BOOL disable_result;

static BOOL WINAPI record_disable(HMODULE module)
{
    ++disable_calls;
    disable_module = module;
    return disable_result;
}

static void entry_case(const char *path, DWORD reason, BOOL hook_result, BOOL reserved_value)
{
    HMODULE module = load(path);
    IMAGE_NT_HEADERS *nt = headers(module);
    void *entry_address = image_rva(module, nt->OptionalHeader.AddressOfEntryPoint, 1);
    void *reserved = (void *)(uintptr_t)reserved_value;
    ULONG_PTR *slot = import_slot(module, "kernel32.dll", "DisableThreadLibraryCalls"), original = *slot;
    LONG result, delta = 0;
    int module_ok;
    if (!(section_of(module, nt->OptionalHeader.AddressOfEntryPoint)->Characteristics & IMAGE_SCN_MEM_EXECUTE))
        die("entry not executable");
    disable_calls = 0; disable_module = (HMODULE)(uintptr_t)1; disable_result = hook_result;
    write_slot(slot, (ULONG_PTR)record_disable);
#ifdef _WIN64
    {
        BOOL (WINAPI *entry)(HINSTANCE, DWORD, void *);
        memcpy(&entry, &entry_address, sizeof(entry));
        result = entry(module, reason, reserved);
    }
#else
    {
        struct call_frame c = {0};
        memcpy(&c.fn, &entry_address, sizeof(c.fn));
        c.arg[0] = module; c.arg[1] = (void *)(uintptr_t)reason; c.arg[2] = reserved;
        c.count = 3; stack_call(&c); result = c.result; delta = c.delta;
    }
#endif
    write_slot(slot, original);
    module_ok = reason == DLL_PROCESS_ATTACH ? disable_module == module : disable_module == (HMODULE)(uintptr_t)1;
    printf("entry reason=%08lx hook=%d reserved=%d result=%ld calls=%u module=%d stack=%ld restored=%d\n",
           (unsigned long)reason, hook_result, reserved_value, (long)result, disable_calls, module_ok,
           (long)delta, *slot == original);
    fflush(NULL);
    TerminateProcess(GetCurrentProcess(), 0);
}

int main(int argc, char **argv)
{
#ifndef _WIN64
    {
        struct call_frame c = {0};
        BOOL (__cdecl *bad)(void *, void *) = wrong_pop;
        memcpy(&c.fn, &bad, sizeof(c.fn)); c.count = 2; stack_call(&c);
        if (c.delta != 8) die("stack negative control");
    }
#endif
    if (argc == 3 && !strcmp(argv[1], "--main")) {
        main_case(argv[2]);
        return 0;
    }
    if (argc == 4 && !strcmp(argv[1], "--hook")) hook_case(argv[2], argv[3]);
    if (argc == 4 && !strcmp(argv[1], "--fault")) fault_case(argv[2], argv[3]);
    if (argc == 6 && !strcmp(argv[1], "--entry")) {
        char *end;
        unsigned long reason = strtoul(argv[3], &end, 16);
        if (*end || strlen(argv[3]) != 8 || (strcmp(argv[4], "0") && strcmp(argv[4], "1")) ||
            (strcmp(argv[5], "0") && strcmp(argv[5], "1"))) die("invalid entry case");
        entry_case(argv[2], (DWORD)reason, argv[4][0] == '1', argv[5][0] == '1');
    }
    die("usage");
    return 1;
}
