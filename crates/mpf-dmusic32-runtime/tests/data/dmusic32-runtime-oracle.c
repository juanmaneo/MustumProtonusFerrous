/* Independent Wine 11.22 dmusic32 ABI probe. No dmusic32 import library. */
#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
typedef HRESULT (WINAPI *create_fn)(void *, void *, void *);
typedef HRESULT (WINAPI *enum_fn)(void *, void *);

#ifndef _WIN64
/* Use an EBP anchored frame so even a cdecl callee with the wrong stack pop can
 * be measured and recovered. The negative control is a real cdecl function. */
struct call_frame { FARPROC fn; void *arg[3]; unsigned count; LONG result, delta; };
void __cdecl stack_call(struct call_frame *frame);
__asm__(
    ".text\n.globl _stack_call\n.def _stack_call; .scl 2; .type 32; .endef\n"
    "_stack_call:\n push %ebp\n mov %esp,%ebp\n push %ebx\n push %esi\n push %edi\n sub $4,%esp\n"
    "mov 8(%ebp),%edx\n cmpl $3,16(%edx)\n jne 1f\n push 12(%edx)\n"
    "1: push 8(%edx)\n push 4(%edx)\n call *(%edx)\n"
    "mov 8(%ebp),%edx\n mov %eax,20(%edx)\n lea -16(%ebp),%ecx\n sub %esp,%ecx\n mov %ecx,24(%edx)\n"
    "lea -12(%ebp),%esp\n pop %edi\n pop %esi\n pop %ebx\n pop %ebp\n ret\n");
static HRESULT __cdecl wrong_pop(void *a, void *b, void *c)
{ (void)a; (void)b; (void)c; return 0; }
#endif

static void die(const char *message)
{
    fprintf(stderr, "probe failure: %s last-error=%lu\n", message, (unsigned long)GetLastError());
    ExitProcess(90);
}

static void exports(HMODULE module, FARPROC *f)
{
    static const char *names[] = {"CreateCDirectMusicEmulatePort", "EnumLegacyDevices"};
    static const char *missing[] = {"createcdirectmusicemulateport", "enumlegacydevices",
        "_CreateCDirectMusicEmulatePort@12", "CreateCDirectMusicEmulatePort@12",
        "_EnumLegacyDevices@8", "EnumLegacyDevices@8", "NoSuchExport"};
    const unsigned char *base = (const unsigned char *)module;
    const IMAGE_DOS_HEADER *dos = (const IMAGE_DOS_HEADER *)base;
    const IMAGE_NT_HEADERS *nt = (const IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    const IMAGE_DATA_DIRECTORY *dir = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    const IMAGE_EXPORT_DIRECTORY *exp = (const IMAGE_EXPORT_DIRECTORY *)(base + dir->VirtualAddress);
    const DWORD *rvas = (const DWORD *)(base + exp->AddressOfNames);
    const WORD *indices = (const WORD *)(base + exp->AddressOfNameOrdinals);
    const DWORD *functions = (const DWORD *)(base + exp->AddressOfFunctions);
    unsigned i;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || nt->Signature != IMAGE_NT_SIGNATURE ||
        exp->Base != 1 || exp->NumberOfFunctions != 2 || exp->NumberOfNames != 2)
        die("export directory shape");
    for (i = 0; i < 2; ++i) {
        if (strcmp((const char *)base + rvas[i], names[i]) || indices[i] != i ||
            !functions[i] || (functions[i] >= dir->VirtualAddress &&
             functions[i] < dir->VirtualAddress + dir->Size)) die("PE name/ordinal/RVA");
        f[i] = GetProcAddress(module, names[i]);
        if (!f[i] || f[i] != GetProcAddress(module, MAKEINTRESOURCEA(i + 1)) ||
            (const unsigned char *)f[i] != base + functions[i]) die("name/ordinal resolution");
    }
    for (i = 0; i < COUNT(missing); ++i)
        if (GetProcAddress(module, missing[i])) die("unexpected named export");
    if (GetProcAddress(module, MAKEINTRESOURCEA(3)) ||
        GetProcAddress(module, MAKEINTRESOURCEA(65535))) die("unexpected ordinal");
    puts("exports base=1 functions=2 names=2 exact=1 absent=9");
}

/* The builtin PE entry includes CRT attach/detach processing, unlike its
 * unexported DllMain. Each synthetic call runs once in a disposable process;
 * the baseline's genuine loader lifecycle is never re-entered. */
static unsigned disable_calls;
static HMODULE disable_module;
static BOOL disable_result;

static BOOL WINAPI record_disable(HMODULE module)
{
    ++disable_calls;
    disable_module = module;
    return disable_result;
}

static void *image_rva(HMODULE module, SIZE_T image_size, SIZE_T rva, SIZE_T length)
{
    if (!rva || rva >= image_size || length > image_size - rva) die("RVA outside image");
    return (unsigned char *)module + rva;
}

static const char *image_string(HMODULE module, SIZE_T image_size, SIZE_T rva)
{
    const char *s = image_rva(module, image_size, rva, 1);
    if (!memchr(s, 0, image_size - rva)) die("unterminated image string");
    return s;
}

static ULONG_PTR *disable_slot(HMODULE module, const IMAGE_NT_HEADERS *nt)
{
    SIZE_T size = nt->OptionalHeader.SizeOfImage, i;
    IMAGE_DATA_DIRECTORY dir = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    IMAGE_IMPORT_DESCRIPTOR *imports = image_rva(module, size, dir.VirtualAddress, dir.Size);
    ULONG_PTR *found = NULL;
    int terminated = 0;
    if (dir.Size < sizeof(*imports)) die("missing import directory");
    for (i = 0; i < dir.Size / sizeof(*imports); ++i) {
        IMAGE_IMPORT_DESCRIPTOR *imp = &imports[i];
        SIZE_T j;
        if (!imp->Name && !imp->FirstThunk && !imp->OriginalFirstThunk) { terminated = 1; break; }
        if (!imp->Name || !imp->FirstThunk || !imp->OriginalFirstThunk) die("missing import names/thunks");
        if (_stricmp(image_string(module, size, imp->Name), "kernel32.dll")) continue;
        for (j = 0; j < size / sizeof(IMAGE_THUNK_DATA); ++j) {
            SIZE_T offset = j * sizeof(IMAGE_THUNK_DATA);
            IMAGE_THUNK_DATA *name, *slot;
            SIZE_T name_rva;
            if (offset > size || imp->OriginalFirstThunk > size - offset || imp->FirstThunk > size - offset)
                die("import thunk offset outside image");
            name = image_rva(module, size, (SIZE_T)imp->OriginalFirstThunk + offset, sizeof(*name));
            slot = image_rva(module, size, (SIZE_T)imp->FirstThunk + offset, sizeof(*slot));
            if (!name->u1.AddressOfData) break;
            if (IMAGE_SNAP_BY_ORDINAL(name->u1.Ordinal)) continue;
            name_rva = (SIZE_T)name->u1.AddressOfData;
            image_rva(module, size, name_rva, sizeof(WORD) + 1);
            if (!strcmp(image_string(module, size, name_rva + sizeof(WORD)), "DisableThreadLibraryCalls")) {
                if (found || (uintptr_t)&slot->u1.Function % sizeof(ULONG_PTR)) die("ambiguous or unaligned IAT slot");
                found = &slot->u1.Function;
            }
        }
        if (j == size / sizeof(IMAGE_THUNK_DATA)) die("unterminated import thunks");
    }
    if (!terminated || !found || !*found) die("DisableThreadLibraryCalls IAT slot unavailable");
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
    typedef BOOL (WINAPI *entry_fn)(HINSTANCE, DWORD, void *);
    HMODULE module = LoadLibraryA(path);
    IMAGE_DOS_HEADER *dos;
    IMAGE_NT_HEADERS *nt;
    IMAGE_SECTION_HEADER *sections;
    ULONG_PTR *slot, original, hook;
    MEMORY_BASIC_INFORMATION before, after;
    void *entry_address, *reserved = (void *)(uintptr_t)reserved_value;
    entry_fn entry;
    char actual[MAX_PATH];
    unsigned i;
    int executable = 0, control, module_ok, restored;
    LONG result, delta = 0;
    if (!module || !GetModuleFileNameA(module, actual, sizeof(actual))) die("entry load/path");
    fprintf(stderr, "loaded module: %s\n", actual);
    dos = (IMAGE_DOS_HEADER *)module;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew <= 0 || dos->e_lfanew > 0x100000)
        die("entry DOS header");
    nt = (IMAGE_NT_HEADERS *)((unsigned char *)module + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE || !nt->OptionalHeader.AddressOfEntryPoint ||
        nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR_MAGIC ||
        nt->OptionalHeader.NumberOfRvaAndSizes <= IMAGE_DIRECTORY_ENTRY_IMPORT)
        die("entry PE header");
    entry_address = image_rva(module, nt->OptionalHeader.SizeOfImage, nt->OptionalHeader.AddressOfEntryPoint, 1);
    sections = IMAGE_FIRST_SECTION(nt);
    if ((unsigned char *)sections < (unsigned char *)module ||
        (SIZE_T)((unsigned char *)sections - (unsigned char *)module) > nt->OptionalHeader.SizeOfImage ||
        nt->FileHeader.NumberOfSections > (nt->OptionalHeader.SizeOfImage -
            (SIZE_T)((unsigned char *)sections - (unsigned char *)module)) / sizeof(*sections))
        die("entry section table");
    for (i = 0; i < nt->FileHeader.NumberOfSections; ++i) {
        SIZE_T rva = nt->OptionalHeader.AddressOfEntryPoint, start = sections[i].VirtualAddress;
        if (rva >= start && rva - start < sections[i].Misc.VirtualSize &&
            (sections[i].Characteristics & IMAGE_SCN_MEM_EXECUTE)) ++executable;
    }
    if (executable != 1 || GetProcAddress(module, "DllMain")) die("entry section/export");
    slot = disable_slot(module, nt);
    original = *slot;
    if (original != (ULONG_PTR)GetProcAddress(GetModuleHandleA("kernel32.dll"), "DisableThreadLibraryCalls"))
        die("IAT slot is not resolved DisableThreadLibraryCalls");
    if (VirtualQuery(slot, &before, sizeof(before)) != sizeof(before)) die("query IAT protection");
    disable_calls = 0; disable_module = NULL; disable_result = hook_result;
    control = record_disable(module) == hook_result && disable_calls == 1 && disable_module == module;
    disable_calls = 0; disable_module = (HMODULE)(uintptr_t)1;
    hook = (ULONG_PTR)record_disable;
    write_slot(slot, hook);
    if (*slot != hook) die("IAT hook not installed");
#ifdef _WIN64
    memcpy(&entry, &entry_address, sizeof(entry));
    result = entry(module, reason, reserved);
#else
    {
        struct call_frame c = {0};
        memcpy(&c.fn, &entry_address, sizeof(c.fn));
        c.arg[0] = module; c.arg[1] = (void *)(uintptr_t)reason; c.arg[2] = reserved;
        c.count = 3; stack_call(&c); result = c.result; delta = c.delta;
    }
    (void)entry;
#endif
    write_slot(slot, original);
    restored = *slot == original && VirtualQuery(slot, &after, sizeof(after)) == sizeof(after) &&
        before.Protect == after.Protect;
    module_ok = reason == DLL_PROCESS_ATTACH ? disable_module == module : disable_module == (HMODULE)(uintptr_t)1;
    printf("entry reason=%08lx hook=%d reserved=%d result=%ld calls=%u module=%d stack=%ld control=%d restored=%d\n",
           (unsigned long)reason, hook_result, reserved_value, (long)result, disable_calls,
           module_ok, (long)delta, control, restored);
    fflush(NULL);
    /* Do not unload or run process-detach a second time after synthetic CRT
     * attach/detach. The separate baseline process performs normal lifecycle. */
    TerminateProcess(GetCurrentProcess(), 0);
    for (;;) { }
}

struct versions { unsigned count; };

static BOOL CALLBACK version_language(HMODULE module, LPCWSTR type, LPCWSTR name,
                                      WORD language, LONG_PTR parameter)
{
    struct versions *versions = (struct versions *)parameter;
    HRSRC resource = FindResourceExW(module, type, name, language);
    HGLOBAL loaded;
    DWORD length, i;
    const unsigned char *data;
    if (!resource || !(length = SizeofResource(module, resource)) || length > 4 * 1024 * 1024 ||
        !(loaded = LoadResource(module, resource)) || !(data = LockResource(loaded)))
        die("load version resource");
    if (++versions->count > 128) die("too many version resources");
    printf("version id=");
    if (IS_INTRESOURCE(name)) printf("i%04x", (unsigned)(uintptr_t)name);
    else {
        size_t n;
        putchar('s');
        for (n = 0; n < 256 && name[n]; ++n) printf("%04x", (unsigned)name[n]);
        if (n == 256) die("version resource name too long");
    }
    printf(" lang=%04x len=%lu data=", (unsigned)language, (unsigned long)length);
    for (i = 0; i < length; ++i) printf("%02x", data[i]);
    putchar('\n');
    return TRUE;
}

static BOOL CALLBACK version_name(HMODULE module, LPCWSTR type, LPWSTR name, LONG_PTR parameter)
{
    if (!EnumResourceLanguagesW(module, type, name, version_language, parameter))
        die("enumerate version languages");
    return TRUE;
}

static void version_resources(const char *path)
{
    HMODULE module = LoadLibraryA(path);
    struct versions versions = {0};
    char actual[MAX_PATH];
    DWORD error;
    if (!module || !GetModuleFileNameA(module, actual, sizeof(actual))) die("version load/path");
    fprintf(stderr, "loaded module: %s\n", actual);
    SetLastError(ERROR_SUCCESS);
    if (!EnumResourceNamesW(module, MAKEINTRESOURCEW(16), version_name, (LONG_PTR)&versions)) {
        error = GetLastError();
        if (error != ERROR_RESOURCE_TYPE_NOT_FOUND && error != ERROR_RESOURCE_DATA_NOT_FOUND)
            die("enumerate version names");
    }
    printf("versions count=%u\n", versions.count);
    if (!FreeLibrary(module)) die("version FreeLibrary");
}

struct thread_probe { HMODULE module; int valid; };
static DWORD WINAPI loader_thread(void *parameter)
{
    struct thread_probe *probe = parameter;
    HMODULE module = GetModuleHandleA("dmusic32.dll");
    probe->valid = module == probe->module &&
        GetProcAddress(module, "CreateCDirectMusicEmulatePort") &&
        GetProcAddress(module, "EnumLegacyDevices");
    return 0;
}

int main(int argc, char **argv)
{
    HMODULE module, again;
    FARPROC f[2];
    char path[MAX_PATH];
    unsigned i, which;
    DWORD old;
    unsigned char *noaccess, *readonly;
    if (argc == 3 && !strcmp(argv[1], "--version-resources")) {
        version_resources(argv[2]);
        return 0;
    }
    if (argc == 6 && !strcmp(argv[1], "--entry")) {
        char *end;
        unsigned long reason = strtoul(argv[3], &end, 16);
        BOOL hook_result, reserved_value;
        if (*end || strlen(argv[3]) != 8 || (strcmp(argv[4], "0") && strcmp(argv[4], "1")) ||
            (strcmp(argv[5], "0") && strcmp(argv[5], "1"))) die("invalid entry case");
        hook_result = argv[4][0] == '1';
        reserved_value = argv[5][0] == '1';
        entry_case(argv[2], (DWORD)reason, hook_result, reserved_value);
        die("entry case returned");
    }
    if (argc != 2) die("expected absolute DLL path");
    module = LoadLibraryA(argv[1]);
    if (!module) die("LoadLibraryA");
    if (!GetModuleFileNameA(module, path, sizeof(path))) die("GetModuleFileNameA");
    fprintf(stderr, "loaded module: %s\n", path);
    again = LoadLibraryA(argv[1]);
    if (again != module || !FreeLibrary(again)) die("repeat load/free");
    puts("loader repeat=1");
    exports(module, f);
    noaccess = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_NOACCESS);
    readonly = VirtualAlloc(NULL, 4096, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    if (!noaccess || !readonly) die("VirtualAlloc");
    memset(readonly, 0x5a, 4096);
    if (!VirtualProtect(readonly, 4096, PAGE_READONLY, &old)) die("VirtualProtect");
#ifndef _WIN64
    {
        struct call_frame c = {0};
        HRESULT (__cdecl *bad)(void *, void *, void *) = wrong_pop;
        memcpy(&c.fn, &bad, sizeof(c.fn));
        c.count = 3;
        stack_call(&c);
        if (c.delta != 12) die("stack negative control");
        puts("stack-control cdecl-delta=12");
    }
#else
    puts("stack-control x64-not-applicable");
#endif
    for (which = 0; which < 2; ++which) for (i = 0; i < 10; ++i) {
        unsigned char data[3][32], before[3][32];
        void *a[3];
        LONG result, delta = 0;
        DWORD error, seed = (i & 1) ? 0x87654321 : 0x12345678;
        memset(data, 0xa5, sizeof(data)); memcpy(before, data, sizeof(data));
        a[0] = data[0] + 8; a[1] = data[1] + 8; a[2] = data[2] + 8;
        switch (i) {
        case 0: a[0] = a[1] = a[2] = NULL; break;
        case 1: a[0] = (void *)(uintptr_t)1; a[1] = (void *)(uintptr_t)~(uintptr_t)0; a[2] = (void *)(uintptr_t)0x1234; break;
        case 2: break;
        case 3: a[1] = a[2] = a[0]; break;
        case 4: a[0] = a[1] = a[2] = noaccess; break;
        case 5: a[0] = a[1] = a[2] = readonly; break;
        case 6: a[0] = noaccess; break;
        case 7: a[1] = noaccess; break;
        case 8: a[2] = noaccess; break;
        case 9: a[0] = NULL; a[1] = (void *)(uintptr_t)1; break;
        }
        SetLastError(seed);
#ifdef _WIN64
        if (which == 0) { create_fn fn; memcpy(&fn, &f[which], sizeof(fn)); result = fn(a[0], a[1], a[2]); }
        else { enum_fn fn; memcpy(&fn, &f[which], sizeof(fn)); result = fn(a[0], a[1]); }
#else
        { struct call_frame c = {0}; c.fn = f[which]; memcpy(c.arg, a, sizeof(a));
          c.count = which ? 2 : 3; stack_call(&c); result = c.result; delta = c.delta; }
#endif
        error = GetLastError();
        printf("call %u %u result=%08lx error=%08lx unchanged=%d stack=%ld\n", which, i,
               (unsigned long)(DWORD)result, (unsigned long)error,
               memcmp(data, before, sizeof(data)) == 0, (long)delta);
    }
    {
        struct thread_probe probe = {module, 0};
        HANDLE thread = CreateThread(NULL, 0, loader_thread, &probe, 0, NULL);
        if (!thread || WaitForSingleObject(thread, 10000) != WAIT_OBJECT_0 ||
            !CloseHandle(thread) || !probe.valid) die("thread attach/detach");
        puts("loader thread-attach-detach=1");
    }
    if (!VirtualFree(noaccess, 0, MEM_RELEASE) || !VirtualFree(readonly, 0, MEM_RELEASE) ||
        !FreeLibrary(module)) die("cleanup");
    if (GetModuleHandleA("dmusic32.dll")) die("module remained loaded after final free");
    module = LoadLibraryA(argv[1]);
    if (!module || !FreeLibrary(module) || GetModuleHandleA("dmusic32.dll")) die("reload/free");
    puts("loader free-reload-free=1");
    return 0;
}
