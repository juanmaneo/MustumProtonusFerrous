#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <setjmp.h>
#include <stdio.h>
#include <string.h>
#include <ctype.h>

#define WINE_STUB_EXCEPTION 0x80000100u
#define EXPORT_COUNT 13

static const char *const export_names[EXPORT_COUNT] = {
    "SysprepCleanup", "SysprepGeneralize", "DisableSR", "DisableSRInternal",
    "EnableSR", "EnableSREx", "EnableSRInternal", "SRNewSystemId",
    "SRRemoveRestorePoint", "SRSetRestorePointA", "SRSetRestorePointInternal",
    "SRSetRestorePointW", "SetSRStateAfterSetup"
};

struct stub_observation {
    DWORD code;
    DWORD flags;
    DWORD count;
    ULONG_PTR parameters[2];
    char module[32];
    char function[64];
};

struct import_hook {
    volatile PVOID *slot;
    PVOID original;
};

static jmp_buf escape;
static struct stub_observation observations[2];
static volatile unsigned int raise_calls;
static unsigned int disable_calls;
static HMODULE disable_module;
static int disable_valid;

static int copy_string(char *destination, size_t capacity, const char *source)
{
    size_t length = 0;

    if (!source || !capacity)
        return 0;
    while (length + 1 < capacity && source[length])
        ++length;
    if (source[length])
        return 0;
    memcpy(destination, source, length);
    destination[length] = '\0';
    return 1;
}

static int path_matches(const char *actual, const char *expected)
{
    char a[MAX_PATH], b[MAX_PATH];
    size_t i;

    if (strlen(actual) >= sizeof(a) || strlen(expected) >= sizeof(b))
        return 0;
    strcpy(a, actual);
    strcpy(b, expected);
    for (i = 0; a[i]; ++i) {
        if (a[i] == '/') a[i] = '\\';
        a[i] = (char)tolower((unsigned char)a[i]);
    }
    for (i = 0; b[i]; ++i) {
        if (b[i] == '/') b[i] = '\\';
        b[i] = (char)tolower((unsigned char)b[i]);
    }
    return strcmp(a, b) == 0;
}

static VOID WINAPI record_raise(DWORD code, DWORD flags, DWORD count,
                                const ULONG_PTR *parameters)
{
    unsigned int index = raise_calls++;
    struct stub_observation *observation;

    if (index == 2)
        longjmp(escape, 1);
    if (index > 2 || count != 2 || !parameters)
        longjmp(escape, 2);
    observation = &observations[index];
    observation->code = code;
    observation->flags = flags;
    observation->count = count;
    observation->parameters[0] = parameters[0];
    observation->parameters[1] = parameters[1];
    if (!copy_string(observation->module, sizeof(observation->module),
                     (const char *)parameters[0]) ||
        !copy_string(observation->function, sizeof(observation->function),
                     (const char *)parameters[1]))
        longjmp(escape, 2);
}

static BOOL WINAPI record_disable_thread_library_calls(HMODULE module)
{
    ++disable_calls;
    disable_module = module;
    disable_valid = disable_valid && module != NULL;
    return TRUE;
}

static volatile PVOID *find_import_slot(HMODULE module, const char *symbol_name)
{
    BYTE *base = (BYTE *)module;
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base;
    IMAGE_NT_HEADERS *nt;
    IMAGE_DATA_DIRECTORY directory;
    IMAGE_IMPORT_DESCRIPTOR *descriptor;

    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew <= 0)
        return NULL;
    nt = (IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE)
        return NULL;
    directory = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    if (!directory.VirtualAddress || !directory.Size)
        return NULL;
    descriptor = (IMAGE_IMPORT_DESCRIPTOR *)(base + directory.VirtualAddress);
    for (; descriptor->Name; ++descriptor) {
        IMAGE_THUNK_DATA *lookup = (IMAGE_THUNK_DATA *)(base +
            (descriptor->OriginalFirstThunk ? descriptor->OriginalFirstThunk
                                            : descriptor->FirstThunk));
        IMAGE_THUNK_DATA *slots = (IMAGE_THUNK_DATA *)(base + descriptor->FirstThunk);
        DWORD index;

        for (index = 0; lookup[index].u1.AddressOfData; ++index) {
            IMAGE_IMPORT_BY_NAME *entry;
            if (IMAGE_SNAP_BY_ORDINAL(lookup[index].u1.Ordinal))
                continue;
            entry = (IMAGE_IMPORT_BY_NAME *)(base + lookup[index].u1.AddressOfData);
            if (strcmp((const char *)entry->Name, symbol_name) == 0)
                return (volatile PVOID *)&slots[index].u1.Function;
        }
    }
    return NULL;
}

static int install_hook(HMODULE module, const char *name, PVOID replacement,
                        struct import_hook *hook)
{
    DWORD old_protection;
    hook->slot = find_import_slot(module, name);
    if (!hook->slot ||
        !VirtualProtect((PVOID)hook->slot, sizeof(*hook->slot), PAGE_READWRITE,
                        &old_protection))
        return 0;
    hook->original = *hook->slot;
    *hook->slot = replacement;
    return VirtualProtect((PVOID)hook->slot, sizeof(*hook->slot), old_protection,
                          &old_protection) != 0;
}

static int restore_hook(struct import_hook *hook)
{
    DWORD old_protection;
    if (!hook->slot ||
        !VirtualProtect((PVOID)hook->slot, sizeof(*hook->slot), PAGE_READWRITE,
                        &old_protection))
        return 0;
    *hook->slot = hook->original;
    return VirtualProtect((PVOID)hook->slot, sizeof(*hook->slot), old_protection,
                          &old_protection) != 0;
}

static int fail(const char *message)
{
    fprintf(stderr, "srclient oracle: %s\n", message);
    return 1;
}

int main(int argc, char **argv)
{
    HMODULE module;
    char loaded_path[MAX_PATH];
    struct import_hook raise_hook = {0}, disable_hook = {0};
    unsigned int index;

    setvbuf(stdout, NULL, _IONBF, 0);
    if (argc != 2)
        return fail("expected one DLL path");
    module = LoadLibraryA(argv[1]);
    if (!module)
        return fail("LoadLibraryA failed");
    if (!GetModuleFileNameA(module, loaded_path, sizeof(loaded_path)) ||
        !path_matches(loaded_path, argv[1]))
        return fail("loaded module path differs from requested path");
    puts("loaded-path=match");

    for (index = 0; index < EXPORT_COUNT; ++index) {
        FARPROC named = GetProcAddress(module, export_names[index]);
        FARPROC ordinal = GetProcAddress(module, MAKEINTRESOURCEA(index + 1));
        if (!named || named != ordinal)
            return fail("name and ordinal export addresses differ");
        printf("export ordinal=%u name=%s address=match\n", index + 1,
               export_names[index]);
    }
    if (GetProcAddress(module, "MPF_Unknown_Export"))
        return fail("unknown export unexpectedly resolved");

    {
        HMODULE sfc = GetModuleHandleA("sfc_os.dll");
        const unsigned int ordinals[] = {10, 12};
        const char *const targets[] = {"SRSetRestorePointA", "SRSetRestorePointW"};
        const char *const forwarders[] = {
            "sfc_os.SRSetRestorePointA", "sfc_os.SRSetRestorePointW"
        };
        if (!sfc)
            return fail("sfc_os.dll was not loaded for forwarded exports");
        for (index = 0; index < 2; ++index) {
            FARPROC forwarded = GetProcAddress(module, export_names[ordinals[index] - 1]);
            FARPROC target = GetProcAddress(sfc, targets[index]);
            HMODULE owner = NULL;
            if (!forwarded || forwarded != target ||
                !GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
                                    GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                                    (LPCSTR)forwarded, &owner) || owner != sfc)
                return fail("forwarder target or owner differs from sfc_os");
            printf("forwarder ordinal=%u name=%s target=%s owner=match\n",
                   ordinals[index], export_names[ordinals[index] - 1], forwarders[index]);
        }
    }

    if (!install_hook(module, "RaiseException", (PVOID)record_raise, &raise_hook))
        return fail("cannot hook RaiseException import");
    for (index = 0; index < EXPORT_COUNT; ++index) {
        union { FARPROC proc; void (WINAPI *function)(void); } callable;
        int jump_result;
        if (index == 9 || index == 11)
            continue;
        callable.proc = GetProcAddress(module, export_names[index]);
        if (!callable.proc)
            return fail("stub export disappeared after lookup");
        memset(observations, 0, sizeof(observations));
        raise_calls = 0;
        jump_result = setjmp(escape);
        if (!jump_result)
            callable.function();
        if (jump_result != 1 || raise_calls != 3)
            return fail("stub did not repeat its exception record");
        if (observations[0].code != WINE_STUB_EXCEPTION ||
            observations[0].flags != EXCEPTION_NONCONTINUABLE ||
            observations[0].count != 2 ||
            observations[1].code != observations[0].code ||
            observations[1].flags != observations[0].flags ||
            observations[1].count != observations[0].count ||
            observations[1].parameters[0] != observations[0].parameters[0] ||
            observations[1].parameters[1] != observations[0].parameters[1] ||
            strcmp(observations[0].module, "srclient.dll") ||
            strcmp(observations[0].function, export_names[index]) ||
            strcmp(observations[1].module, observations[0].module) ||
            strcmp(observations[1].function, observations[0].function))
            return fail("stub exception payload differs from Wine");
        printf("stub ordinal=%u name=%s code=%08lx flags=%08lx count=%lu module=%s function=%s repeat=1\n",
               index + 1, export_names[index], (unsigned long)observations[0].code,
               (unsigned long)observations[0].flags,
               (unsigned long)observations[0].count, observations[0].module,
               observations[0].function);
    }
    if (!restore_hook(&raise_hook))
        return fail("cannot restore RaiseException import");

    if (!install_hook(module, "DisableThreadLibraryCalls",
                      (PVOID)record_disable_thread_library_calls, &disable_hook))
        return fail("cannot hook DisableThreadLibraryCalls import");
    {
        BYTE *base = (BYTE *)module;
        IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base;
        IMAGE_NT_HEADERS *nt;
        BOOL (WINAPI *entry)(HINSTANCE, DWORD, LPVOID);
        DWORD reason;
        if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew <= 0)
            return fail("invalid PE DOS header");
        nt = (IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
        if (nt->Signature != IMAGE_NT_SIGNATURE || !nt->OptionalHeader.AddressOfEntryPoint)
            return fail("invalid PE entry point");
        entry = (BOOL (WINAPI *)(HINSTANCE, DWORD, LPVOID))
            (base + nt->OptionalHeader.AddressOfEntryPoint);
        for (reason = 0; reason <= 4; ++reason) {
            unsigned int expected_calls = reason == DLL_PROCESS_ATTACH ? 1 : 0;
            BOOL result;
            disable_calls = 0;
            disable_module = NULL;
            disable_valid = 1;
            result = entry(module, reason, NULL);
            if (!result || disable_calls != expected_calls || !disable_valid ||
                (expected_calls && disable_module != module) ||
                (!expected_calls && disable_module != NULL))
                return fail("DllMain behavior differs from the Wine default entry");
            printf("entry reason=%lu result=1 disable_thread_calls=%u module=%s\n",
                   (unsigned long)reason, disable_calls,
                   expected_calls ? "match" : "none");
        }
    }
    if (!restore_hook(&disable_hook))
        return fail("cannot restore DisableThreadLibraryCalls import");
    if (!FreeLibrary(module))
        return fail("FreeLibrary failed");
    return 0;
}
