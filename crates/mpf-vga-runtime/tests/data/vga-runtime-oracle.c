/* The vga image is a native-subsystem data image, not a PE DLL. No static vga import. */
#define _WIN32_WINNT 0x0601
#define UNICODE
#define _UNICODE
#include <windows.h>
#include <winver.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define SENTINEL 0x13579bdfu
static void die(const char *s)
{
    fprintf(stderr, "probe failure: %s error=%lu\n", s, (unsigned long)GetLastError());
    ExitProcess(90);
}
static void hex(const void *p, size_t n)
{
    const BYTE *b = p;
    size_t i;
    for (i = 0; i < n; ++i) printf("%02x", b[i]);
}
static void identifier(LPCWSTR s)
{
    size_t i;
    if (IS_INTRESOURCE(s)) printf("i%04x", (unsigned)(uintptr_t)s);
    else {
        putchar('s');
        for (i = 0; i < 256 && s[i]; ++i) printf("%04x", (unsigned)s[i]);
        if (i == 256) die("unbounded resource name");
    }
}
static BYTE *read_image(LPCWSTR path, DWORD *size)
{
    HANDLE f = CreateFileW(path, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);
    DWORD read;
    BYTE *b;
    if (f == INVALID_HANDLE_VALUE) die("read image");
    *size = GetFileSize(f, NULL);
    if (*size < 256 || *size > 16 * 1024 * 1024) die("file size");
    b = malloc(*size);
    if (!b || !ReadFile(f, b, *size, &read, NULL) || read != *size || !CloseHandle(f)) die("read/close image");
    return b;
}
static void identity(HMODULE module, LPCWSTR path)
{
    const BYTE *base = (const BYTE *)((uintptr_t)module & ~(uintptr_t)3);
    const IMAGE_DOS_HEADER *dos = (const IMAGE_DOS_HEADER *)base;
    const IMAGE_NT_HEADERS *nt;
    DWORD size;
    BYTE *file = read_image(path, &size);
    const IMAGE_DOS_HEADER *fdos = (const IMAGE_DOS_HEADER *)file;
    const IMAGE_NT_HEADERS *fnt;
    WCHAR actual[1024];
    DWORD n;
    if (fdos->e_magic != IMAGE_DOS_SIGNATURE || fdos->e_lfanew < 64 ||
        (DWORD)fdos->e_lfanew > size - sizeof(*fnt)) die("file DOS header");
    fnt = (const IMAGE_NT_HEADERS *)(file + fdos->e_lfanew);
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew != fdos->e_lfanew) die("mapped DOS identity");
    nt = (const IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE || memcmp(nt, fnt, sizeof(*nt))) die("mapped PE identity");
    /* Check the DOS stub/marker as well as the architecture-specific NT header.
       Raw datafile mappings additionally cover the entire original file. */
    if (nt->OptionalHeader.SizeOfHeaders > size || memcmp(base, file, nt->OptionalHeader.SizeOfHeaders)) die("mapped header byte identity");
    if (((uintptr_t)module & 3) == 1 && memcmp(base, file, size)) die("datafile byte identity");
    SetLastError(SENTINEL);
    n = GetModuleFileNameW(module, actual, COUNT(actual));
    printf("identity machine=%04x magic=%04x dll=%u subsystem=%u tag=%u path=%lu error=%lu\n",
        nt->FileHeader.Machine, nt->OptionalHeader.Magic,
        !!(nt->FileHeader.Characteristics & IMAGE_FILE_DLL), nt->OptionalHeader.Subsystem,
        (unsigned)((uintptr_t)module & 3), (unsigned long)!!n, (unsigned long)GetLastError());
    if (n) {
        if (n >= COUNT(actual) || lstrcmpiW(actual, path)) die("loaded absolute path mismatch");
        fprintf(stderr, "loaded module: %ls\n", actual);
    } else fprintf(stderr, "datafile source: %ls\n", path);
    free(file);
}
static void absent_exports(HMODULE module)
{
    static const char *names[] = {"DriverEntry", "DllMain", "DllRegisterServer", "vga", "Vga", "NoSuchExport"};
    static const WORD ordinals[] = {1, 2, 65535};
    size_t i;
    for (i = 0; i < COUNT(names) + COUNT(ordinals); ++i) {
        FARPROC p;
        SetLastError(SENTINEL);
        p = GetProcAddress(module, i < COUNT(names) ? names[i] : MAKEINTRESOURCEA(ordinals[i - COUNT(names)]));
        printf("export index=%u present=%u error=%lu\n", (unsigned)i, !!p, (unsigned long)GetLastError());
        if (p) die("unexpected export");
    }
}
static const BYTE *file_rva(const BYTE *file, DWORD size, DWORD rva, DWORD length)
{
    const IMAGE_DOS_HEADER *dos = (const IMAGE_DOS_HEADER *)file;
    const IMAGE_NT_HEADERS *nt = (const IMAGE_NT_HEADERS *)(file + dos->e_lfanew);
    const IMAGE_SECTION_HEADER *sections = IMAGE_FIRST_SECTION(nt);
    unsigned i;
    if ((const BYTE *)(sections + nt->FileHeader.NumberOfSections) > file + size) die("file section bounds");
    if (rva < nt->OptionalHeader.SizeOfHeaders && (uint64_t)rva + length <= nt->OptionalHeader.SizeOfHeaders &&
        (uint64_t)rva + length <= size) return file + rva;
    for (i = 0; i < nt->FileHeader.NumberOfSections; ++i) {
        if (rva >= sections[i].VirtualAddress) {
            uint64_t delta = (uint64_t)rva - sections[i].VirtualAddress;
            uint64_t offset = (uint64_t)sections[i].PointerToRawData + delta;
            if (delta + length <= sections[i].SizeOfRawData && offset + length <= size) return file + offset;
        }
    }
    die("unbacked file RVA"); return NULL;
}
static void version_leaf(HMODULE module, LPCWSTR path, const char *phase)
{
    DWORD size, length, expected_length, offset = 0;
    BYTE *file = read_image(path, &size);
    const IMAGE_DOS_HEADER *dos = (const IMAGE_DOS_HEADER *)file;
    const IMAGE_NT_HEADERS *nt = (const IMAGE_NT_HEADERS *)(file + dos->e_lfanew);
    const IMAGE_DATA_DIRECTORY *dir = &nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_RESOURCE];
    const BYTE *tree = file_rva(file, size, dir->VirtualAddress, dir->Size);
    static const DWORD ids[] = {16, 1, 0};
    const IMAGE_RESOURCE_DATA_ENTRY *entry;
    HRSRC resource;
    HGLOBAL loaded;
    const void *actual;
    const BYTE *expected;
    unsigned i;
    for (i = 0; i < COUNT(ids); ++i) {
        const IMAGE_RESOURCE_DIRECTORY *table;
        const IMAGE_RESOURCE_DIRECTORY_ENTRY *child;
        if (offset > dir->Size || dir->Size - offset < 24) die("file resource directory bounds");
        table = (const IMAGE_RESOURCE_DIRECTORY *)(tree + offset);
        child = (const IMAGE_RESOURCE_DIRECTORY_ENTRY *)(table + 1);
        if (table->NumberOfNamedEntries || table->NumberOfIdEntries != 1 || child->Name != ids[i] ||
            !!child->DataIsDirectory != (i < 2)) die("file version inventory");
        offset = child->OffsetToData & 0x7fffffffu;
    }
    if (offset > dir->Size || dir->Size - offset < sizeof(*entry)) die("file resource leaf bounds");
    entry = (const IMAGE_RESOURCE_DATA_ENTRY *)(tree + offset);
    expected_length = entry->Size;
    if (expected_length != 868) die("file version leaf size");
    expected = file_rva(file, size, entry->OffsetToData, expected_length);
    resource = FindResourceExW(module, RT_VERSION, MAKEINTRESOURCEW(1), 0);
    if (!resource || !(length = SizeofResource(module, resource)) || length != expected_length ||
        !(loaded = LoadResource(module, resource)) || !(actual = LockResource(loaded)) ||
        memcmp(actual, expected, length)) die("mapped version leaf byte identity");
    printf("handle phase=%s len=%lu data=", phase, (unsigned long)length); hex(actual, length); putchar('\n');
    free(file);
}
static void checked_handle(HMODULE module, LPCWSTR path, const char *phase)
{
    identity(module, path);
    version_leaf(module, path, phase);
}
static LPCWSTR substitute_path;
static unsigned substitute_stage;
static void loads(LPCWSTR path, DWORD flags, const char *label)
{
    HMODULE first, second, reload;
    BOOL freed;
    DWORD error;
    SetLastError(SENTINEL);
    first = flags ? LoadLibraryExW(path, NULL, flags) : LoadLibraryW(path);
    error = GetLastError();
    printf("load mode=%s success=%u error=%lu\n", label, !!first, (unsigned long)error);
    if (!first) {
        SetLastError(SENTINEL);
        second = flags ? LoadLibraryExW(path, NULL, flags) : LoadLibraryW(path);
        error = GetLastError();
        printf("load-retry mode=%s success=%u error=%lu\n", label, !!second, (unsigned long)error);
        if (second) die("inconsistent failed load retry");
        return;
    }
    checked_handle(first, path, "first");
    absent_exports(first);
    SetLastError(SENTINEL);
    second = flags ? LoadLibraryExW(substitute_stage == 1 ? substitute_path : path, NULL, flags) : LoadLibraryW(path);
    error = GetLastError();
    printf("repeat mode=%s success=%u same=%u error=%lu\n", label, !!second, first == second, (unsigned long)error);
    if (!second) die("repeat load");
    checked_handle(second, path, "repeat");
    SetLastError(SENTINEL);
    freed = FreeLibrary(second); error = GetLastError();
    printf("free-repeat mode=%s success=%u error=%lu\n", label, !!freed, (unsigned long)error);
    if (!freed) die("free repeated handle");
    /* Prove the first reference remains usable without dereferencing a freed handle. */
    checked_handle(first, path, "retained");
    SetLastError(SENTINEL);
    freed = FreeLibrary(first); error = GetLastError();
    printf("free-final mode=%s success=%u error=%lu\n", label, !!freed, (unsigned long)error);
    if (!freed) die("free final handle");
    SetLastError(SENTINEL);
    first = GetModuleHandleW(path); error = GetLastError();
    printf("after-free mode=%s registered=%u error=%lu\n", label, !!first, (unsigned long)error);
    SetLastError(SENTINEL);
    reload = flags ? LoadLibraryExW(substitute_stage == 2 ? substitute_path : path, NULL, flags) : LoadLibraryW(path);
    error = GetLastError();
    printf("reload mode=%s success=%u error=%lu\n", label, !!reload, (unsigned long)error);
    if (!reload) die("reload load");
    checked_handle(reload, path, "reload");
    SetLastError(SENTINEL);
    freed = FreeLibrary(reload); error = GetLastError();
    printf("free-reload mode=%s success=%u error=%lu\n", label, !!freed, (unsigned long)error);
    if (!freed) die("free reload");
}
struct inventory { unsigned types, names, leaves, versions; };
static BOOL CALLBACK language(HMODULE m, LPCWSTR type, LPCWSTR name, WORD lang, LONG_PTR param)
{
    struct inventory *inv = (struct inventory *)param;
    HRSRC r = FindResourceExW(m, type, name, lang);
    HGLOBAL h;
    const void *p;
    DWORD size;
    if (!r || !(size = SizeofResource(m, r)) || size > 4 * 1024 * 1024 ||
        !(h = LoadResource(m, r)) || !(p = LockResource(h))) die("resource data");
    if (++inv->leaves > 128) die("resource leaf bound");
    printf("resource type="); identifier(type); printf(" id="); identifier(name);
    printf(" lang=%04x len=%lu\n", lang, (unsigned long)size);
    if (type == RT_VERSION) {
        ++inv->versions;
        printf("version id="); identifier(name);
        printf(" lang=%04x len=%lu data=", lang, (unsigned long)size); hex(p, size); putchar('\n');
    }
    return TRUE;
}
static BOOL CALLBACK name(HMODULE m, LPCWSTR type, LPWSTR id, LONG_PTR param)
{
    struct inventory *inv = (struct inventory *)param;
    if (++inv->names > 128 || !EnumResourceLanguagesW(m, type, id, language, param)) die("resource languages");
    return TRUE;
}
static BOOL CALLBACK type(HMODULE m, LPWSTR t, LONG_PTR param)
{
    struct inventory *inv = (struct inventory *)param;
    if (++inv->types > 128 || !EnumResourceNamesW(m, t, name, param)) die("resource names");
    return TRUE;
}
static BOOL CALLBACK count_name(HMODULE m, LPCWSTR t, LPWSTR n, LONG_PTR p)
{ (void)m; (void)t; (void)n; ++*(unsigned *)p; return TRUE; }
static BOOL CALLBACK count_language(HMODULE m, LPCWSTR t, LPCWSTR n, WORD l, LONG_PTR p)
{ (void)m; (void)t; (void)n; (void)l; ++*(unsigned *)p; return TRUE; }
static void resource_api(HMODULE module)
{
    HRSRC reference, r;
    HGLOBAL loaded;
    void *locked;
    DWORD size, error;
    BOOL ok;
    unsigned calls;
    reference = FindResourceExW(module, RT_VERSION, MAKEINTRESOURCEW(1), 0);
    if (!reference) die("resource API reference");
#define FIND(label, expression) do { SetLastError(SENTINEL); r = (expression); error = GetLastError(); \
    printf("resource-api %s success=%u same=%u error=%lu\n", label, !!r, r == reference, (unsigned long)error); } while (0)
    FIND("find-W", FindResourceW(module, MAKEINTRESOURCEW(1), RT_VERSION));
    FIND("find-A", FindResourceA(module, MAKEINTRESOURCEA(1), MAKEINTRESOURCEA(16)));
    FIND("find-ex-neutral", FindResourceExW(module, RT_VERSION, MAKEINTRESOURCEW(1), 0));
    SetLastError(SENTINEL); size = SizeofResource(module, reference); error = GetLastError();
    printf("resource-api size value=%lu error=%lu\n", (unsigned long)size, (unsigned long)error);
    SetLastError(SENTINEL); loaded = LoadResource(module, reference); error = GetLastError();
    printf("resource-api load success=%u error=%lu\n", !!loaded, (unsigned long)error);
    if (!loaded) die("resource API load");
    SetLastError(SENTINEL); locked = LockResource(loaded); error = GetLastError();
    printf("resource-api lock success=%u error=%lu\n", !!locked, (unsigned long)error);
    if (!locked) die("resource API lock");
    FIND("missing-type", FindResourceExW(module, MAKEINTRESOURCEW(1337), MAKEINTRESOURCEW(1), 0));
    FIND("missing-name", FindResourceExW(module, RT_VERSION, MAKEINTRESOURCEW(2), 0));
    FIND("missing-language", FindResourceExW(module, RT_VERSION, MAKEINTRESOURCEW(1), 0x0411));
#undef FIND
    calls = 0; SetLastError(SENTINEL);
    ok = EnumResourceNamesW(module, MAKEINTRESOURCEW(1337), count_name, (LONG_PTR)&calls); error = GetLastError();
    printf("resource-api enum-missing-type success=%u calls=%u error=%lu\n", !!ok, calls, (unsigned long)error);
    calls = 0; SetLastError(SENTINEL);
    ok = EnumResourceLanguagesW(module, RT_VERSION, MAKEINTRESOURCEW(2), count_language, (LONG_PTR)&calls); error = GetLastError();
    printf("resource-api enum-missing-name success=%u calls=%u error=%lu\n", !!ok, calls, (unsigned long)error);
    SetLastError(SENTINEL); ok = FreeResource(loaded); error = GetLastError();
    printf("resource-api free success=%u error=%lu\n", !!ok, (unsigned long)error);
}
static void version_queries(void *buffer, const char *label)
{
    static const char *keys[] = {"CompanyName", "FileDescription", "FileVersion", "InternalName",
        "LegalCopyright", "OriginalFilename", "ProductName", "ProductVersion", "NoSuchField"};
    void *p = NULL;
    UINT size = 0;
    BOOL ok;
    size_t i;
    SetLastError(SENTINEL);
    ok = VerQueryValueW(buffer, L"\\", &p, &size);
    printf("query api=%s key=root success=%u len=%u error=%lu data=", label, !!ok, size, (unsigned long)GetLastError());
    if (ok) { if (size != sizeof(VS_FIXEDFILEINFO)) die("fixed info size"); hex(p, size); }
    putchar('\n');
    p = NULL; size = 0; SetLastError(SENTINEL);
    ok = VerQueryValueW(buffer, L"\\VarFileInfo\\Translation", &p, &size);
    printf("query api=%s key=Translation success=%u len=%u error=%lu data=", label, !!ok, size, (unsigned long)GetLastError());
    if (ok) { if (size > 128) die("translation size"); hex(p, size); }
    putchar('\n');
    for (i = 0; i < COUNT(keys); ++i) {
        WCHAR key[256];
        char key_a[256];
        snprintf(key_a, sizeof(key_a), "\\StringFileInfo\\040904B0\\%s", keys[i]);
        if (!MultiByteToWideChar(CP_ACP, 0, key_a, -1, key, COUNT(key))) die("query key");
        p = NULL; size = 0; SetLastError(SENTINEL);
        ok = VerQueryValueW(buffer, key, &p, &size);
        printf("query api=%s key=%s encoding=W success=%u len=%u error=%lu data=", label, keys[i], !!ok, size, (unsigned long)GetLastError());
        if (ok) { if (size > 1024) die("query size"); hex(p, size * sizeof(WCHAR)); }
        putchar('\n');
        p = NULL; size = 0; SetLastError(SENTINEL);
        ok = VerQueryValueA(buffer, key_a, &p, &size);
        printf("query api=%s key=%s encoding=A success=%u len=%u error=%lu data=", label, keys[i], !!ok, size, (unsigned long)GetLastError());
        if (ok) { if (size > 1024) die("query size"); hex(p, size); }
        putchar('\n');
    }
}
static void version_api(LPCWSTR path)
{
    typedef DWORD (WINAPI *size_ex_fn)(DWORD, LPCWSTR, LPDWORD);
    typedef BOOL (WINAPI *info_ex_fn)(DWORD, LPCWSTR, DWORD, DWORD, LPVOID);
    size_ex_fn size_ex;
    info_ex_fn info_ex;
    HMODULE version = GetModuleHandleW(L"version.dll");
    FARPROC proc;
    unsigned i;
    char path_a[1024];
    /* Some installed i686 MinGW import libraries omit these exports. Resolve,
       never skip, the actual Wine APIs on both architectures. */
    if (!version || !(proc = GetProcAddress(version, "GetFileVersionInfoSizeExW"))) die("version SizeExW export");
    memcpy(&size_ex, &proc, sizeof(size_ex));
    if (!(proc = GetProcAddress(version, "GetFileVersionInfoExW"))) die("version InfoExW export");
    memcpy(&info_ex, &proc, sizeof(info_ex));
    if (!WideCharToMultiByte(CP_ACP, 0, path, -1, path_a, sizeof(path_a), NULL, NULL)) die("ANSI path");
    for (i = 0; i < 5; ++i) {
        static const char *labels[] = {"W", "A", "Ex0", "Ex1", "Ex2"};
        DWORD dummy = SENTINEL, size, error;
        void *buffer;
        BOOL ok;
        SetLastError(SENTINEL);
        if (i == 0) size = GetFileVersionInfoSizeW(path, &dummy);
        else if (i == 1) size = GetFileVersionInfoSizeA(path_a, &dummy);
        else size = size_ex(i - 2, path, &dummy);
        error = GetLastError();
        printf("version-size api=%s size=%lu handle=%lu error=%lu\n", labels[i], (unsigned long)size, (unsigned long)dummy, (unsigned long)error);
        if (!size) continue;
        if (size > 1024 * 1024) die("version API size");
        buffer = calloc(1, size);
        if (!buffer) die("version allocation");
        SetLastError(SENTINEL);
        if (i == 0) ok = GetFileVersionInfoW(path, 0, size, buffer);
        else if (i == 1) ok = GetFileVersionInfoA(path_a, 0, size, buffer);
        else ok = info_ex(i - 2, path, 0, size, buffer);
        error = GetLastError();
        printf("version-info api=%s success=%u error=%lu\n", labels[i], !!ok, (unsigned long)error);
        if (!ok) die("version API load");
        version_queries(buffer, labels[i]);
        free(buffer);
    }
}
int main(int argc, char **argv)
{
    WCHAR path[1024], wrong[1024];
    HMODULE module;
    struct inventory inv = {0};
    DWORD error;
    BOOL ok;
    if ((argc != 3 && argc != 4) || !MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, argv[2], -1, path, COUNT(path)) ||
        !((path[0] == 'Z' || path[0] == 'C') && path[1] == ':' && path[2] == '\\')) die("mode and absolute path required");
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    if (argc == 4) {
        if ((!strcmp(argv[1], "--substitute-repeat") ? (substitute_stage = 1) :
             !strcmp(argv[1], "--substitute-reload") ? (substitute_stage = 2) : 0) == 0 ||
            !MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, argv[3], -1, wrong, COUNT(wrong))) die("substitution control arguments");
        substitute_path = wrong;
        loads(path, LOAD_LIBRARY_AS_DATAFILE, "datafile");
    } else if (!strcmp(argv[1], "--load")) {
        loads(path, 0, "ordinary");
        loads(path, LOAD_LIBRARY_AS_DATAFILE, "datafile");
    } else if (!strcmp(argv[1], "--language-control")) {
        HRSRC r;
        HGLOBAL h;
        const void *bytes;
        DWORD length;
        module = LoadLibraryExW(path, NULL, LOAD_LIBRARY_AS_DATAFILE);
        if (!module) die("language control load");
        identity(module, path);
        SetLastError(SENTINEL); r = FindResourceExW(module, RT_VERSION, MAKEINTRESOURCEW(1), 0x0410); error = GetLastError();
        printf("language known success=%u error=%lu\n", !!r, (unsigned long)error);
        if (!r || !(length = SizeofResource(module, r)) || length != 868 ||
            !(h = LoadResource(module, r)) || !(bytes = LockResource(h))) die("language control leaf");
        printf("version id=i0001 lang=0410 len=%lu data=", (unsigned long)length); hex(bytes, length); putchar('\n');
        puts("versions count=1");
        SetLastError(SENTINEL); r = FindResourceExW(module, RT_VERSION, MAKEINTRESOURCEW(1), 0x0411); error = GetLastError();
        printf("language missing-W success=%u error=%lu\n", !!r, (unsigned long)error);
        SetLastError(SENTINEL); r = FindResourceExA(module, MAKEINTRESOURCEA(16), MAKEINTRESOURCEA(1), 0x0411); error = GetLastError();
        printf("language missing-A success=%u error=%lu\n", !!r, (unsigned long)error);
        if (!FreeLibrary(module)) die("language control free");
    } else if (!strcmp(argv[1], "--resources") || !strcmp(argv[1], "--resources-ordinary")) {
        module = !strcmp(argv[1], "--resources-ordinary") ? LoadLibraryW(path) : LoadLibraryExW(path, NULL, LOAD_LIBRARY_AS_DATAFILE);
        if (!module) die("resource load");
        identity(module, path);
        SetLastError(SENTINEL);
        ok = EnumResourceTypesW(module, type, (LONG_PTR)&inv); error = GetLastError();
        printf("inventory success=%u types=%u names=%u leaves=%u error=%lu\n", !!ok, inv.types, inv.names, inv.leaves, (unsigned long)error);
        if (!ok && error != ERROR_RESOURCE_DATA_NOT_FOUND && error != ERROR_RESOURCE_TYPE_NOT_FOUND) die("resource enumeration");
        printf("versions count=%u\n", inv.versions);
        if (inv.versions) resource_api(module);
        if (!FreeLibrary(module)) die("free resource handle");
        version_api(path);
    } else if (!strcmp(argv[1], "--missing")) {
        SetLastError(SENTINEL); module = LoadLibraryW(path); error = GetLastError();
        printf("missing ordinary=%u error=%lu\n", !!module, (unsigned long)error);
        if (module) die("missing ordinary loaded");
        SetLastError(SENTINEL); module = LoadLibraryExW(path, NULL, LOAD_LIBRARY_AS_DATAFILE); error = GetLastError();
        printf("missing datafile=%u error=%lu\n", !!module, (unsigned long)error);
        if (module) die("missing datafile loaded");
        version_api(path);
    } else die("unknown mode");
    puts("complete");
    return 0;
}
