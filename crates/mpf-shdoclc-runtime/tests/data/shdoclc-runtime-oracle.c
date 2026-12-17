/* Independent Wine 11.22 shdoclc probe; no import library for the module, no
 * addresses in the trace. Builtin and native candidates must print identical
 * stdout; stderr carries only loaded-module paths. Resource bytes and loaded
 * texts are reported as FNV-1a hashes plus sizes. */
#include <windows.h>
#include <intrin.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
#define MAX_LEAVES 256
#define MAX_NAMES 16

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

/* Enumerated leaves: type id, name (id or string), language. */
struct leaf_key {
    WORD type, id, lang;
    WCHAR name[32];
};
static struct leaf_key leaves[MAX_LEAVES];
static unsigned leaf_count, type_count, name_count;

static void print_name(const struct leaf_key *k)
{
    if (k->name[0]) printf("%u:%ls", k->type, k->name);
    else printf("%u:%u", k->type, k->id);
}

static LPCWSTR name_of(const struct leaf_key *k)
{
    return k->name[0] ? k->name : MAKEINTRESOURCEW(k->id);
}

static BOOL CALLBACK on_lang(HMODULE m, LPCWSTR t, LPCWSTR n, WORD lang, LONG_PTR p)
{
    struct leaf_key *k;
    (void)m; (void)p;
    if (leaf_count == MAX_LEAVES) die("too many leaves");
    k = &leaves[leaf_count++];
    memset(k, 0, sizeof(*k));
    k->type = (WORD)(ULONG_PTR)t;
    k->lang = lang;
    if (IS_INTRESOURCE(n)) k->id = (WORD)(ULONG_PTR)n;
    else if (!n[0] || wcslen(n) >= COUNT(k->name)) die("resource name length");
    else wcscpy(k->name, n);
    return TRUE;
}
static BOOL CALLBACK on_name(HMODULE m, LPCWSTR t, LPWSTR n, LONG_PTR p)
{
    struct leaf_key k;
    (void)p;
    memset(&k, 0, sizeof(k));
    k.type = (WORD)(ULONG_PTR)t;
    if (IS_INTRESOURCE(n)) k.id = (WORD)(ULONG_PTR)n;
    else if (!n[0] || wcslen(n) >= COUNT(k.name)) die("resource name length");
    else wcscpy(k.name, n);
    printf(" ");
    print_name(&k);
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

static void enumerate(HMODULE module, const char *label)
{
    type_count = name_count = leaf_count = 0;
    printf("%s", label);
    if (!EnumResourceTypesW(module, on_type, 0)) die("EnumResourceTypesW");
    printf(" types=%u names=%u leaves=%u\n", type_count, name_count, leaf_count);
}

static const BYTE *leaf_data(HMODULE module, const struct leaf_key *k, DWORD *size)
{
    HRSRC r = FindResourceExW(module, MAKEINTRESOURCEW(k->type), name_of(k), k->lang);
    HGLOBAL g;
    const BYTE *p;
    if (!r) die("enumerated leaf not found");
    *size = SizeofResource(module, r);
    if (!(g = LoadResource(module, r)) || !(p = LockResource(g)) || !*size) die("load resource");
    return p;
}

/* Full resource report: inventory and every leaf. */
static void resources(HMODULE module, int verbose)
{
    unsigned i;
    uint32_t all = FNV_BASIS;
    enumerate(module, verbose ? "names" : "names-again");
    for (i = 0; i < leaf_count; ++i) {
        DWORD size = 0;
        const BYTE *p = leaf_data(module, &leaves[i], &size);
        if (verbose) {
            printf("leaf ");
            print_name(&leaves[i]);
            printf(" %04x size=%lu fnv=%08x\n", leaves[i].lang, (unsigned long)size, fnv(FNV_BASIS, p, size));
        }
        all = fnv(all, p, size);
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
    if (GetModuleHandleA("shdoclc.dll")) die("module preloaded");
    module = load(path, 0);
    if (GetModuleHandleA("shdoclc.dll") != module) die("module handle");
    metadata(module);
    if (registered(module, "attach") != 1) die("loader entry");
    if (GetProcAddress(module, "DllMain") || GetProcAddress(module, MAKEINTRESOURCEA(1))) die("unexpected export");
    resources(module, 1);
    again = LoadLibraryA(path);
    printf("repeat same-handle=%d\n", again == module);
    if (!FreeLibrary(again) || !FreeLibrary(module)) die("free");
    printf("unload gone=%d\n", GetModuleHandleA("shdoclc.dll") == NULL);
    module = load(path, 0);
    resources(module, 0);
    if (!FreeLibrary(module)) die("final free");
    printf("final gone=%d\n", GetModuleHandleA("shdoclc.dll") == NULL);
    data = load(path, LOAD_LIBRARY_AS_DATAFILE);
    printf("datafile tagged=%d registered=%d module-handle=%d\n", ((ULONG_PTR)data & 3) != 0,
           registered(data, NULL), GetModuleHandleA("shdoclc.dll") != NULL);
    resources(data, 0);
    if (!FreeLibrary(data)) die("free datafile");
    printf("datafile freed=1\n");
}

/* Which enumerated leaf a lookup resolves to. */
static const char *resolved(HMODULE module, HRSRC r, char *out)
{
    unsigned i;
    DWORD size;
    const BYTE *p;
    HGLOBAL g;
    if (!r) return "none";
    if (!(g = LoadResource(module, r)) || !(p = LockResource(g))) die("fallback load");
    for (i = 0; i < leaf_count; ++i)
        if (leaf_data(module, &leaves[i], &size) == p) {
            sprintf(out, "%04x", leaves[i].lang);
            return out;
        }
    die("fallback leaf not enumerated");
    return NULL;
}

static uint32_t wide_hash(const WCHAR *s, int n)
{
    return n > 0 ? fnv(FNV_BASIS, s, (size_t)n * sizeof(WCHAR)) : 0;
}

/* Loader fallbacks for absent languages, default lookups and LoadStringW:
 * recorded from the builtin and required to match exactly. */
static void fallback_case(const char *path)
{
    static const WORD probes[] = {0x0000, 0x0400, 0x0800, 0x0c00, 0x0407, 0x0419, 0x040c, 0x0415, 0x0809,
                                  0x0426, 0x0025, 0x0c0a, 0x7c04, 0x0029, 0x041e, 0x081a};
    static const struct { WORD type; const WCHAR *name; } names[] = {
        {4, MAKEINTRESOURCEW(24641)}, {6, MAKEINTRESOURCEW(139)}, {6, MAKEINTRESOURCEW(526)},
        {23, L"ERROR.HTM"}, {23, L"error.htm"}};
    static const UINT ids[] = {2213, 8403, 8404, 2212, 8405, 8400};
    HMODULE module = load(path, 0);
    unsigned i, j;
    char buf[8];
    enumerate(module, "names");
    for (j = 0; j < COUNT(names); ++j) {
        printf("find-default %u:", names[j].type);
        if (IS_INTRESOURCE(names[j].name)) printf("%u", (unsigned)(ULONG_PTR)names[j].name);
        else printf("%ls", names[j].name);
        printf(" -> %s\n", resolved(module, FindResourceW(module, names[j].name, MAKEINTRESOURCEW(names[j].type)), buf));
        for (i = 0; i < COUNT(probes); ++i) {
            HRSRC r;
            SetLastError(0xdead);
            r = FindResourceExW(module, MAKEINTRESOURCEW(names[j].type), names[j].name, probes[i]);
            printf(" %04x>%s/%lu", probes[i], resolved(module, r, buf), r ? 0ul : (unsigned long)GetLastError());
        }
        printf("\n");
    }
    for (i = 0; i < COUNT(ids); ++i) {
        WCHAR text[256];
        const WCHAR *direct = NULL;
        int n, m;
        SetLastError(0xdead);
        n = LoadStringW(module, ids[i], text, COUNT(text));
        printf("string %u n=%d fnv=%08x", ids[i], n, wide_hash(text, n));
        m = LoadStringW(module, ids[i], (WCHAR *)&direct, 0);
        printf(" direct=%d same=%d", m, m == n && (!m || !memcmp(direct, text, (size_t)n * sizeof(WCHAR))));
        n = LoadStringW(module, ids[i], text, 4);
        printf(" short=%d\n", n);
    }
    if (FindResourceExW(module, MAKEINTRESOURCEW(4), MAKEINTRESOURCEW(24640), 0x0409) ||
        FindResourceExW(module, MAKEINTRESOURCEW(6), MAKEINTRESOURCEW(140), 0x0409) ||
        FindResourceExW(module, MAKEINTRESOURCEW(16), MAKEINTRESOURCEW(1), 0) ||
        FindResourceExW(module, MAKEINTRESOURCEW(23), L"OTHER.HTM", 0x0409))
        die("unexpected resource");
    printf("absent menu=24640 string=140 version=1 html=OTHER.HTM\n");
    fflush(NULL);
    TerminateProcess(GetCurrentProcess(), 0);
}

/* Menu semantics through user32: every menu leaf loads and walks to the same
 * item tree. Recorded from the builtin. */
static uint32_t walk(HMENU menu, unsigned depth, unsigned *items)
{
    uint32_t h = FNV_BASIS;
    int i, count = GetMenuItemCount(menu);
    if (count < 0 || depth > 4) die("menu count");
    h = fnv(h, &count, sizeof(count));
    for (i = 0; i < count; ++i) {
        WCHAR text[256];
        MENUITEMINFOW info;
        memset(&info, 0, sizeof(info));
        info.cbSize = sizeof(info);
        info.fMask = MIIM_FTYPE | MIIM_STATE | MIIM_ID | MIIM_SUBMENU | MIIM_STRING;
        info.dwTypeData = text;
        info.cch = COUNT(text);
        text[0] = 0;
        if (!GetMenuItemInfoW(menu, i, TRUE, &info)) die("GetMenuItemInfoW");
        ++*items;
        h = fnv(h, &info.fType, sizeof(info.fType));
        h = fnv(h, &info.fState, sizeof(info.fState));
        /* A popup's wID is its submenu handle: not stable across processes. */
        if (!info.hSubMenu) h = fnv(h, &info.wID, sizeof(info.wID));
        h = fnv(h, text, info.cch * sizeof(WCHAR));
        if (info.hSubMenu) {
            uint32_t sub = walk(info.hSubMenu, depth + 1, items);
            h = fnv(h, &sub, sizeof(sub));
        }
    }
    return h;
}

static void menus_case(const char *path)
{
    HMODULE module = load(path, LOAD_LIBRARY_AS_DATAFILE);
    unsigned i;
    enumerate(module, "names");
    for (i = 0; i < leaf_count; ++i) {
        DWORD size;
        const BYTE *p;
        HMENU menu;
        unsigned items = 0;
        uint32_t h;
        if (leaves[i].type != 4) continue;
        p = leaf_data(module, &leaves[i], &size);
        if (!(menu = LoadMenuIndirectW(p))) die("LoadMenuIndirectW");
        h = walk(menu, 0, &items);
        printf("menu %04x popups=%d items=%u fnv=%08x\n", leaves[i].lang, GetMenuItemCount(menu), items, h);
        if (!DestroyMenu(menu)) die("DestroyMenu");
    }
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
    if (argc == 3 && !strcmp(argv[1], "--menus")) menus_case(argv[2]);
    die("usage");
    return 1;
}
