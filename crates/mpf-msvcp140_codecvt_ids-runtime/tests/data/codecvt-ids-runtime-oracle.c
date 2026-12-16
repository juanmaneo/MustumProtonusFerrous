/* Independent Wine 11.22 msvcp140_codecvt_ids probe; no import library, no
 * addresses in the trace. Builtin and native candidates must print identical
 * stdout. stderr carries only the loaded module path. */
#include <windows.h>
#include <intrin.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define MODULE_NAME "msvcp140_codecvt_ids.dll"

static const char *const names[4] = {
    "?id@?$codecvt@_SDU_Mbstatet@@@std@@2V0locale@2@A",
    "?id@?$codecvt@_S_QU_Mbstatet@@@std@@2V0locale@2@A",
    "?id@?$codecvt@_UDU_Mbstatet@@@std@@2V0locale@2@A",
    "?id@?$codecvt@_U_QU_Mbstatet@@@std@@2V0locale@2@A",
};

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
static BOOL __cdecl wrong_pop(void *a, void *b, void *c)
{ (void)a; (void)b; (void)c; return TRUE; }
#endif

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

static volatile size_t **objects(HMODULE module, int print)
{
    static volatile size_t *ids[4];
    static const char *absent[] = {
        "codecvt_char16_id", "codecvt_char16_char8_id", "codecvt_char32_id",
        "codecvt_char32_char8_id", "mpf_codecvt_char16_id", "mpf_codecvt_char32_char8_id",
        "_codecvt_char16_id", "DllMain", "DllMainCRTStartup", "_DllMainCRTStartup@12",
        "mpf_msvcp140_codecvt_ids_entry", "?ID@?$CODECVT@_SDU_MBSTATET@@@STD@@2V0LOCALE@2@A",
        "?id@?$codecvt@_SDU_Mbstatet@@@std@@2V0locale@2@", "NoSuchExport"};
    IMAGE_NT_HEADERS *nt = headers(module);
    IMAGE_DATA_DIRECTORY *dir = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    IMAGE_EXPORT_DIRECTORY *exp = image_rva(module, dir->VirtualAddress, sizeof(*exp));
    const DWORD *functions, *rvas;
    const WORD *ordinals;
    char name[64];
    unsigned i, j;
    if (dir->Size < sizeof(*exp)) die("export directory size");
    functions = image_rva(module, exp->AddressOfFunctions, 4 * sizeof(DWORD));
    rvas = image_rva(module, exp->AddressOfNames, 4 * sizeof(DWORD));
    ordinals = image_rva(module, exp->AddressOfNameOrdinals, 4 * sizeof(WORD));
    snprintf(name, sizeof(name), "%s", image_string(module, exp->Name));
    lower(name);
    if (print)
        printf("exports base=%lu functions=%lu names=%lu name=%s\n", (unsigned long)exp->Base,
               (unsigned long)exp->NumberOfFunctions, (unsigned long)exp->NumberOfNames, name);
    if (exp->Base != 1 || exp->NumberOfFunctions != 4 || exp->NumberOfNames != 4 || strcmp(name, MODULE_NAME))
        die("export directory shape");
    for (i = 0; i < 4; ++i) {
        const IMAGE_SECTION_HEADER *section;
        MEMORY_BASIC_INFORMATION info;
        FARPROC by_name, by_ordinal;
        DWORD rva = functions[ordinals[i]];
        if (strcmp(image_string(module, rvas[i]), names[i]) || ordinals[i] != i) die("export name/ordinal order");
        if (rva >= dir->VirtualAddress && rva - dir->VirtualAddress < dir->Size) die("unexpected forwarder");
        section = section_of(module, rva);
        if (sizeof(size_t) > section->VirtualAddress + section->Misc.VirtualSize - rva) die("object crosses section");
        by_name = GetProcAddress(module, names[i]);
        by_ordinal = GetProcAddress(module, MAKEINTRESOURCEA(i + 1));
        if (!by_name || by_name != by_ordinal || (unsigned char *)by_name != (unsigned char *)module + rva)
            die("name/ordinal resolution");
        if ((uintptr_t)by_name % sizeof(size_t)) die("unaligned object");
        ids[i] = (volatile size_t *)(void *)by_name;
        if (VirtualQuery((void *)ids[i], &info, sizeof(info)) != sizeof(info)) die("VirtualQuery object");
        if (print)
            printf("export %u %s section=%.8s chars=%08lx protect=%08lx\n", i + 1, names[i],
                   (const char *)section->Name, (unsigned long)section->Characteristics,
                   (unsigned long)info.Protect);
    }
    for (i = 0; i < 4; ++i)
        for (j = 0; j < 4; ++j)
            if (i != j && (uintptr_t)ids[i] < (uintptr_t)ids[j] + sizeof(size_t) &&
                (uintptr_t)ids[j] < (uintptr_t)ids[i] + sizeof(size_t))
                die("overlapping objects");
    for (i = 0; i < COUNT(absent); ++i)
        if (GetProcAddress(module, absent[i])) die("unexpected named export");
    if (GetProcAddress(module, MAKEINTRESOURCEA(5)) || GetProcAddress(module, MAKEINTRESOURCEA(65535)))
        die("unexpected ordinal");
    if (print) printf("objects width=%u disjoint=1 aligned=1 absent=%u\n", (unsigned)sizeof(size_t), (unsigned)COUNT(absent) + 2);
    return ids;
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
        if (++steps > 4096) die("loader list not terminated");
        struct ldr_entry *e = CONTAINING_RECORD(item, struct ldr_entry, load);
        if (e->base != module) continue;
        ++found;
        printf("ldr %s entry-matches=%d no-dll-calls=%d process-attached=%d image-dll=%d\n", label,
               (unsigned char *)e->entry == (unsigned char *)module + headers(module)->OptionalHeader.AddressOfEntryPoint,
               !!(e->flags & 0x00040000), !!(e->flags & 0x00080000), !!(e->flags & 0x00000004));
    }
    if (found != 1) die("loader entry");
}

struct thread_probe { volatile size_t *ids[4]; size_t seen[4]; HMODULE module, found; };

static DWORD WINAPI worker(void *parameter)
{
    struct thread_probe *probe = parameter;
    unsigned i;
    probe->found = GetModuleHandleA(MODULE_NAME);
    for (i = 0; i < 4; ++i) probe->seen[i] = *probe->ids[i];
    *probe->ids[3] = (size_t)0x5a5a5a5a;
    return 0;
}

static size_t pattern(unsigned i)
{
#ifdef _WIN64
    return (size_t)0x0123456789abcdefull ^ ((size_t)(i + 1) << 60) ^ (i + 1);
#else
    return (size_t)0x89abcdefu ^ ((size_t)(i + 1) << 28) ^ (i + 1);
#endif
}

static void print_values(const char *label, volatile size_t **ids)
{
    unsigned i;
    printf("values %s", label);
    for (i = 0; i < 4; ++i) printf(" %llx", (unsigned long long)*ids[i]);
    printf("\n");
}

static HMODULE load(const char *path)
{
    char actual[MAX_PATH];
    HMODULE module = LoadLibraryA(path);
    if (!module || !GetModuleFileNameA(module, actual, sizeof(actual))) die("load/path");
    fprintf(stderr, "loaded module: %s\n", actual);
    return module;
}

static void main_case(const char *path)
{
    volatile size_t *ids[4];
    struct thread_probe probe;
    HMODULE module, again;
    HANDLE thread;
    unsigned i;
    int same;

    if (GetModuleHandleA(MODULE_NAME)) die("module preloaded");
    module = load(path);
    metadata(module);
    memcpy((void *)ids, (const void *)objects(module, 1), sizeof(ids));
    loader_state(module, "attach");
    print_values("initial", ids);
    for (i = 0; i < 4; ++i) {
        unsigned k;
        *ids[i] = pattern(i);
        for (k = 0; k < 4; ++k)
            if (*ids[k] != (k <= i ? pattern(k) : 0)) die("independent write");
    }
    print_values("written", ids);
    again = LoadLibraryA(path);
    same = again == module && objects(again, 0)[0] == ids[0];
    for (i = 0; i < 4; ++i) same &= *ids[i] == pattern(i);
    if (!FreeLibrary(again)) die("free repeat");
    for (i = 0; i < 4; ++i) same &= *ids[i] == pattern(i);
    same &= GetModuleHandleA(MODULE_NAME) == module;
    printf("repeat same-handle-and-storage=%d\n", same);

    /* Thread attach/detach notifications are disabled; the thread shares storage. */
    memset(&probe, 0, sizeof(probe));
    memcpy((void *)probe.ids, (const void *)ids, sizeof(probe.ids));
    probe.module = module;
    thread = CreateThread(NULL, 0, worker, &probe, 0, NULL);
    if (!thread || WaitForSingleObject(thread, 10000) != WAIT_OBJECT_0 || !CloseHandle(thread))
        die("thread");
    same = probe.found == module;
    for (i = 0; i < 4; ++i) same &= probe.seen[i] == pattern(i);
    printf("thread same-module-and-values=%d write-visible=%d\n", same, *ids[3] == (size_t)0x5a5a5a5a);
    loader_state(module, "after-thread");

    /* A real unload discards the image; a reload starts from zero again. */
    if (!FreeLibrary(module)) die("free");
    printf("unload gone=%d\n", GetModuleHandleA(MODULE_NAME) == NULL);
    module = load(path);
    memcpy((void *)ids, (const void *)objects(module, 0), sizeof(ids));
    loader_state(module, "reload");
    print_values("reloaded", ids);
    for (i = 0; i < 4; ++i) *ids[i] = pattern(3 - i);
    print_values("rewritten", ids);
    if (!FreeLibrary(module)) die("final free");
    printf("final gone=%d\n", GetModuleHandleA(MODULE_NAME) == NULL);
}

/* Synthetic entry calls with DisableThreadLibraryCalls hooked through the IAT.
 * Each case runs in a disposable process that is terminated afterwards. */
static unsigned disable_calls;
static HMODULE disable_module;
static BOOL disable_result;

static BOOL WINAPI record_disable(HMODULE module)
{
    ++disable_calls;
    disable_module = module;
    return disable_result;
}

static ULONG_PTR *disable_slot(HMODULE module)
{
    IMAGE_DATA_DIRECTORY dir = headers(module)->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    IMAGE_IMPORT_DESCRIPTOR *imp = image_rva(module, dir.VirtualAddress, dir.Size);
    ULONG_PTR *found = NULL;
    unsigned i, j;
    for (i = 0; i < dir.Size / sizeof(*imp) && imp[i].Name; ++i) {
        IMAGE_THUNK_DATA *names_table, *slots;
        if (_stricmp(image_string(module, imp[i].Name), "kernel32.dll")) continue;
        names_table = image_rva(module, imp[i].OriginalFirstThunk, sizeof(*names_table));
        slots = image_rva(module, imp[i].FirstThunk, sizeof(*slots));
        for (j = 0; names_table[j].u1.AddressOfData; ++j) {
            if (IMAGE_SNAP_BY_ORDINAL(names_table[j].u1.Ordinal)) continue;
            if (strcmp(image_string(module, (SIZE_T)names_table[j].u1.AddressOfData + sizeof(WORD)),
                       "DisableThreadLibraryCalls")) continue;
            if (found) die("ambiguous IAT slot");
            found = &slots[j].u1.Function;
        }
    }
    if (!found || *found != (ULONG_PTR)GetProcAddress(GetModuleHandleA("kernel32.dll"), "DisableThreadLibraryCalls"))
        die("DisableThreadLibraryCalls IAT slot");
    return found;
}

static void write_slot(ULONG_PTR *slot, ULONG_PTR value)
{
    DWORD old, ignored;
    if (!VirtualProtect(slot, sizeof(*slot), PAGE_READWRITE, &old)) die("unprotect IAT");
    *slot = value;
    if (!VirtualProtect(slot, sizeof(*slot), old, &ignored)) die("restore IAT protection");
}

static void entry_case(const char *path, DWORD reason, BOOL hook_result, BOOL reserved_value)
{
    HMODULE module = load(path);
    IMAGE_NT_HEADERS *nt = headers(module);
    void *entry_address = image_rva(module, nt->OptionalHeader.AddressOfEntryPoint, 1);
    void *reserved = (void *)(uintptr_t)reserved_value;
    volatile size_t **ids = objects(module, 0);
    ULONG_PTR *slot = disable_slot(module), original = *slot;
    LONG result, delta = 0;
    unsigned i;
    int untouched = 1, module_ok;
    if (!(section_of(module, nt->OptionalHeader.AddressOfEntryPoint)->Characteristics & IMAGE_SCN_MEM_EXECUTE))
        die("entry not executable");
    for (i = 0; i < 4; ++i) *ids[i] = pattern(i);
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
    for (i = 0; i < 4; ++i) untouched &= *ids[i] == pattern(i);
    module_ok = reason == DLL_PROCESS_ATTACH ? disable_module == module : disable_module == (HMODULE)(uintptr_t)1;
    printf("entry reason=%08lx hook=%d reserved=%d result=%ld calls=%u module=%d stack=%ld storage-untouched=%d restored=%d\n",
           (unsigned long)reason, hook_result, reserved_value, (long)result, disable_calls, module_ok,
           (long)delta, untouched, *slot == original);
    fflush(NULL);
    TerminateProcess(GetCurrentProcess(), 0);
    for (;;) { }
}

int main(int argc, char **argv)
{
#ifndef _WIN64
    {
        struct call_frame c = {0};
        BOOL (__cdecl *bad)(void *, void *, void *) = wrong_pop;
        memcpy(&c.fn, &bad, sizeof(c.fn)); c.count = 3; stack_call(&c);
        if (c.delta != 12) die("stack negative control");
    }
#endif
    if (argc == 3 && !strcmp(argv[1], "--main")) {
        main_case(argv[2]);
        return 0;
    }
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
