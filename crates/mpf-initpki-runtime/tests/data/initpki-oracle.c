#include <ctype.h>
#include <setjmp.h>
#include <stdio.h>
#include <string.h>
#include <windows.h>

#define WINE_STUB_EXCEPTION 0x80000100u

static const char *const export_names[] = {
    "DllInstall",
    "DllRegisterServer",
    "DllUnregisterServer",
    "InitializePKI",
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
static unsigned int enum_calls;
static int enum_valid;
static HMODULE enum_module;
static unsigned int disable_calls;
static int disable_valid;
static HMODULE disable_module;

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

static VOID WINAPI record_raise(DWORD code, DWORD flags, DWORD count,
                                const ULONG_PTR *parameters)
{
    struct stub_observation *observation;
    unsigned int index = raise_calls++;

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
        IMAGE_THUNK_DATA *lookup;
        IMAGE_THUNK_DATA *slots;
        DWORD index;

        lookup = (IMAGE_THUNK_DATA *)(base +
            (descriptor->OriginalFirstThunk ? descriptor->OriginalFirstThunk
                                            : descriptor->FirstThunk));
        slots = (IMAGE_THUNK_DATA *)(base + descriptor->FirstThunk);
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

static int install_hook(HMODULE module, const char *symbol_name, PVOID replacement,
                        struct import_hook *hook)
{
    DWORD old_protection;

    hook->slot = find_import_slot(module, symbol_name);
    if (!hook->slot ||
        !VirtualProtect((PVOID)hook->slot, sizeof(*hook->slot), PAGE_READWRITE,
                        &old_protection))
        return 0;
    hook->original = *hook->slot;
    *hook->slot = replacement;
    if (!VirtualProtect((PVOID)hook->slot, sizeof(*hook->slot), old_protection,
                        &old_protection))
        return 0;
    return 1;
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

static int path_matches(const char *actual, const char *expected)
{
    char normalized_actual[MAX_PATH];
    char normalized_expected[MAX_PATH];
    size_t index;

    if (strlen(actual) >= sizeof(normalized_actual) ||
        strlen(expected) >= sizeof(normalized_expected))
        return 0;
    strcpy(normalized_actual, actual);
    strcpy(normalized_expected, expected);
    for (index = 0; normalized_actual[index]; ++index) {
        if (normalized_actual[index] == '/')
            normalized_actual[index] = '\\';
        normalized_actual[index] = (char)tolower((unsigned char)normalized_actual[index]);
    }
    for (index = 0; normalized_expected[index]; ++index) {
        if (normalized_expected[index] == '/')
            normalized_expected[index] = '\\';
        normalized_expected[index] = (char)tolower((unsigned char)normalized_expected[index]);
    }
    return strcmp(normalized_actual, normalized_expected) == 0;
}

static int type_is_registry(LPCWSTR type)
{
    static const WCHAR expected[] = {
        'W', 'I', 'N', 'E', '_', 'R', 'E', 'G', 'I', 'S', 'T', 'R', 'Y', 0,
    };
    size_t index;

    if (!type)
        return 0;
    for (index = 0; index < sizeof(expected) / sizeof(expected[0]); ++index) {
        if (type[index] != expected[index])
            return 0;
    }
    return 1;
}

static BOOL WINAPI record_enum_resource_names(HMODULE module, LPCWSTR type,
                                               ENUMRESNAMEPROCW callback,
                                               LONG_PTR argument)
{
    (void)argument;
    ++enum_calls;
    enum_module = module;
    enum_valid = enum_valid && module && type_is_registry(type) && callback;
    return TRUE;
}

static BOOL WINAPI record_disable_thread_library_calls(HMODULE module)
{
    ++disable_calls;
    disable_module = module;
    disable_valid = disable_valid && module != NULL;
    return TRUE;
}

static int fail(const char *message)
{
    fprintf(stderr, "probe: %s\n", message);
    return 1;
}

int main(int argc, char **argv)
{
    HMODULE module;
    char loaded_path[MAX_PATH];
    struct import_hook raise_hook = {0};
    struct import_hook enum_hook = {0};
    struct import_hook disable_hook = {0};
    unsigned int index;

    setvbuf(stdout, NULL, _IONBF, 0);
    if (argc != 2)
        return fail("expected exactly one DLL path");
    module = LoadLibraryA(argv[1]);
    if (!module)
        return fail("LoadLibraryA failed");
    if (!GetModuleFileNameA(module, loaded_path, sizeof(loaded_path)) ||
        !path_matches(loaded_path, argv[1]))
        return fail("loaded module path differs from requested path");
    puts("loaded-path=match");

    for (index = 0; index < sizeof(export_names) / sizeof(export_names[0]); ++index) {
        FARPROC by_name = GetProcAddress(module, export_names[index]);
        FARPROC by_ordinal = GetProcAddress(module, MAKEINTRESOURCEA(index + 1));

        if (!by_name || by_name != by_ordinal)
            return fail("name and ordinal export addresses differ");
        printf("export ordinal=%u name=%s address=match\n", index + 1,
               export_names[index]);
    }

    if (!install_hook(module, "RaiseException", (PVOID)record_raise, &raise_hook))
        return fail("cannot hook RaiseException import");
    for (index = 0; index < sizeof(export_names) / sizeof(export_names[0]); ++index) {
        union {
            FARPROC proc;
            void (WINAPI *function)(void);
        } callable;
        int jump_result;

        if (index != 0 && index != 3)
            continue;
        callable.proc = GetProcAddress(module, export_names[index]);
        if (!callable.proc)
            return fail("stub export disappeared after lookup");
        raise_calls = 0;
        memset(observations, 0, sizeof(observations));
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
            strcmp(observations[0].module, "initpki.dll") != 0 ||
            strcmp(observations[0].function, export_names[index]) != 0 ||
            strcmp(observations[1].module, observations[0].module) != 0 ||
            strcmp(observations[1].function, observations[0].function) != 0)
            return fail("stub exception payload differs from the Wine oracle");
        printf("stub ordinal=%u name=%s code=%08lx flags=%08lx count=%lu module=%s function=%s repeat=1\n",
               index + 1, export_names[index],
               (unsigned long)observations[0].code,
               (unsigned long)observations[0].flags,
               (unsigned long)observations[0].count, observations[0].module,
               observations[0].function);
    }
    if (!restore_hook(&raise_hook))
        return fail("cannot restore RaiseException import protection");

    if (!install_hook(module, "EnumResourceNamesW",
                      (PVOID)record_enum_resource_names, &enum_hook))
        return fail("cannot hook EnumResourceNamesW import");
    for (index = 1; index <= 2; ++index) {
        union {
            FARPROC proc;
            HRESULT (WINAPI *function)(void);
        } callable;
        HRESULT result;
        const char *name = export_names[index];

        callable.proc = GetProcAddress(module, name);
        if (!callable.proc)
            return fail("registration export disappeared after lookup");
        enum_calls = 0;
        enum_valid = 1;
        enum_module = NULL;
        result = callable.function();
        if (result != S_OK || enum_calls != 1 || !enum_valid || enum_module != module)
            return fail("registration export did not enumerate WINE_REGISTRY on this module");
        printf("register name=%s result=%08lx enum_calls=%u module=match type=WINE_REGISTRY\n",
               name, (unsigned long)result, enum_calls);
    }
    if (!restore_hook(&enum_hook))
        return fail("cannot restore EnumResourceNamesW import protection");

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
            return fail("invalid loaded PE DOS header");
        nt = (IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
        if (nt->Signature != IMAGE_NT_SIGNATURE ||
            !nt->OptionalHeader.AddressOfEntryPoint)
            return fail("invalid loaded PE entry point");
        entry = (BOOL (WINAPI *)(HINSTANCE, DWORD, LPVOID))
            (base + nt->OptionalHeader.AddressOfEntryPoint);
        for (reason = 0; reason <= 4; ++reason) {
            BOOL result;
            unsigned int expected_calls = reason == DLL_PROCESS_ATTACH ? 1 : 0;

            disable_calls = 0;
            disable_valid = 1;
            disable_module = NULL;
            result = entry(module, reason, NULL);
            if (!result || disable_calls != expected_calls || !disable_valid ||
                (expected_calls && disable_module != module) ||
                (!expected_calls && disable_module != NULL))
                return fail("PE entry result or DisableThreadLibraryCalls behavior differs");
            printf("entry reason=%lu result=1 disable_thread_calls=%u module=%s\n",
                   (unsigned long)reason, disable_calls,
                   expected_calls ? "match" : "none");
        }
    }
    if (!restore_hook(&disable_hook))
        return fail("cannot restore DisableThreadLibraryCalls import protection");

    if (!FreeLibrary(module))
        return fail("FreeLibrary failed");
    return 0;
}
