#include <windows.h>
#include <ctype.h>
#include <setjmp.h>
#include <stdio.h>
#include <string.h>

static const char *const exports[] = {
    "D3DFree",
    "D3DMalloc",
    "D3DRealloc",
    "Direct3DCreateDevice",
    "CreateTexture",
    "D3DBreakVBLock",
    "D3DTextureUpdate",
    "DestroyTexture",
    "Direct3DCreate",
    "Direct3D_HALCleanUp",
    "FlushD3DDevices",
    "GetLOD",
    "GetPriority",
    "PaletteAssociateNotify",
    "PaletteUpdateNotify",
    "SetLOD",
    "SetPriority",
    "SurfaceFlipNotify",
};

struct observation {
    DWORD code;
    DWORD flags;
    DWORD count;
    ULONG_PTR parameters[2];
    char module[32];
    char function[64];
};

static jmp_buf escape;
static struct observation observations[2];
static unsigned int raise_calls;

static int copy_string(char *destination, size_t capacity, const char *source)
{
    size_t length = strlen(source);
    if (length >= capacity)
        return 0;
    memcpy(destination, source, length + 1);
    return 1;
}

static VOID WINAPI record_raise(DWORD code, DWORD flags, DWORD count,
                                const ULONG_PTR *parameters)
{
    struct observation *observation;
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

static volatile PVOID *find_import_slot(HMODULE module, const char *dll_name,
                                        const char *symbol_name)
{
    BYTE *base = (BYTE *)module;
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base;
    IMAGE_NT_HEADERS32 *nt;
    IMAGE_DATA_DIRECTORY directory;
    IMAGE_IMPORT_DESCRIPTOR *descriptor;

    if (dos->e_magic != IMAGE_DOS_SIGNATURE)
        return NULL;
    nt = (IMAGE_NT_HEADERS32 *)(base + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE ||
        nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR32_MAGIC)
        return NULL;
    directory = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_IMPORT];
    if (!directory.VirtualAddress || !directory.Size)
        return NULL;

    descriptor = (IMAGE_IMPORT_DESCRIPTOR *)(base + directory.VirtualAddress);
    for (; descriptor->Name; ++descriptor) {
        const char *name = (const char *)(base + descriptor->Name);
        IMAGE_THUNK_DATA32 *lookup;
        IMAGE_THUNK_DATA32 *slots;
        DWORD index;

        if (_stricmp(name, dll_name) != 0)
            continue;
        lookup = (IMAGE_THUNK_DATA32 *)(base +
            (descriptor->OriginalFirstThunk ? descriptor->OriginalFirstThunk
                                            : descriptor->FirstThunk));
        slots = (IMAGE_THUNK_DATA32 *)(base + descriptor->FirstThunk);
        for (index = 0; lookup[index].u1.AddressOfData; ++index) {
            IMAGE_IMPORT_BY_NAME *entry;
            if (IMAGE_SNAP_BY_ORDINAL32(lookup[index].u1.Ordinal))
                continue;
            entry = (IMAGE_IMPORT_BY_NAME *)(base + lookup[index].u1.AddressOfData);
            if (strcmp((const char *)entry->Name, symbol_name) == 0)
                return (volatile PVOID *)&slots[index].u1.Function;
        }
    }
    return NULL;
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

static int fail(const char *message)
{
    fprintf(stderr, "probe: %s\n", message);
    return 1;
}

int main(int argc, char **argv)
{
    HMODULE module;
    char loaded_path[MAX_PATH];
    volatile PVOID *raise_slot;
    PVOID original_raise;
    DWORD old_protection;
    unsigned int index;
    HRSRC resource;
    HGLOBAL loaded_resource;
    const BYTE *resource_data;
    DWORD resource_size;
    volatile DWORD hash = 2166136261u;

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

    raise_slot = find_import_slot(module, "kernel32.dll", "RaiseException");
    if (!raise_slot || !VirtualProtect((PVOID)raise_slot, sizeof(*raise_slot),
                                       PAGE_READWRITE, &old_protection))
        return fail("cannot locate/protect RaiseException import slot");
    original_raise = *raise_slot;
    *raise_slot = (PVOID)record_raise;

    for (index = 0; index < sizeof(exports) / sizeof(exports[0]); ++index) {
        FARPROC by_name = GetProcAddress(module, exports[index]);
        FARPROC by_ordinal = GetProcAddress(module, MAKEINTRESOURCEA(index + 1));
        int jump_result;

        if (!by_name || by_name != by_ordinal)
            return fail("name and ordinal export addresses differ");
        raise_calls = 0;
        memset(observations, 0, sizeof(observations));
        jump_result = setjmp(escape);
        if (!jump_result)
            ((void (WINAPI *)(void))by_name)();
        if (jump_result != 1 || raise_calls != 3)
            return fail("stub did not repeat its exception record");
        if (observations[0].code != 0x80000100u ||
            observations[0].flags != 1 || observations[0].count != 2 ||
            observations[1].code != observations[0].code ||
            observations[1].flags != observations[0].flags ||
            observations[1].count != observations[0].count ||
            observations[1].parameters[0] != observations[0].parameters[0] ||
            observations[1].parameters[1] != observations[0].parameters[1] ||
            strcmp(observations[0].module, "d3dim700.dll") != 0 ||
            strcmp(observations[0].function, exports[index]) != 0 ||
            strcmp(observations[1].module, observations[0].module) != 0 ||
            strcmp(observations[1].function, observations[0].function) != 0)
            return fail("stub exception payload differs from the Wine oracle");
        printf("stub ordinal=%u name=%s code=%08lx flags=%08lx count=%lu module=%s function=%s retry=1\n",
               index + 1, exports[index], (unsigned long)observations[0].code,
               (unsigned long)observations[0].flags,
               (unsigned long)observations[0].count, observations[0].module,
               observations[0].function);
    }
    *raise_slot = original_raise;
    if (!VirtualProtect((PVOID)raise_slot, sizeof(*raise_slot), old_protection,
                        &old_protection))
        return fail("cannot restore RaiseException import protection");

    resource = FindResourceA(module, MAKEINTRESOURCEA(1), RT_VERSION);
    if (!resource || !(loaded_resource = LoadResource(module, resource)) ||
        !(resource_data = (const BYTE *)LockResource(loaded_resource)) ||
        !(resource_size = SizeofResource(module, resource)))
        return fail("cannot read RT_VERSION/1/0");
    for (index = 0; index < resource_size; ++index)
        hash = (hash ^ resource_data[index]) * 16777619u;
    printf("version size=%lu fnv1a=%08lx\n", (unsigned long)resource_size,
           (unsigned long)hash);
    if (!FreeLibrary(module))
        return fail("FreeLibrary failed");
    return 0;
}
