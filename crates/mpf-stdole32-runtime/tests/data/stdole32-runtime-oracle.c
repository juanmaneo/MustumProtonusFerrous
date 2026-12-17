/* Independent observer for Wine 11.22, 9f8c4ae4d35c7ff4153267aba9618c026f5f5583.
 * Expectations live in model.rs, derived from std_ole_v1.idl and the pinned
 * SLTG writer/reader. This program never links to the implementation under test.
 * Full resource bytes are printed, not merely hashes. Only the six byte gaps
 * left uninitialized by write_sltg.c:add_name are zeroed in that byte report.
 * No metadata, version fields, resource names or diagnostics are discarded. */
#define COBJMACROS
#include <windows.h>
#include <oleauto.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

#define COUNT(a) (sizeof(a) / sizeof((a)[0]))
static const char *context;
static unsigned leaves, types, names;

static void die(const char *why)
{
    fprintf(stderr, "probe failure: %s error=%lu\n", why, (unsigned long)GetLastError());
    fflush(NULL);
    ExitProcess(90);
}
static void ok(HRESULT hr, const char *why)
{
    if (hr != S_OK) {
        fprintf(stderr, "HRESULT=%08lx\n", (unsigned long)hr);
        die(why);
    }
}
static void wide(const WCHAR *s)
{
    if (!s || !*s) { printf("-"); return; }
    while (*s) {
        if (*s < 0x20 || *s > 0x7e) die("non-ASCII metadata");
        putchar(*s++);
    }
}
static void key(LPCWSTR s)
{
    if (IS_INTRESOURCE(s)) printf("#%u", (unsigned)(ULONG_PTR)s);
    else wide(s);
}
static void guid(const GUID *g)
{
    printf("%08lx-%04x-%04x-%02x%02x-", (unsigned long)g->Data1, g->Data2, g->Data3,
           g->Data4[0], g->Data4[1]);
    for (unsigned i = 2; i < 8; ++i) printf("%02x", g->Data4[i]);
}
static HMODULE load(const char *path, DWORD flags)
{
    HMODULE m = LoadLibraryExA(path, NULL, flags);
    if (!m) die("load/path");
    if (!flags) {
        char actual[MAX_PATH];
        DWORD n = GetModuleFileNameA(m, actual, COUNT(actual));
        if (!n || n >= COUNT(actual) || _stricmp(path, actual)) die("load/path identity");
        fprintf(stderr, "loaded module: %s\n", actual);
        fflush(stderr);
    }
    return m;
}
static void header(HMODULE m)
{
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)m;
    IMAGE_NT_HEADERS *nt;
    IMAGE_SECTION_HEADER *sections;
    unsigned i;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew < 64 || dos->e_lfanew > 0x100000)
        die("DOS header");
    nt = (IMAGE_NT_HEADERS *)((BYTE *)m + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE || nt->OptionalHeader.Magic != IMAGE_NT_OPTIONAL_HDR_MAGIC ||
        nt->OptionalHeader.NumberOfRvaAndSizes != 16 || nt->FileHeader.NumberOfSections > 32)
        die("PE header");
#ifdef _WIN64
    if (nt->FileHeader.Machine != IMAGE_FILE_MACHINE_AMD64) die("machine");
#else
    if (nt->FileHeader.Machine != IMAGE_FILE_MACHINE_I386) die("machine");
#endif
    if (nt->OptionalHeader.AddressOfEntryPoint || nt->OptionalHeader.SizeOfCode ||
        !(nt->FileHeader.Characteristics & IMAGE_FILE_DLL)) die("not a no-entry data-only DLL");
    for (i = 0; i < 16; ++i)
        if (i != IMAGE_DIRECTORY_ENTRY_RESOURCE &&
            (nt->OptionalHeader.DataDirectory[i].VirtualAddress || nt->OptionalHeader.DataDirectory[i].Size))
            die("unexpected PE directory");
    sections = IMAGE_FIRST_SECTION(nt);
    for (i = 0; i < nt->FileHeader.NumberOfSections; ++i)
        if (sections[i].Characteristics & (IMAGE_SCN_MEM_EXECUTE | IMAGE_SCN_CNT_CODE)) die("executable section");
    printf("pe context=%s machine=%04x subsystem=%u version=%u.%u os=%u.%u dll=1 entry=0 code=0 imports=0 exports=0 tls=0\n",
           context, nt->FileHeader.Machine, nt->OptionalHeader.Subsystem,
           nt->OptionalHeader.MajorSubsystemVersion, nt->OptionalHeader.MinorSubsystemVersion,
           nt->OptionalHeader.MajorOperatingSystemVersion, nt->OptionalHeader.MinorOperatingSystemVersion);
}
static const BYTE *resource(HMODULE m, LPCWSTR type, LPCWSTR name, WORD lang, DWORD *size)
{
    HRSRC r = FindResourceExW(m, type, name, lang);
    HGLOBAL g;
    const BYTE *p;
    if (!r) die("resource identity");
    *size = SizeofResource(m, r);
    g = LoadResource(m, r);
    p = g ? LockResource(g) : NULL;
    if (!p || !*size || *size > 8192) die("resource bytes");
    if (FindResourceW(m, name, type) != r) die("default resource lookup");
    return p;
}
static BOOL CALLBACK language(HMODULE m, LPCWSTR t, LPCWSTR n, WORD lang, LONG_PTR unused)
{
    static const unsigned padding[] = {0xbb3, 0xbb4, 0xc93, 0xc94, 0xeb3, 0xeb4};
    DWORD size, i;
    const BYTE *p = resource(m, t, n, lang, &size);
    int sltg = !IS_INTRESOURCE(t) && !wcscmp(t, L"TYPELIB") &&
               IS_INTRESOURCE(n) && (ULONG_PTR)n == 1;
    (void)unused;
    if (++leaves > 3 || lang != 0) die("resource inventory");
    if (sltg && (size != 4078 || memcmp(p, "SLTG", 4))) die("TYPELIB identity");
    printf("leaf context=%s type=", context); key(t); printf(" name="); key(n);
    printf(" lang=%04x size=%lu bytes=", lang, (unsigned long)size);
    for (i = 0; i < size; ++i) {
        unsigned value = p[i];
        if (sltg) for (unsigned j = 0; j < COUNT(padding); ++j) if (i == padding[j]) value = 0;
        printf("%02x", value);
    }
    putchar('\n');
    return TRUE;
}
static BOOL CALLBACK name(HMODULE m, LPCWSTR t, LPWSTR n, LONG_PTR unused)
{
    (void)unused;
    if (++names > 3) die("resource names");
    return EnumResourceLanguagesW(m, t, n, language, 0);
}
static BOOL CALLBACK type(HMODULE m, LPWSTR t, LONG_PTR unused)
{
    (void)unused;
    if (++types > 3) die("resource types");
    return EnumResourceNamesW(m, t, name, 0);
}
static void resources(HMODULE m)
{
    DWORD size;
    const BYTE *p;
    /* A wrong HMODULE must not be silently replaced by the process/default DLL. */
    p = resource(m, L"TYPELIB", MAKEINTRESOURCEW(1), 0, &size);
    if (size != 4078 || memcmp(p, "SLTG", 4)) die("TYPELIB identity");
    types = names = leaves = 0;
    if (!EnumResourceTypesW(m, type, 0) || types != 3 || names != 3 || leaves != 3)
        die("resource inventory");
    printf("resources context=%s types=3 names=3 leaves=3\n", context);
    if (FindResourceW(m, MAKEINTRESOURCEW(2), L"TYPELIB") ||
        FindResourceW(m, MAKEINTRESOURCEW(1), MAKEINTRESOURCEW(6))) die("unexpected resource alias");
}
static void descriptor(ITypeLib *lib, ITypeInfo *owner, const TYPEDESC *td, unsigned depth)
{
    if (depth > 8) die("descriptor depth");
    if (td->vt == VT_PTR || td->vt == VT_SAFEARRAY) {
        if (!td->lptdesc) die("null nested descriptor");
        printf(td->vt == VT_PTR ? "ptr(" : "safe(");
        descriptor(lib, owner, td->lptdesc, depth + 1); putchar(')');
    } else if (td->vt == VT_CARRAY) {
        ARRAYDESC *a = td->lpadesc;
        if (!a || !a->cDims || a->cDims > 4) die("array dimensions");
        printf("array(");
        for (unsigned i = 0; i < a->cDims; ++i)
            printf("%s%lu@%ld", i ? "," : "", (unsigned long)a->rgbounds[i].cElements,
                   (long)a->rgbounds[i].lLbound);
        putchar(';'); descriptor(lib, owner, &a->tdescElem, depth + 1); putchar(')');
    } else if (td->vt == VT_USERDEFINED) {
        ITypeInfo *ref = NULL;
        ITypeLib *parent = NULL;
        UINT index = 99;
        BSTR text = NULL;
        ok(ITypeInfo_GetRefTypeInfo(owner, td->hreftype, &ref), "GetRefTypeInfo descriptor");
        ok(ITypeInfo_GetContainingTypeLib(ref, &parent, &index), "GetContainingTypeLib descriptor");
        if (parent != lib || index >= 6) die("descriptor external reference");
        ok(ITypeInfo_GetDocumentation(ref, MEMBERID_NIL, &text, NULL, NULL, NULL), "reference name");
        printf("user(%u:", index); wide(text); putchar(')');
        SysFreeString(text); ITypeLib_Release(parent); ITypeInfo_Release(ref);
    } else printf("%u", td->vt);
}
static void documentation(ITypeInfo *info, MEMBERID member, BSTR *text)
{
    BSTR doc = NULL, file = NULL;
    DWORD help = 0xdeadbeef;
    ok(ITypeInfo_GetDocumentation(info, member, text, &doc, &help, &file), "type/member documentation");
    if ((doc && *doc) || (file && *file) || help) die("unexpected member documentation");
    SysFreeString(doc); SysFreeString(file);
}
static void typelib(const char *path)
{
    WCHAR wide_path[MAX_PATH];
    ITypeLib *lib = NULL, *again = NULL;
    TLIBATTR *attr;
    BSTR name_text = NULL, doc = NULL, file = NULL;
    DWORD help = 0xdeadbeef;
    unsigned total_vars = 0, total_funcs = 0, total_params = 0;
    if (!MultiByteToWideChar(CP_ACP, 0, path, -1, wide_path, COUNT(wide_path))) die("wide path");
    ok(LoadTypeLibEx(wide_path, REGKIND_NONE, &lib), "LoadTypeLibEx");
    ok(LoadTypeLibEx(wide_path, REGKIND_NONE, &again), "LoadTypeLibEx repeated");
    if (again != lib) die("typelib cache identity");
    ITypeLib_Release(again);
    ok(ITypeLib_GetLibAttr(lib, &attr), "GetLibAttr");
    ok(ITypeLib_GetDocumentation(lib, -1, &name_text, &doc, &help, &file), "library documentation");
    printf("library guid="); guid(&attr->guid);
    printf(" lcid=%lu syskind=%u version=%u.%u flags=%u count=%u name=", (unsigned long)attr->lcid,
           attr->syskind, attr->wMajorVerNum, attr->wMinorVerNum, attr->wLibFlags, ITypeLib_GetTypeInfoCount(lib));
    wide(name_text); printf(" doc="); wide(doc); printf(" help=%lu file=", (unsigned long)help); wide(file); putchar('\n');
    SysFreeString(name_text); SysFreeString(doc); SysFreeString(file);
    ITypeLib_ReleaseTLibAttr(lib, attr);
    if (ITypeLib_GetTypeInfoCount(lib) != 6) die("type count");
    for (UINT i = 0; i < 6; ++i) {
        ITypeInfo *info = NULL;
        ITypeLib *parent = NULL;
        TYPEATTR *ta;
        TYPEKIND kind;
        UINT index = 99;
        ok(ITypeLib_GetTypeInfo(lib, i, &info), "GetTypeInfo");
        ok(ITypeLib_GetTypeInfoType(lib, i, &kind), "GetTypeInfoType");
        ok(ITypeInfo_GetContainingTypeLib(info, &parent, &index), "GetContainingTypeLib");
        if (parent != lib || index != i) die("type owner");
        ITypeLib_Release(parent);
        ok(ITypeInfo_GetTypeAttr(info, &ta), "GetTypeAttr");
        if (kind != ta->typekind || ta->cVars > 17 || ta->cFuncs > 11 || ta->cImplTypes > 1) die("type bounds");
        documentation(info, MEMBERID_NIL, &name_text);
        printf("type index=%u name=", i); wide(name_text); printf(" guid="); guid(&ta->guid);
        printf(" kind=%u size=%lu align=%u vft=%u vars=%u funcs=%u impls=%u flags=%u version=%u.%u lcid=%lu\n",
               kind, (unsigned long)ta->cbSizeInstance, ta->cbAlignment, ta->cbSizeVft,
               ta->cVars, ta->cFuncs, ta->cImplTypes, ta->wTypeFlags, ta->wMajorVerNum,
               ta->wMinorVerNum, (unsigned long)ta->lcid);
        SysFreeString(name_text);
        if (ta->cImplTypes) {
            HREFTYPE href;
            ITypeInfo *ref;
            ITypeLib *parent_lib = NULL;
            UINT parent_index = 99;
            INT flags = -1;
            ok(ITypeInfo_GetRefTypeOfImplType(info, 0, &href), "parent href");
            ok(ITypeInfo_GetRefTypeInfo(info, href, &ref), "parent typeinfo");
            documentation(ref, MEMBERID_NIL, &name_text);
            ok(ITypeInfo_GetContainingTypeLib(ref, &parent_lib, &parent_index), "parent library");
            if (parent_lib != lib || parent_index != 3) die("parent identity");
            ok(ITypeInfo_GetImplTypeFlags(info, 0, &flags), "parent flags");
            printf("parent type=%u name=", i); wide(name_text); printf(" index=%u flags=%d\n", parent_index, flags);
            SysFreeString(name_text); ITypeLib_Release(parent_lib); ITypeInfo_Release(ref);
        }
        for (UINT v = 0; v < ta->cVars; ++v) {
            VARDESC *vd;
            BSTR lookup[2] = {NULL, NULL};
            UINT count = 0;
            ok(ITypeInfo_GetVarDesc(info, v, &vd), "GetVarDesc");
            documentation(info, vd->memid, &name_text);
            ok(ITypeInfo_GetNames(info, vd->memid, lookup, COUNT(lookup), &count), "GetNames var");
            if (count != 1 || !lookup[0] || wcscmp(lookup[0], name_text)) die("variable name lookup");
            printf("var type=%u index=%u name=", i, v); wide(name_text);
            printf(" memid=%08lx kind=%u offset=%lu flags=%u paramflags=%u desc=", (unsigned long)vd->memid,
                   vd->varkind, (unsigned long)vd->oInst, vd->wVarFlags, vd->elemdescVar.paramdesc.wParamFlags);
            descriptor(lib, info, &vd->elemdescVar.tdesc, 0); putchar('\n');
            SysFreeString(lookup[0]); SysFreeString(name_text); ITypeInfo_ReleaseVarDesc(info, vd); ++total_vars;
        }
        for (UINT f = 0; f < ta->cFuncs; ++f) {
            FUNCDESC *fd;
            BSTR lookup[16] = {NULL};
            UINT count = 0;
            ok(ITypeInfo_GetFuncDesc(info, f, &fd), "GetFuncDesc");
            if (fd->cParams < 0 || fd->cParams >= 16) die("parameter bounds");
            documentation(info, fd->memid, &name_text);
            ok(ITypeInfo_GetNames(info, fd->memid, lookup, COUNT(lookup), &count), "GetNames func");
            if (count != (UINT)fd->cParams + 1 || wcscmp(name_text, lookup[0])) die("function name lookup");
            printf("func type=%u index=%u name=", i, f); wide(name_text);
            printf(" memid=%08lx kind=%u invoke=%u call=%u flags=%u params=%d optional=%d scodes=%d vft=%d retflags=%u ret=",
                   (unsigned long)fd->memid, fd->funckind, fd->invkind, fd->callconv, fd->wFuncFlags,
                   fd->cParams, fd->cParamsOpt, fd->cScodes, fd->oVft, fd->elemdescFunc.paramdesc.wParamFlags);
            descriptor(lib, info, &fd->elemdescFunc.tdesc, 0); putchar('\n');
            for (INT p = 0; p < fd->cParams; ++p) {
                ELEMDESC *ed = &fd->lprgelemdescParam[p];
                if (ed->paramdesc.pparamdescex) die("unexpected parameter default");
                printf("param type=%u func=%u index=%d name=", i, f, p); wide(lookup[p + 1]);
                printf(" flags=%u desc=", ed->paramdesc.wParamFlags); descriptor(lib, info, &ed->tdesc, 0); putchar('\n');
                ++total_params;
            }
            for (UINT n = 0; n < count; ++n) SysFreeString(lookup[n]);
            SysFreeString(name_text); ITypeInfo_ReleaseFuncDesc(info, fd); ++total_funcs;
        }
        ITypeInfo_ReleaseTypeAttr(info, ta); ITypeInfo_Release(info);
    }
    ITypeLib_Release(lib);
    printf("com complete types=6 vars=%u funcs=%u params=%u cache=1 released=1\n", total_vars, total_funcs, total_params);
}
int main(int argc, char **argv)
{
    static const DWORD flags[] = {0, LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE};
    static const char *modes[] = {"normal", "datafile", "image"};
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    if (argc != 3 || strlen(argv[2]) < 3 || argv[2][1] != ':' || argv[2][2] != '\\') die("usage");
    if (strcmp(argv[1], "--main") && strcmp(argv[1], "--com") && strcmp(argv[1], "--wrong-handle")) die("mode");
    if (GetModuleHandleA("stdole32.tlb")) die("preloaded target");
    ok(CoInitializeEx(NULL, COINIT_MULTITHREADED), "CoInitializeEx");
    if (!strcmp(argv[1], "--wrong-handle")) {
        HMODULE m = load(argv[2], 0);
        context = "wrong"; resources(GetModuleHandleA(NULL)); FreeLibrary(m);
        die("wrong handle accepted");
    }
    if (!strcmp(argv[1], "--com")) {
        HMODULE m = load(argv[2], 0);
        typelib(argv[2]); if (!FreeLibrary(m)) die("free COM module");
        CoUninitialize(); return 0;
    }
    for (unsigned round = 0; round < 2; ++round) {
        for (unsigned mode = 0; mode < COUNT(flags); ++mode) {
            char label[32];
            HMODULE m, again;
            snprintf(label, COUNT(label), "%u-%s", round, modes[mode]); context = label;
            m = load(argv[2], flags[mode]);
            if (!mode) {
                header(m);
                again = load(argv[2], 0);
                if (again != m || !FreeLibrary(again) || GetModuleHandleA(argv[2]) != m) die("repeat/refcount");
                printf("repeat context=%s same=1 retained=1\n", context);
            } else {
                if (!((ULONG_PTR)m & 3) || GetModuleHandleA(argv[2])) die("mapped resource handle/registration");
                printf("mapping context=%s tagged=1 registered=0\n", context);
            }
            resources(m);
            if (!mode) typelib(argv[2]);
            if (!FreeLibrary(m) || GetModuleHandleA(argv[2])) die("free/unload");
            printf("unload context=%s gone=1\n", context);
        }
    }
    CoUninitialize();
    printf("complete normal=2 datafile=2 image=2 leaves=18 com=2\n");
    return 0;
}
