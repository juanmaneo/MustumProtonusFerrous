/* Independent common.ver / makedep / WRC checks, adapted from ksuser's
 * resource lifecycle oracle. No production resource or implementation input. */
typedef BOOL (WINAPI *query_value_function)(LPCVOID, LPCWSTR, LPVOID *, PUINT);

static void version_queries(const BYTE *bytes, DWORD size, int altered)
{
    static const DWORD fixed[] = {
        0xfeef04bd, 0x10000, 0x50003, 0xa281588, 0x50003, 0xa281588,
        0x3f, 0, 0x40004, 2, 0, 0, 0
    };
    static const WCHAR *keys[] = {
        L"CompanyName", L"FileDescription", L"FileVersion", L"InternalName",
        L"LegalCopyright", L"OriginalFilename", L"ProductName", L"ProductVersion"
    };
    static const WCHAR *values[] = {
        L"Microsoft Corporation", L"Wine d3d8thk", L"5.3.2600.5512", L"d3d8thk.dll",
        L"Copyright (c) 1993-2026 the Wine project authors (see the file AUTHORS for a complete list)",
        L"d3d8thk.dll", L"Wine 11.22", L"5.3.2600.5512"
    };
    struct { DWORD before; BYTE bytes[884]; DWORD after; } guarded;
    HMODULE version;
    FARPROC proc;
    query_value_function query;
    void *value = NULL;
    UINT length = 0;
    SIZE_T i;
    WCHAR path[96];
    if (size != sizeof(guarded.bytes) || *(const WORD *)bytes != 884 ||
        *(const WORD *)(bytes + 2) != 52 || *(const WORD *)(bytes + 4) != 0 ||
        *(const WORD *)(bytes + 92) != 724 || *(const WORD *)(bytes + 128) != 688 ||
        *(const WORD *)(bytes + 816) != 68 || *(const WORD *)(bytes + 848) != 36 ||
        bytes[294] || bytes[295] || bytes[750] || bytes[751])
        fatal("version schema or WRC container alignment");
    guarded.before = 0x13579bdf; guarded.after = 0x2468ace0;
    memcpy(guarded.bytes, bytes, size);
    /* version.dll is an ordinary OS query provider, loaded dynamically; neither
     * d3d8thk nor any DirectDraw/D3D backend supplies oracle behavior. */
    version = LoadLibraryA("version.dll");
    proc = version ? GetProcAddress(version, "VerQueryValueW") : NULL;
    if (!proc || sizeof(query) != sizeof(proc)) fatal("resolve VerQueryValueW");
    memcpy(&query, &proc, sizeof(query));
    if (!query(guarded.bytes, L"\\", &value, &length) || length != sizeof(fixed) ||
        value != guarded.bytes + 40 || memcmp(value, fixed, sizeof(fixed)))
        fatal("version fixed fields query");
    if (!query(guarded.bytes, L"\\VarFileInfo\\Translation", &value, &length) || length != 4 ||
        (BYTE *)value < guarded.bytes || (BYTE *)value > guarded.bytes + size - 4 ||
        ((WORD *)value)[0] != 0x0409 || ((WORD *)value)[1] != 0x04b0)
        fatal("version translation query");
    for (i = 0; i < ARRAY_COUNT(keys); ++i)
    {
        const WCHAR *expected = altered && i == 1 ? L"Xine d3d8thk" : values[i];
        SIZE_T count = (SIZE_T)lstrlenW(expected) + 1;
        lstrcpyW(path, L"\\StringFileInfo\\040904B0\\");
        lstrcatW(path, keys[i]);
        if (!query(guarded.bytes, path, &value, &length) || length != count ||
            (BYTE *)value < guarded.bytes || (BYTE *)value > guarded.bytes + size - count * sizeof(WCHAR) ||
            memcmp(value, expected, count * sizeof(WCHAR)))
            fatal("version string query");
    }
    if (!FreeLibrary(version) || guarded.before != 0x13579bdf || guarded.after != 0x2468ace0 ||
        memcmp(guarded.bytes, bytes, size)) fatal("version query wrote buffer or guards");
}

struct resource_inventory { unsigned int types, names, leaves; HRSRC resource; };
static BOOL CALLBACK resource_language(HMODULE module, LPCWSTR type, LPCWSTR name, WORD lang, LONG_PTR context)
{
    struct resource_inventory *inventory = (struct resource_inventory *)context;
    if (!IS_INTRESOURCE(type) || (ULONG_PTR)type != 16 || !IS_INTRESOURCE(name) ||
        (ULONG_PTR)name != 1 || lang != 0 || ++inventory->leaves != 1)
        fatal("resource inventory must contain exactly RT_VERSION/1/0");
    inventory->resource = FindResourceExW(module, type, name, lang);
    if (!inventory->resource) fatal("FindResourceExW enumerated leaf");
    return TRUE;
}
static BOOL CALLBACK resource_name(HMODULE module, LPCWSTR type, LPWSTR name, LONG_PTR context)
{
    struct resource_inventory *inventory = (struct resource_inventory *)context;
    if (!IS_INTRESOURCE(name) || (ULONG_PTR)name != 1 || ++inventory->names != 1 ||
        !EnumResourceLanguagesW(module, type, name, resource_language, context))
        fatal("resource inventory must contain exactly RT_VERSION/1/0");
    return TRUE;
}
static BOOL CALLBACK resource_type(HMODULE module, LPWSTR type, LONG_PTR context)
{
    struct resource_inventory *inventory = (struct resource_inventory *)context;
    if (!IS_INTRESOURCE(type) || (ULONG_PTR)type != 16 || ++inventory->types != 1 ||
        !EnumResourceNamesW(module, type, resource_name, context))
        fatal("resource inventory must contain exactly RT_VERSION/1/0");
    return TRUE;
}
static BOOL CALLBACK resource_language_a(HMODULE module, LPCSTR type, LPCSTR name, WORD lang, LONG_PTR context)
{
    struct resource_inventory *inventory = (struct resource_inventory *)context;
    if (!IS_INTRESOURCE(type) || (ULONG_PTR)type != 16 || !IS_INTRESOURCE(name) ||
        (ULONG_PTR)name != 1 || lang != 0 || ++inventory->leaves != 1)
        fatal("ANSI resource inventory");
    inventory->resource = FindResourceExA(module, type, name, lang);
    return inventory->resource != NULL;
}
static BOOL CALLBACK resource_name_a(HMODULE module, LPCSTR type, LPSTR name, LONG_PTR context)
{
    struct resource_inventory *inventory = (struct resource_inventory *)context;
    if (!IS_INTRESOURCE(name) || (ULONG_PTR)name != 1 || ++inventory->names != 1)
        fatal("ANSI resource name");
    return EnumResourceLanguagesA(module, type, name, resource_language_a, context);
}
static BOOL CALLBACK resource_type_a(HMODULE module, LPSTR type, LONG_PTR context)
{
    struct resource_inventory *inventory = (struct resource_inventory *)context;
    if (!IS_INTRESOURCE(type) || (ULONG_PTR)type != 16 || ++inventory->types != 1)
        fatal("ANSI resource type");
    return EnumResourceNamesA(module, type, resource_name_a, context);
}
static void resource_bytes(HMODULE module, const char *mode, const char *stage, int altered)
{
    struct resource_inventory inventory = {0, 0, 0, NULL}, ansi = {0, 0, 0, NULL};
    HGLOBAL loaded;
    const BYTE *bytes;
    DWORD size, i;
    if (!EnumResourceTypesW(module, resource_type, (LONG_PTR)&inventory) ||
        inventory.types != 1 || inventory.names != 1 || inventory.leaves != 1)
        fatal("resource inventory must contain exactly RT_VERSION/1/0");
    if (!EnumResourceTypesA(module, resource_type_a, (LONG_PTR)&ansi) ||
        ansi.types != 1 || ansi.names != 1 || ansi.leaves != 1 || ansi.resource != inventory.resource ||
        FindResourceW(module, MAKEINTRESOURCEW(1), MAKEINTRESOURCEW(16)) != inventory.resource ||
        FindResourceA(module, MAKEINTRESOURCEA(1), MAKEINTRESOURCEA(16)) != inventory.resource ||
        FindResourceExA(module, MAKEINTRESOURCEA(16), MAKEINTRESOURCEA(1), 0) != inventory.resource)
        fatal("resource A/W lookup or enumeration mismatch");
    size = SizeofResource(module, inventory.resource);
    loaded = LoadResource(module, inventory.resource);
    bytes = loaded ? (const BYTE *)LockResource(loaded) : NULL;
    if (size != 884 || !bytes) fatal("resource payload length/load/lock");
    if (FreeResource(loaded) || LockResource(loaded) != bytes || SizeofResource(module, inventory.resource) != size)
        fatal("resource obsolete FreeResource lifecycle");
    version_queries(bytes, size, altered);
    printf("resource mode=%s stage=%s types=1 names=1 leaves=1 type=16 id=1 lang=0000 len=%lu apis=AW-ex-enum-size-load-lock-free query=1 data=",
           mode, stage, (unsigned long)size);
    for (i = 0; i < size; ++i) printf("%02x", (unsigned int)bytes[i]);
    putchar('\n');
}
static HMODULE resource_load(const char *path, DWORD flags, unsigned int tag, int report)
{
    HMODULE module = flags ? LoadLibraryExA(path, NULL, flags) : load_module(path, report);
    HMODULE registered = GetModuleHandleA(path);
    if (!module || ((ULONG_PTR)module & 3) != tag ||
        (tag == 0 ? registered != module : registered != NULL))
        fatal("resource load tag/registration");
    if (!tag) audit_loader(module, "resource", 0);
    return module;
}
static void resource_release(HMODULE module, const char *path, int final)
{
    if (!FreeLibrary(module)) fatal("resource FreeLibrary");
    if (final && GetModuleHandleA(path)) fatal("resource final unload still registered");
}
static void resource_lifecycles(const char *path, int wrong, int altered)
{
    static const char *modes[] = {"normal", "datafile", "image_resource"};
    static const DWORD flags[] = {0, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE};
    SIZE_T i;
    if (strlen(path) < 3 || path[1] != ':' || path[2] != '\\' || GetModuleHandleA("d3d8thk.dll"))
        fatal("resource absolute path/preexisting module");
    for (i = 0; i < ARRAY_COUNT(modes); ++i)
    {
        HMODULE first = resource_load(path, flags[i], (unsigned int)i, i == 0);
        HMODULE repeated, reload;
        printf("resource-load mode=%s stage=first tag=%u registered=%u\n", modes[i], (unsigned int)i, i == 0);
        resource_bytes(wrong ? GetModuleHandleA(NULL) : first, modes[i], "first", altered);
        repeated = resource_load(path, flags[i], (unsigned int)i, 0);
        if ((repeated == first) != (i == 0)) fatal("resource repeated handle identity");
        printf("resource-repeat mode=%s same=%u\n", modes[i], repeated == first);
        resource_bytes(repeated, modes[i], "repeat", altered);
        resource_release(repeated, path, 0);
        if (i == 0 && GetModuleHandleA(path) != first) fatal("resource refcount did not retain first");
        printf("resource-free mode=%s stage=repeat retained=1\n", modes[i]);
        resource_bytes(first, modes[i], "retained", altered);
        resource_release(first, path, 1);
        printf("resource-free mode=%s stage=final absent=1\n", modes[i]);
        reload = resource_load(path, flags[i], (unsigned int)i, 0);
        printf("resource-load mode=%s stage=reload tag=%u registered=%u\n", modes[i], (unsigned int)i, i == 0);
        resource_bytes(reload, modes[i], "reload", altered);
        resource_release(reload, path, 1);
        printf("resource-free mode=%s stage=reload absent=1\n", modes[i]);
    }
    printf("resources complete modes=3 loads=9 unloads=9 leaves=12\n");
}
