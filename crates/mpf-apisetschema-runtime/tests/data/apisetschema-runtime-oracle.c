/* Independent Wine 11.22 apisetschema probe; no import library for the module,
 * no addresses in the trace. Builtin and native candidates must print
 * identical stdout; stderr carries only loaded-module paths. Section and map
 * bytes are reported as FNV-1a hashes plus sizes.
 *
 * --main PATH  the module as LoadLibrary sees it: headers, sections, the
 *              .apiset namespace, load/unload, datafile and image-resource.
 * --map        PEB->ApiSetMap as ntdll published it at process start: where
 *              it lives, its bytes, every entry with ApiSetQueryApiSetPresence
 *              and ApiSetQueryApiSetPresenceEx, edge names, and loader
 *              resolution of api-set DLL names. */
#include <windows.h>
#include <intrin.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))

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

/* ApiSetSchema version 6 (include/winternl.h). */
typedef struct { ULONG Version, Size, Flags, Count, EntryOffset, HashOffset, HashFactor; } NS;
typedef struct { ULONG Flags, NameOffset, NameLength, HashedLength, ValueOffset, ValueCount; } NS_ENTRY;
typedef struct { ULONG Flags, NameOffset, NameLength, ValueOffset, ValueLength; } NS_VALUE;
typedef struct { ULONG Hash, Index; } NS_HASH;
typedef struct { USHORT Length, MaximumLength; WCHAR *Buffer; } USTR;
typedef LONG (WINAPI *presence_fn)(const USTR *, BOOLEAN *);
typedef LONG (WINAPI *presence_ex_fn)(const USTR *, BOOLEAN *, BOOLEAN *);

static HMODULE base_of(HMODULE module)
{
    return (HMODULE)((ULONG_PTR)module & ~(ULONG_PTR)3);
}

static IMAGE_NT_HEADERS *headers(const void *base)
{
    const IMAGE_DOS_HEADER *dos = base;
    IMAGE_NT_HEADERS *nt;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew <= 0 || dos->e_lfanew > 0x100000)
        die("DOS header");
    nt = (IMAGE_NT_HEADERS *)((unsigned char *)base + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE || nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR_MAGIC ||
        nt->OptionalHeader.NumberOfRvaAndSizes != IMAGE_NUMBEROF_DIRECTORY_ENTRIES)
        die("PE header");
    return nt;
}

static void metadata(HMODULE module)
{
    IMAGE_NT_HEADERS *nt = headers(base_of(module));
    IMAGE_DATA_DIRECTORY *dirs = nt->OptionalHeader.DataDirectory;
    unsigned i, used = 0;
    printf("header machine=%04x characteristics=%04x subsystem=%u subsystem-version=%u.%u os-version=%u.%u image-version=%u.%u dll-characteristics=%04x entry=%d\n",
           nt->FileHeader.Machine, nt->FileHeader.Characteristics, nt->OptionalHeader.Subsystem,
           nt->OptionalHeader.MajorSubsystemVersion, nt->OptionalHeader.MinorSubsystemVersion,
           nt->OptionalHeader.MajorOperatingSystemVersion, nt->OptionalHeader.MinorOperatingSystemVersion,
           nt->OptionalHeader.MajorImageVersion, nt->OptionalHeader.MinorImageVersion,
           nt->OptionalHeader.DllCharacteristics, nt->OptionalHeader.AddressOfEntryPoint != 0);
    for (i = 0; i < IMAGE_NUMBEROF_DIRECTORY_ENTRIES; ++i)
        if (i != IMAGE_DIRECTORY_ENTRY_DEBUG && (dirs[i].VirtualAddress || dirs[i].Size)) ++used;
    printf("directories used=%u\n", used);
}

/* The .apiset section of a mapping: image layout uses the RVA, a raw
 * datafile mapping uses the file offset (as ntdll's load_apiset_dll). Only
 * the machine-independent file header is used: under WoW64 the published
 * map comes from the 64-bit file. */
static const NS *apiset_section(const void *base, int raw, ULONG *vsize)
{
    const IMAGE_DOS_HEADER *dos = base;
    const IMAGE_FILE_HEADER *file;
    const IMAGE_SECTION_HEADER *s;
    unsigned i, found = 0, executable = 0, writable = 0;
    const NS *ns = NULL;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew <= 0 || dos->e_lfanew > 0x100000 ||
        *(const DWORD *)((const unsigned char *)base + dos->e_lfanew) != IMAGE_NT_SIGNATURE)
        die("section headers");
    file = (const IMAGE_FILE_HEADER *)((const unsigned char *)base + dos->e_lfanew + 4);
    s = (const IMAGE_SECTION_HEADER *)((const unsigned char *)(file + 1) + file->SizeOfOptionalHeader);
    for (i = 0; i < file->NumberOfSections; ++i) {
        if (s[i].Characteristics & IMAGE_SCN_MEM_EXECUTE) ++executable;
        if (s[i].Characteristics & IMAGE_SCN_MEM_WRITE) ++writable;
        if (memcmp(s[i].Name, ".apiset", 8)) continue;
        ++found;
        ns = (const NS *)((const unsigned char *)base + (raw ? s[i].PointerToRawData : s[i].VirtualAddress));
        *vsize = s[i].Misc.VirtualSize;
        printf("section .apiset characteristics=%08lx virtual-size=%lx\n",
               (unsigned long)s[i].Characteristics, (unsigned long)s[i].Misc.VirtualSize);
    }
    printf("sections apiset=%u executable=%u writable=%u\n", found, executable, writable);
    if (found != 1) die("apiset section count");
    return ns;
}

static void namespace_summary(const char *label, const NS *ns, ULONG limit)
{
    if (ns->Size > limit) die("namespace size");
    printf("%s version=%lu size=%lx flags=%lu count=%lu entry=%lx hash=%lx factor=%lu fnv=%08x\n", label,
           (unsigned long)ns->Version, (unsigned long)ns->Size, (unsigned long)ns->Flags,
           (unsigned long)ns->Count, (unsigned long)ns->EntryOffset, (unsigned long)ns->HashOffset,
           (unsigned long)ns->HashFactor, fnv(FNV_BASIS, ns, ns->Size));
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

static void **peb(void)
{
#ifdef _WIN64
    return (void **)__readgsqword(0x60);
#else
    return (void **)__readfsdword(0x30);
#endif
}

static int registered(HMODULE module, const char *label)
{
    LIST_ENTRY *head, *item;
    int found = 0;
    unsigned steps = 0;
    head = (LIST_ENTRY *)((unsigned char *)peb()[3] + 8 + sizeof(void *));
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

static void mapped_report(const char *label, HMODULE module, int raw)
{
    ULONG vsize = 0;
    const NS *ns = apiset_section(base_of(module), raw, &vsize);
    namespace_summary(label, ns, vsize);
}

static void main_case(const char *path)
{
    HMODULE module, again, data;
    if (GetModuleHandleA("apisetschema.dll")) die("module preloaded");
    module = load(path, 0);
    if (GetModuleHandleA("apisetschema.dll") != module) die("module handle");
    metadata(module);
    if (registered(module, "attach") != 1) die("loader entry");
    if (GetProcAddress(module, "DllMain") || GetProcAddress(module, MAKEINTRESOURCEA(1))) die("unexpected export");
    if (FindResourceA(module, MAKEINTRESOURCEA(1), MAKEINTRESOURCEA(16))) die("unexpected resource");
    mapped_report("namespace", module, 0);
    again = LoadLibraryA(path);
    printf("repeat same-handle=%d\n", again == module);
    if (!FreeLibrary(again) || !FreeLibrary(module)) die("free");
    printf("unload gone=%d\n", GetModuleHandleA("apisetschema.dll") == NULL);
    module = load(path, 0);
    mapped_report("namespace-again", module, 0);
    if (!FreeLibrary(module)) die("final free");
    printf("final gone=%d\n", GetModuleHandleA("apisetschema.dll") == NULL);
    data = load(path, LOAD_LIBRARY_AS_DATAFILE);
    printf("datafile tag=%d registered=%d module-handle=%d\n", (int)((ULONG_PTR)data & 3),
           registered(data, NULL), GetModuleHandleA("apisetschema.dll") != NULL);
    mapped_report("namespace-datafile", data, ((ULONG_PTR)data & 3) == 1);
    if (!FreeLibrary(data)) die("free datafile");
    data = load(path, LOAD_LIBRARY_AS_IMAGE_RESOURCE);
    printf("image-resource tag=%d registered=%d module-handle=%d\n", (int)((ULONG_PTR)data & 3),
           registered(data, NULL), GetModuleHandleA("apisetschema.dll") != NULL);
    mapped_report("namespace-image-resource", data, ((ULONG_PTR)data & 3) == 1);
    if (!FreeLibrary(data)) die("free image resource");
    printf("mappings freed=1\n");
}

static const NS *peb_map(void)
{
#ifdef _WIN64
    return *(const NS **)((unsigned char *)peb() + 0x68);
#else
    return *(const NS **)((unsigned char *)peb() + 0x38);
#endif
}

static void wide(const NS *ns, ULONG offset, ULONG length, char *out, size_t size)
{
    const WCHAR *w = (const WCHAR *)((const unsigned char *)ns + offset);
    ULONG i, n = length / sizeof(WCHAR);
    if (n + 1 > size) die("name length");
    for (i = 0; i < n; ++i) {
        if (w[i] < 0x20 || w[i] > 0x7e) die("non-ASCII name");
        out[i] = (char)w[i];
    }
    out[n] = 0;
}

static void presence(presence_fn query, presence_ex_fn query_ex, const char *name)
{
    WCHAR buffer[256];
    USTR s;
    BOOLEAN present = 0xcc, in_schema = 0xcc, present_ex = 0xcc;
    LONG status, status_ex;
    size_t i, n = strlen(name);
    if (n >= COUNT(buffer)) die("presence name");
    for (i = 0; i <= n; ++i) buffer[i] = (WCHAR)(unsigned char)name[i];
    s.Buffer = buffer;
    s.Length = (USHORT)(n * sizeof(WCHAR));
    s.MaximumLength = (USHORT)sizeof(buffer);
    status = query(&s, &present);
    status_ex = query_ex(&s, &in_schema, &present_ex);
    printf(" presence=%08lx/%d ex=%08lx/%d/%d\n", (unsigned long)status, present,
           (unsigned long)status_ex, in_schema, present_ex);
}

/* LoadLibrary of an api-set name: the module it resolved to, or the error. */
static void resolve(const char *name)
{
    HMODULE module;
    char path[MAX_PATH];
    char *base, *p;
    SetLastError(0xdead);
    module = LoadLibraryA(name);
    if (!module) {
        printf("resolve %s -> error=%lu\n", name, (unsigned long)GetLastError());
        return;
    }
    if (!GetModuleFileNameA(module, path, sizeof(path))) die("resolved path");
    base = strrchr(path, '\\');
    base = base ? base + 1 : path;
    for (p = base; *p; ++p) if (*p >= 'A' && *p <= 'Z') *p += 32;
    printf("resolve %s -> %s\n", name, base);
}

static void map_case(void)
{
    static const char *edges[] = {
        "api-ms-win-core-synch-l1-2-0", "API-MS-WIN-CORE-SYNCH-L1-2-0", "api-ms-win-core-synch-l1-2-9",
        "api-ms-win-core-synch-l1-2-0.dll", "api-ms-win-core-synch", "api-", "api-ms-win-nonexistent-l1-1-0",
        "ext-ms-win-nonexistent-l1-1-0", "nomatch-ms-win-core-synch-l1-2-0", "api-ms-win-deprecated-apis-legacy-l1-1-0",
    };
    static const char *loads[] = {
        "api-ms-win-core-synch-l1-2-0.dll", "API-MS-WIN-CORE-SYNCH-L1-2-0.DLL", "api-ms-win-core-synch-l1-2-9.dll",
        "api-ms-win-core-synch-l1-2-0", "api-ms-win-crt-runtime-l1-1-0.dll", "api-ms-win-core-com-l1-1-0.dll",
        "api-ms-win-security-base-l1-1-0.dll", "api-ms-win-core-rtlsupport-l1-1-0.dll",
        "api-ms-win-deprecated-apis-legacy-l1-1-0.dll", "api-ms-win-nonexistent-l1-1-0.dll",
    };
    HMODULE ntdll = GetModuleHandleA("ntdll.dll");
    presence_fn query = (presence_fn)(void *)GetProcAddress(ntdll, "ApiSetQueryApiSetPresence");
    presence_ex_fn query_ex = (presence_ex_fn)(void *)GetProcAddress(ntdll, "ApiSetQueryApiSetPresenceEx");
    const NS *ns = peb_map();
    MEMORY_BASIC_INFORMATION info;
    const NS_ENTRY *entries;
    const NS_HASH *hashes;
    ULONG i, j, vsize = 0;
    uint32_t all = FNV_BASIS;
    char name[256], host[256], value[256];
    if (!ns) die("no ApiSetMap");
    if (!query || !query_ex) die("presence exports");
    if (!VirtualQuery(ns, &info, sizeof(info))) die("VirtualQuery");
    /* ntdll maps the whole file (not as an image) and points at the raw section data. */
    printf("map type-mapped=%d read-only=%d at-raw-section=%d\n", info.Type == MEM_MAPPED,
           info.Protect == PAGE_READONLY,
           apiset_section(info.AllocationBase, 1, &vsize) == ns);
    namespace_summary("map", ns, vsize);
    entries = (const NS_ENTRY *)((const unsigned char *)ns + ns->EntryOffset);
    hashes = (const NS_HASH *)((const unsigned char *)ns + ns->HashOffset);
    for (i = 0; i < ns->Count; ++i) all = fnv(all, &hashes[i], sizeof(hashes[i]));
    printf("hash-table fnv=%08x\n", all);
    for (i = 0; i < ns->Count; ++i) {
        const NS_VALUE *v = (const NS_VALUE *)((const unsigned char *)ns + entries[i].ValueOffset);
        wide(ns, entries[i].NameOffset, entries[i].NameLength, name, sizeof(name));
        printf("entry %s flags=%lu hashed=%lu values=%lu", name, (unsigned long)entries[i].Flags,
               (unsigned long)entries[i].HashedLength / 2, (unsigned long)entries[i].ValueCount);
        for (j = 0; j < entries[i].ValueCount; ++j) {
            wide(ns, v[j].NameOffset, v[j].NameLength, host, sizeof(host));
            wide(ns, v[j].ValueOffset, v[j].ValueLength, value, sizeof(value));
            printf(" [%s%s%s]", host, host[0] ? ":" : "", value);
        }
        presence(query, query_ex, name);
    }
    for (i = 0; i < COUNT(edges); ++i) {
        printf("query %s", edges[i]);
        presence(query, query_ex, edges[i]);
    }
    for (i = 0; i < COUNT(loads); ++i) resolve(loads[i]);
}

int main(int argc, char **argv)
{
    if (argc == 3 && !strcmp(argv[1], "--main")) main_case(argv[2]);
    else if (argc == 2 && !strcmp(argv[1], "--map")) map_case();
    else die("usage");
    fflush(NULL);
    TerminateProcess(GetCurrentProcess(), 0);
    return 0;
}
