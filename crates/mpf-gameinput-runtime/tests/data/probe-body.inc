static void exports(HMODULE module, FARPROC *f)
{
    static const char *sorted[] = {"DllCanUnloadNow", "DllGetClassObject", "GameInputCreate"};
    static const unsigned ordinals[] = {2, 3, 1};
    static const char *missing[] = {"gameinputcreate", "dllcanunloadnow", "dllgetclassobject",
        "GameInputCreate@4", "_GameInputCreate@4", "DllCanUnloadNow@0", "_DllCanUnloadNow@0",
        "DllGetClassObject@12", "_DllGetClassObject@12", "NoSuchExport"};
    const unsigned char *base = (const unsigned char *)module;
    const IMAGE_DOS_HEADER *dos = (const IMAGE_DOS_HEADER *)base;
    const IMAGE_NT_HEADERS *nt = (const IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    const IMAGE_DATA_DIRECTORY *dir = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    const IMAGE_DATA_DIRECTORY *resource = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE];
    const IMAGE_EXPORT_DIRECTORY *exp = (const IMAGE_EXPORT_DIRECTORY *)(base + dir->VirtualAddress);
    const DWORD *rvas = (const DWORD *)(base + exp->AddressOfNames);
    const WORD *indices = (const WORD *)(base + exp->AddressOfNameOrdinals);
    const DWORD *functions = (const DWORD *)(base + exp->AddressOfFunctions);
    unsigned i;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || nt->Signature != IMAGE_NT_SIGNATURE ||
        exp->Base != 1 || exp->NumberOfFunctions != 3 || exp->NumberOfNames != 3 ||
        _stricmp((const char *)base + exp->Name, "gameinput.dll")) die("export directory shape/name");
    for (i = 0; i < 3; ++i) {
        unsigned ordinal = ordinals[i], index = ordinal - 1;
        if (strcmp((const char *)base + rvas[i], sorted[i]) || indices[i] != index ||
            !functions[index] || (functions[index] >= dir->VirtualAddress &&
             functions[index] < dir->VirtualAddress + dir->Size)) die("PE name/ordinal/RVA");
        f[index] = GetProcAddress(module, sorted[i]);
        if (!f[index] || f[index] != GetProcAddress(module, MAKEINTRESOURCEA(ordinal)) ||
            (const unsigned char *)f[index] != base + functions[index]) die("name/ordinal resolution");
    }
    for (i = 0; i < COUNT(missing); ++i)
        if (GetProcAddress(module, missing[i])) die("unexpected named export");
    if (GetProcAddress(module, MAKEINTRESOURCEA(4)) ||
        GetProcAddress(module, MAKEINTRESOURCEA(65535))) die("unexpected ordinal");
    puts("exports base=1 functions=3 names=3 exact=1 absent=12");
    if (resource->VirtualAddress || resource->Size) die("unexpected PE resource directory");
    puts("metadata resources=0");
}

struct thread_probe { HMODULE module; int valid; };
static DWORD WINAPI loader_thread(void *parameter)
{
    struct thread_probe *probe = parameter;
    HMODULE module = GetModuleHandleA("gameinput.dll");
    probe->valid = module == probe->module && GetProcAddress(module, "GameInputCreate") &&
        GetProcAddress(module, "DllCanUnloadNow") && GetProcAddress(module, "DllGetClassObject");
    return 0;
}

#include "cold-probe.inc"

int main(int argc, char **argv)
{
    HMODULE module, again;
    FARPROC f[3];
    char path[MAX_PATH];
    unsigned i, which;
    DWORD old;
    unsigned char *noaccess, *readonly;
    if (argc == 4 && !strcmp(argv[1], "--cold")) {
        cold_case(argv[2], argv[3]);
        return 0;
    }
    if (argc == 6 && !strcmp(argv[1], "--entry")) {
        char *end;
        unsigned long reason = strtoul(argv[3], &end, 16);
        BOOL hook_result, reserved_value;
        if (*end || strlen(argv[3]) != 8 || (strcmp(argv[4], "0") && strcmp(argv[4], "1")) ||
            (strcmp(argv[5], "0") && strcmp(argv[5], "1"))) die("invalid entry case");
        hook_result = argv[4][0] == '1'; reserved_value = argv[5][0] == '1';
        entry_case(argv[2], (DWORD)reason, hook_result, reserved_value);
        die("entry case returned");
    }
    if (argc != 2) die("expected absolute DLL path");
    module = LoadLibraryA(argv[1]);
    if (!module || !GetModuleFileNameA(module, path, sizeof(path))) die("load/path");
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
        memcpy(&c.fn, &bad, sizeof(c.fn)); c.count = 3; stack_call(&c);
        if (c.delta != 12) die("stack negative control");
        { HRESULT (__cdecl *bad_one)(void *) = wrong_pop_one;
          memcpy(&c.fn, &bad_one, sizeof(c.fn)); c.count = 1; stack_call(&c);
          if (c.delta != 4) die("one-argument stack negative control"); }
        puts("stack-control cdecl-delta=12,4");
    }
#else
    puts("stack-control x64-not-applicable");
#endif
    for (which = 0; which < 3; ++which) for (i = 0; i < 12; ++i) {
        union guarded { ULONG_PTR align; unsigned char bytes[32]; } data[3], before[3];
        void *a[3];
        LONG result, delta = 0;
        DWORD error, seed = (i & 1) ? 0x87654321 : 0x12345678;
        memset(data, 0xa5, sizeof(data)); memcpy(before, data, sizeof(data));
        a[0] = data[0].bytes + 8; a[1] = data[1].bytes + 8; a[2] = data[2].bytes + 8;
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
        case 10: a[0] = readonly; a[2] = noaccess; break;
        case 11: a[0] = noaccess; a[2] = readonly; break;
        }
        SetLastError(seed);
#ifdef _WIN64
        if (which == 0) { create_fn fn; memcpy(&fn, &f[which], sizeof(fn)); result = fn(a[0]); }
        else if (which == 1) { unload_fn fn; memcpy(&fn, &f[which], sizeof(fn)); result = fn(); }
        else { class_fn fn; memcpy(&fn, &f[which], sizeof(fn)); result = fn(a[0], a[1], a[2]); }
#else
        { struct call_frame c = {0}; c.fn = f[which]; memcpy(c.arg, a, sizeof(a));
          c.count = which == 0 ? 1 : which == 1 ? 0 : 3;
          stack_call(&c); result = c.result; delta = c.delta; }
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
    if (GetModuleHandleA("gameinput.dll")) die("module remained loaded after final free");
    module = LoadLibraryA(argv[1]);
    if (!module || !FreeLibrary(module) || GetModuleHandleA("gameinput.dll")) die("reload/free");
    puts("loader free-reload-free=1");
    return 0;
}
