/* Independent Wine 11.22 mferror probe; no import library, no addresses in the
 * trace. Builtin and native candidates must print identical stdout; stderr
 * carries only loaded-module paths. Resource bytes and FormatMessageW output
 * are reported as FNV-1a hashes plus sizes. */
#include <windows.h>
#include <intrin.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define MAX_LANGS 64
#define MAX_IDS 256

static void die(const char *message)
{
    fprintf(stderr, "probe failure: %s last-error=%lu\n", message, (unsigned long)GetLastError());
    fflush(NULL);
    ExitProcess(90);
}

static uint32_t fnv(uint32_t h, const void *data, size_t size)
{
    const unsigned char *p = data;
    while (size--) { h ^= *p++; h *= 16777619u; }
    return h;
}
#define FNV_BASIS 2166136261u

static HMODULE base_of(HMODULE module)
{
    return (HMODULE)((ULONG_PTR)module & ~(ULONG_PTR)3);
}

static IMAGE_NT_HEADERS *headers(HMODULE module)
{
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base_of(module);
    IMAGE_NT_HEADERS *nt;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew <= 0 || dos->e_lfanew > 0x100000)
        die("DOS header");
    nt = (IMAGE_NT_HEADERS *)((unsigned char *)dos + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE || nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR_MAGIC ||
        nt->OptionalHeader.NumberOfRvaAndSizes <= IMAGE_DIRECTORY_ENTRY_TLS)
        die("PE header");
    return nt;
}

static void metadata(HMODULE module)
{
    IMAGE_NT_HEADERS *nt = headers(module);
    IMAGE_DATA_DIRECTORY *dirs = nt->OptionalHeader.DataDirectory;
    IMAGE_SECTION_HEADER *s = IMAGE_FIRST_SECTION(nt);
    unsigned i, dlls = 0, executable = 0, writable = 0, resource_sections = 0;
    printf("header machine=%04x characteristics=%04x subsystem=%u subsystem-version=%u.%u os-version=%u.%u image-version=%u.%u dll-characteristics=%04x entry=%d\n",
           nt->FileHeader.Machine, nt->FileHeader.Characteristics, nt->OptionalHeader.Subsystem,
           nt->OptionalHeader.MajorSubsystemVersion, nt->OptionalHeader.MinorSubsystemVersion,
           nt->OptionalHeader.MajorOperatingSystemVersion, nt->OptionalHeader.MinorOperatingSystemVersion,
           nt->OptionalHeader.MajorImageVersion, nt->OptionalHeader.MinorImageVersion,
           nt->OptionalHeader.DllCharacteristics, nt->OptionalHeader.AddressOfEntryPoint != 0);
    if (dirs[IMAGE_DIRECTORY_ENTRY_IMPORT].Size) {
        IMAGE_IMPORT_DESCRIPTOR *imp = (IMAGE_IMPORT_DESCRIPTOR *)((unsigned char *)base_of(module) +
                                                                   dirs[IMAGE_DIRECTORY_ENTRY_IMPORT].VirtualAddress);
        for (i = 0; i < dirs[IMAGE_DIRECTORY_ENTRY_IMPORT].Size / sizeof(*imp); ++i)
            if (imp[i].Name || imp[i].FirstThunk || imp[i].OriginalFirstThunk) ++dlls;
    }
    for (i = 0; i < nt->FileHeader.NumberOfSections; ++i) {
        DWORD rva = dirs[IMAGE_DIRECTORY_ENTRY_RESOURCE].VirtualAddress;
        if (s[i].Characteristics & IMAGE_SCN_MEM_EXECUTE) ++executable;
        if (s[i].Characteristics & IMAGE_SCN_MEM_WRITE) ++writable;
        if (rva >= s[i].VirtualAddress && rva - s[i].VirtualAddress < s[i].Misc.VirtualSize &&
            !memcmp(s[i].Name, ".rsrc", 6))
            ++resource_sections;
    }
    printf("directories export=%lu imported-dlls=%u tls=%lu exception=%lu resource-in-rsrc=%u executable-sections=%u writable-sections=%u\n",
           (unsigned long)dirs[IMAGE_DIRECTORY_ENTRY_EXPORT].Size, dlls,
           (unsigned long)dirs[IMAGE_DIRECTORY_ENTRY_TLS].Size,
           (unsigned long)dirs[IMAGE_DIRECTORY_ENTRY_EXCEPTION].Size, resource_sections, executable, writable);
}

/* Enumeration state. */
static unsigned type_count, name_count;
static WORD langs[MAX_LANGS];
static unsigned lang_count;

static BOOL CALLBACK on_lang(HMODULE m, LPCWSTR t, LPCWSTR n, WORD lang, LONG_PTR p)
{
    (void)m; (void)t; (void)n; (void)p;
    if (lang_count == MAX_LANGS) die("too many languages");
    langs[lang_count++] = lang;
    return TRUE;
}
static BOOL CALLBACK on_name(HMODULE m, LPCWSTR t, LPWSTR n, LONG_PTR p)
{
    (void)p;
    if (!IS_INTRESOURCE(n)) die("string resource name");
    printf(" %u:%u", (unsigned)(ULONG_PTR)t, (unsigned)(ULONG_PTR)n);
    ++name_count;
    if (!EnumResourceLanguagesW(m, t, n, on_lang, 0)) die("EnumResourceLanguagesW");
    return TRUE;
}
static BOOL CALLBACK on_type(HMODULE m, LPWSTR t, LONG_PTR p)
{
    (void)p;
    if (!IS_INTRESOURCE(t)) die("string resource type");
    ++type_count;
    return EnumResourceNamesW(m, t, on_name, 0);
}

static const BYTE *leaf(HMODULE module, WORD lang, DWORD *size)
{
    HRSRC r = FindResourceExW(module, MAKEINTRESOURCEW(11), MAKEINTRESOURCEW(1), lang);
    HGLOBAL g;
    const BYTE *p;
    if (!r) return NULL;
    *size = SizeofResource(module, r);
    if (!(g = LoadResource(module, r)) || !(p = LockResource(g)) || !*size) die("load resource");
    return p;
}

/* Message IDs come from the table itself; strict structure checks first. */
static unsigned table_ids(const BYTE *p, DWORD size, DWORD *ids, unsigned *blocks, int *unicode)
{
    const MESSAGE_RESOURCE_DATA *data = (const MESSAGE_RESOURCE_DATA *)p;
    unsigned b, count = 0;
    DWORD id;
    *unicode = 1;
    if (size < 4 || data->NumberOfBlocks == 0 || data->NumberOfBlocks > 1024 ||
        4 + 12 * data->NumberOfBlocks > size)
        die("table header");
    *blocks = data->NumberOfBlocks;
    for (b = 0; b < data->NumberOfBlocks; ++b) {
        const MESSAGE_RESOURCE_BLOCK *blk = &data->Blocks[b];
        DWORD offset = blk->OffsetToEntries;
        if (blk->HighId < blk->LowId || (b && blk->LowId <= data->Blocks[b - 1].HighId)) die("block order");
        for (id = blk->LowId;; ++id) {
            const MESSAGE_RESOURCE_ENTRY *e = (const MESSAGE_RESOURCE_ENTRY *)(p + offset);
            if (offset + 4 > size || e->Length < 4 || offset + e->Length > size || e->Length % 4) die("entry");
            if (e->Flags != 1) *unicode = 0;
            if (count == MAX_IDS) die("too many ids");
            ids[count++] = id;
            offset += e->Length;
            if (id == blk->HighId) break;
        }
    }
    return count;
}

static uint32_t format_all(HMODULE module, WORD lang, const DWORD *ids, unsigned count, unsigned *found)
{
    uint32_t h = FNV_BASIS;
    unsigned i;
    *found = 0;
    for (i = 0; i < count; ++i) {
        WCHAR buffer[1024];
        DWORD n = FormatMessageW(FORMAT_MESSAGE_FROM_HMODULE | FORMAT_MESSAGE_IGNORE_INSERTS, module, ids[i], lang,
                                 buffer, COUNT(buffer), NULL);
        if (!n) continue;
        ++*found;
        h = fnv(h, buffer, (n + 1) * sizeof(WCHAR));
    }
    return h;
}

/* Full resource report: inventory, every leaf and every message per language.
 * Returns a hash of the report so lifecycle phases can be compared. */
static void resources(HMODULE module, int verbose)
{
    unsigned i;
    uint32_t all = FNV_BASIS;
    type_count = name_count = lang_count = 0;
    if (verbose) printf("names");
    else printf("names-again");
    if (!EnumResourceTypesW(module, on_type, 0)) die("EnumResourceTypesW");
    printf(" types=%u count=%u languages=%u\n", type_count, name_count, lang_count);
    if (verbose) {
        printf("languages");
        for (i = 0; i < lang_count; ++i) printf(" %04x", langs[i]);
        printf("\n");
    }
    for (i = 0; i < lang_count; ++i) {
        DWORD size = 0, ids[MAX_IDS];
        const BYTE *p = leaf(module, langs[i], &size);
        unsigned count, blocks, found;
        int unicode;
        uint32_t text;
        if (!p) die("enumerated language not found");
        count = table_ids(p, size, ids, &blocks, &unicode);
        text = format_all(module, langs[i], ids, count, &found);
        if (verbose)
            printf("leaf %04x size=%lu fnv=%08x blocks=%u entries=%u unicode=%d format-found=%u format-fnv=%08x\n",
                   langs[i], (unsigned long)size, fnv(FNV_BASIS, p, size), blocks, count, unicode, found, text);
        all = fnv(all, p, size);
        all = fnv(all, &text, sizeof(text));
    }
    printf("summary fnv=%08x\n", all);
}

static HMODULE load(const char *path, DWORD flags)
{
    char actual[MAX_PATH];
    HMODULE module = LoadLibraryExA(path, NULL, flags);
    if (!module) die("load/path");
    if (flags) fprintf(stderr, "loaded module: %s\n", path);
    else {
        if (!GetModuleFileNameA(module, actual, sizeof(actual))) die("load/path");
        fprintf(stderr, "loaded module: %s\n", actual);
    }
    return module;
}

struct ldr_entry {
    LIST_ENTRY load, memory, init;
    void *base, *entry;
    ULONG size;
    struct { USHORT length, maximum; WCHAR *buffer; } full, name;
    ULONG flags;
};

static int registered(HMODULE module, const char *label)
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
    head = (LIST_ENTRY *)((unsigned char *)peb[3] + 8 + sizeof(void *));
    for (item = head->Flink; item != head; item = item->Flink) {
        struct ldr_entry *e = CONTAINING_RECORD(item, struct ldr_entry, load);
        if (++steps > 4096) die("loader list not terminated");
        if (e->base != base_of(module)) continue;
        ++found;
        if (label)
            printf("ldr %s entry-null=%d image-dll=%d\n", label, e->entry == NULL, !!(e->flags & 0x00000004));
    }
    return found;
}

static void main_case(const char *path)
{
    HMODULE module, again, data;
    if (GetModuleHandleA("mferror.dll")) die("module preloaded");
    module = load(path, 0);
    if (GetModuleHandleA("mferror.dll") != module) die("module handle");
    metadata(module);
    if (registered(module, "attach") != 1) die("loader entry");
    if (GetProcAddress(module, "DllMain") || GetProcAddress(module, MAKEINTRESOURCEA(1))) die("unexpected export");
    resources(module, 1);
    again = LoadLibraryA(path);
    printf("repeat same-handle=%d\n", again == module);
    if (!FreeLibrary(again) || !FreeLibrary(module)) die("free");
    printf("unload gone=%d\n", GetModuleHandleA("mferror.dll") == NULL);
    module = load(path, 0);
    resources(module, 0);
    if (!FreeLibrary(module)) die("final free");
    printf("final gone=%d\n", GetModuleHandleA("mferror.dll") == NULL);
    data = load(path, LOAD_LIBRARY_AS_DATAFILE);
    printf("datafile tagged=%d registered=%d module-handle=%d\n", ((ULONG_PTR)data & 3) != 0,
           registered(data, NULL), GetModuleHandleA("mferror.dll") != NULL);
    resources(data, 0);
    if (!FreeLibrary(data)) die("free datafile");
    printf("datafile freed=1\n");
}

/* Loader fallbacks for absent languages and default lookups: recorded from the
 * builtin and required to match exactly. Results name the leaf they resolve to. */
static WORD resolved(HMODULE module, HRSRC r)
{
    unsigned i;
    DWORD size;
    const BYTE *p;
    HGLOBAL g;
    if (!r) return 0xffff;
    if (!(g = LoadResource(module, r)) || !(p = LockResource(g))) die("fallback load");
    for (i = 0; i < lang_count; ++i)
        if (leaf(module, langs[i], &size) == p) return langs[i];
    die("fallback leaf not enumerated");
    return 0;
}

static void fallback_case(const char *path)
{
    static const WORD probes[] = {0x0000, 0x0400, 0x0800, 0x0c00, 0x0407, 0x0419, 0x040c, 0x0415, 0x0809,
                                  0x0426, 0x0025, 0x0c0a, 0x7c04, 0x0026};
    HMODULE module = load(path, 0);
    unsigned i;
    WCHAR buffer[512];
    DWORD n;
    type_count = name_count = lang_count = 0;
    printf("names");
    if (!EnumResourceTypesW(module, on_type, 0)) die("EnumResourceTypesW");
    printf(" languages=%u\n", lang_count);
    printf("find-default %04x\n", resolved(module, FindResourceW(module, MAKEINTRESOURCEW(1), MAKEINTRESOURCEW(11))));
    for (i = 0; i < COUNT(probes); ++i) {
        HRSRC r;
        SetLastError(0xdead);
        r = FindResourceExW(module, MAKEINTRESOURCEW(11), MAKEINTRESOURCEW(1), probes[i]);
        printf("find %04x -> %04x error=%lu\n", probes[i], resolved(module, r), r ? 0ul : (unsigned long)GetLastError());
    }
    for (i = 0; i < COUNT(probes); ++i) {
        SetLastError(0xdead);
        n = FormatMessageW(FORMAT_MESSAGE_FROM_HMODULE | FORMAT_MESSAGE_IGNORE_INSERTS, module, 0xc00d36b1u,
                           probes[i], buffer, COUNT(buffer), NULL);
        printf("format %04x n=%lu fnv=%08x error=%lu\n", probes[i], (unsigned long)n,
               n ? fnv(FNV_BASIS, buffer, n * sizeof(WCHAR)) : 0, n ? 0ul : (unsigned long)GetLastError());
    }
    SetLastError(0xdead);
    n = FormatMessageW(FORMAT_MESSAGE_FROM_HMODULE | FORMAT_MESSAGE_IGNORE_INSERTS, module, 0xc00d36afu, 0x0409,
                       buffer, COUNT(buffer), NULL);
    printf("missing-id n=%lu error=%lu\n", (unsigned long)n, (unsigned long)GetLastError());
    SetLastError(0xdead);
    n = FormatMessageW(FORMAT_MESSAGE_FROM_HMODULE | FORMAT_MESSAGE_IGNORE_INSERTS, module, 0xc00d36b0u, 0x0409,
                       buffer, 4, NULL);
    printf("short-buffer n=%lu error=%lu\n", (unsigned long)n, (unsigned long)GetLastError());
    if (FindResourceExW(module, MAKEINTRESOURCEW(11), MAKEINTRESOURCEW(2), 0x0409) ||
        FindResourceExW(module, MAKEINTRESOURCEW(10), MAKEINTRESOURCEW(1), 0x0409) ||
        FindResourceExW(module, MAKEINTRESOURCEW(16), MAKEINTRESOURCEW(1), 0))
        die("unexpected resource");
    printf("absent name=2 rcdata=1 version=1\n");
    fflush(NULL);
    TerminateProcess(GetCurrentProcess(), 0);
}

int main(int argc, char **argv)
{
    if (argc == 3 && !strcmp(argv[1], "--main")) {
        main_case(argv[2]);
        return 0;
    }
    if (argc == 3 && !strcmp(argv[1], "--fallback")) fallback_case(argv[2]);
    die("usage");
    return 1;
}
