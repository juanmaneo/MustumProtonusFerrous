/* Wine 11.22 differential trace. No version import library; all tested APIs are resolved.
 * Usage: probe.exe DLL ABSOLUTE_EXISTING_ARTIFACT_ROOT ABSOLUTE_VERSION_FIXTURE_DLL
 * Use a fresh artifact root per run. stdout is path/name/address independent; stderr proves DLL.
 * Wine's W install wrapper converts uninitialized ANSI output on success: never test W success
 * or FORCEINSTALL. Backing buffers include slack for the A mismatch off-by-one capacity check. */
#include <windows.h>
#include <winver.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define API(ret, name, args) static ret (WINAPI *p##name) args
API(BOOL, GetFileVersionInfoA, (LPCSTR, DWORD, DWORD, LPVOID));
API(BOOL, GetFileVersionInfoW, (LPCWSTR, DWORD, DWORD, LPVOID));
API(BOOL, GetFileVersionInfoExA, (DWORD, LPCSTR, DWORD, DWORD, LPVOID));
API(BOOL, GetFileVersionInfoExW, (DWORD, LPCWSTR, DWORD, DWORD, LPVOID));
API(DWORD, GetFileVersionInfoSizeA, (LPCSTR, LPDWORD));
API(DWORD, GetFileVersionInfoSizeW, (LPCWSTR, LPDWORD));
API(DWORD, GetFileVersionInfoSizeExA, (DWORD, LPCSTR, LPDWORD));
API(DWORD, GetFileVersionInfoSizeExW, (DWORD, LPCWSTR, LPDWORD));
API(DWORD, VerFindFileA, (DWORD, LPCSTR, LPCSTR, LPCSTR, LPSTR, PUINT, LPSTR, PUINT));
API(DWORD, VerFindFileW, (DWORD, LPCWSTR, LPCWSTR, LPCWSTR, LPWSTR, PUINT, LPWSTR, PUINT));
API(DWORD, VerInstallFileA, (DWORD, LPCSTR, LPCSTR, LPCSTR, LPCSTR, LPCSTR, LPSTR, PUINT));
API(DWORD, VerInstallFileW, (DWORD, LPCWSTR, LPCWSTR, LPCWSTR, LPCWSTR, LPCWSTR, LPWSTR, PUINT));
API(DWORD, VerLanguageNameA, (DWORD, LPSTR, DWORD));
API(DWORD, VerLanguageNameW, (DWORD, LPWSTR, DWORD));
API(BOOL, VerQueryValueA, (LPCVOID, LPCSTR, LPVOID *, PUINT));
API(BOOL, VerQueryValueW, (LPCVOID, LPCWSTR, LPVOID *, PUINT));
#undef API
#define PATH_CAP 240
#define CAP 260
#define REQUIRE(x) do { if (!(x)) fail(#x); } while (0)
static void fail(const char *what)
{
    fprintf(stderr, "setup/probe failure: %s (error %lu)\n", what, (unsigned long)GetLastError());
    exit(2);
}
static int filled(const void *ptr, size_t size, unsigned char byte)
{
    const unsigned char *p = ptr;
    while (size--) if (*p++ != byte) return 0;
    return 1;
}
static void path(char *out, const char *dir, const char *tail)
{
    int n = snprintf(out, PATH_CAP, "%s\\%s", dir, tail);
    REQUIRE(n > 0 && n < PATH_CAP);
}
static void wide(WCHAR *out, const char *in)
{
    REQUIRE(MultiByteToWideChar(CP_ACP, MB_ERR_INVALID_CHARS, in, -1, out, PATH_CAP));
}
static int absolute(const char *p)
{
    return strlen(p) > 2 && ((p[0] >= 'A' && p[0] <= 'Z') ||
           (p[0] >= 'a' && p[0] <= 'z')) && p[1] == ':' && p[2] == '\\';
}
static int exists(const char *p) { return GetFileAttributesA(p) != INVALID_FILE_ATTRIBUTES; }
static void payload(const char *p, const char *text)
{
    DWORD written;
    HANDLE f = CreateFileA(p, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, NULL);
    REQUIRE(f != INVALID_HANDLE_VALUE);
    REQUIRE(WriteFile(f, text, (DWORD)strlen(text), &written, NULL) && written == strlen(text));
    REQUIRE(CloseHandle(f));
}
static int content(const char *p, const char *text)
{
    char bytes[64];
    DWORD got = 0;
    HANDLE f = CreateFileA(p, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                           NULL, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
    if (f == INVALID_HANDLE_VALUE) return 0;
    REQUIRE(ReadFile(f, bytes, sizeof(bytes), &got, NULL));
    REQUIRE(CloseHandle(f));
    return got == strlen(text) && !memcmp(bytes, text, got);
}
static unsigned int temps(const char *dir)
{
    char pattern[PATH_CAP];
    WIN32_FIND_DATAA data;
    unsigned int count = 0;
    HANDLE h;
    path(pattern, dir, "ver*.tmp");
    h = FindFirstFileA(pattern, &data);
    if (h == INVALID_HANDLE_VALUE) { REQUIRE(GetLastError() == ERROR_FILE_NOT_FOUND); return 0; }
    do { ++count; } while (FindNextFileA(h, &data));
    REQUIRE(GetLastError() == ERROR_NO_MORE_FILES && FindClose(h));
    return count;
}
static int temp_shape(const char *s)
{
    size_t n = 0, i;
    while (n < CAP && s[n]) ++n;
    if (n < 9 || n > 12 || memcmp(s, "\\ver", 4) || memcmp(s + n - 4, ".tmp", 4)) return 0;
    for (i = 4; i < n - 4; ++i)
        if (!((s[i] >= '0' && s[i] <= '9') || (s[i] >= 'A' && s[i] <= 'F'))) return 0;
    return 1;
}
static void resolve(HMODULE module, const char *name, void *slot, size_t size)
{
    FARPROC proc = GetProcAddress(module, name);
    BYTE *base = (BYTE *)module;
    IMAGE_DOS_HEADER *dos = (IMAGE_DOS_HEADER *)base;
    IMAGE_NT_HEADERS *nt;
    IMAGE_DATA_DIRECTORY dir;
    IMAGE_EXPORT_DIRECTORY *exp;
    DWORD *names, *functions, rva = 0, i;
    WORD *ordinals;
    int language = !strncmp(name, "VerLanguageName", 15), forward;
    HMODULE owner = NULL;
    FARPROC target = GetProcAddress(GetModuleHandleA(language ? "kernel32.dll" : "kernelbase.dll"), name);
    if (!proc) fail(name);
    REQUIRE(size == sizeof(proc));
    memcpy(slot, &proc, size);
    REQUIRE(dos->e_magic == IMAGE_DOS_SIGNATURE);
    nt = (IMAGE_NT_HEADERS *)(base + dos->e_lfanew);
    REQUIRE(nt->Signature == IMAGE_NT_SIGNATURE);
    dir = nt->OptionalHeader.DataDirectory[IMAGE_DIRECTORY_ENTRY_EXPORT];
    REQUIRE(dir.VirtualAddress && dir.Size);
    exp = (IMAGE_EXPORT_DIRECTORY *)(base + dir.VirtualAddress);
    names = (DWORD *)(base + exp->AddressOfNames);
    functions = (DWORD *)(base + exp->AddressOfFunctions);
    ordinals = (WORD *)(base + exp->AddressOfNameOrdinals);
    for (i = 0; i < exp->NumberOfNames; ++i)
        if (!strcmp((char *)base + names[i], name)) { rva = functions[ordinals[i]]; break; }
    REQUIRE(rva && GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS |
            GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, (LPCSTR)(ULONG_PTR)proc, &owner));
    forward = rva >= dir.VirtualAddress && rva - dir.VirtualAddress < dir.Size;
    /* Import API roles are local thunks, not PE forwarders (nor address-equal to kernelbase). */
    printf("export %s found=1 pe_forward=%d local=%d target_equal=%d class=%s\n", name,
           forward, owner == module, target && proc == target,
           forward ? (language ? "language-forwarder" : "forwarder") :
           owner != module ? "external" : (!strncmp(name, "VerInstallFile", 14) ? "native" : "import-thunk"));
}

struct guard_a { unsigned char pre[16]; char text[CAP]; unsigned char post[16]; };
struct guard_w { unsigned char pre[16]; WCHAR text[CAP]; unsigned char post[16]; };
enum { NULLDIR, NULLNAME, MISSING, COPY, READONLY, MISMATCH, FORCE_SAME, FORCE_CHANGED,
       FORCE_FRESH, OLD_DELETE, OLD_KEEP, LOCK_SRC, LOCK_DST, LOCK_OLD, READONLY_OLD, FALLBACK };
struct scenario { const char *name; int kind; UINT cap; };
static void install(const char *root, const char *fixture, const struct scenario *s, int w)
{
    char dir[PATH_CAP], src[PATH_CAP], dst[PATH_CAP], old[PATH_CAP];
    char sf[PATH_CAP], df[PATH_CAP], of[PATH_CAP], tf[PATH_CAP], label[64];
    WCHAR ws[PATH_CAP], wd[PATH_CAP], wo[PATH_CAP];
    struct guard_a a;
    struct guard_w b;
    UINT length = s->cap;
    DWORD result, flags = s->kind == OLD_KEEP ? VIFF_DONTDELETEOLD : 0;
    HANDLE lock = INVALID_HANDLE_VALUE;
    int mismatch = s->kind >= MISMATCH && s->kind <= FORCE_FRESH;
    int has_old = s->kind == OLD_DELETE || s->kind == OLD_KEEP || s->kind == LOCK_OLD || s->kind == READONLY_OLD;
    int shape, retained = 0;
    REQUIRE(snprintf(label, sizeof(label), "%s-%c", s->name, w ? 'W' : 'A') > 0);
    path(dir, root, label); REQUIRE(CreateDirectoryA(dir, NULL));
    path(src, dir, "src"); REQUIRE(CreateDirectoryA(src, NULL));
    path(dst, dir, "dst"); REQUIRE(CreateDirectoryA(dst, NULL));
    path(old, dir, "old"); REQUIRE(CreateDirectoryA(old, NULL));
    path(sf, src, "file.dll"); path(df, s->kind == FALLBACK ? src : dst, "out.dll");
    path(of, old, "out.dll");
    if (s->kind != MISSING) payload(sf, "original");
    if (mismatch) REQUIRE(CopyFileA(fixture, df, TRUE));
    if (s->kind == READONLY || s->kind == LOCK_DST) payload(df, "protected");
    if (s->kind == READONLY) REQUIRE(SetFileAttributesA(df, FILE_ATTRIBUTE_READONLY));
    if (has_old) payload(of, "stale");
    if (s->kind == READONLY_OLD) REQUIRE(SetFileAttributesA(of, FILE_ATTRIBUTE_READONLY));
    if (s->kind == LOCK_SRC || s->kind == LOCK_DST || s->kind == LOCK_OLD) {
        lock = CreateFileA(s->kind == LOCK_SRC ? sf : (s->kind == LOCK_DST ? df : of),
                          GENERIC_READ, s->kind == LOCK_SRC ? 0 : FILE_SHARE_READ, NULL,
                          OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, NULL);
        REQUIRE(lock != INVALID_HANDLE_VALUE);
    }
    memset(&a, 0x5a, sizeof(a)); memset(&b, 0x5a, sizeof(b));
    if (w) {
        wide(ws, src); wide(wd, dst); wide(wo, old);
        result = pVerInstallFileW(flags, s->kind == NULLNAME ? NULL : L"file.dll", L"out.dll",
                 s->kind == NULLDIR ? NULL : ws, wd, has_old ? wo : NULL, b.text, &length);
    } else result = pVerInstallFileA(flags, s->kind == NULLNAME ? NULL : "file.dll", "out.dll",
                 s->kind == NULLDIR ? NULL : src, s->kind == FALLBACK ? NULL : dst,
                 has_old ? old : NULL, a.text, &length);
    if (lock != INVALID_HANDLE_VALUE) REQUIRE(CloseHandle(lock));
    shape = !w && (result & VIF_TEMPFILE) && temp_shape(a.text);
    if (shape) { path(tf, dst, a.text); retained = content(tf, "original"); }
    printf("install %s result=%08lx unchanged=%d length_ok=%d name_length=%d shape=%d retained=%d "
           "canary=%d beyond_cap=%d dst_original=%d dst_protected=%d dst_versioned=%d old=%d old_stale=%d temps=%u\n", label,
           (unsigned long)result, filled(w ? (void *)b.text : (void *)a.text, w ? sizeof(b.text) : sizeof(a.text), 0x5a),
           w ? length == ((result & VIF_BUFFTOOSMALL) ? 2 * s->cap : s->cap) :
               (shape ? length == strlen(a.text) + 1 : length == s->cap),
           shape && length == strlen(a.text) + 1, shape, retained,
           filled(w ? b.pre : a.pre, 16, 0x5a) && filled(w ? b.post : a.post, 16, 0x5a),
           w ? filled(b.text + s->cap, (CAP - s->cap) * sizeof(WCHAR), 0x5a) :
               filled(a.text + s->cap, CAP - s->cap, 0x5a), content(df, "original"), content(df, "protected"),
           pGetFileVersionInfoSizeA(df, NULL) != 0, exists(of), content(of, "stale"), temps(dst));
    if (s->kind == FORCE_SAME || s->kind == FORCE_CHANGED || s->kind == FORCE_FRESH) {
        struct guard_a before;
        UINT before_length = length;
        REQUIRE(shape && retained);
        if (s->kind != FORCE_SAME) payload(sf, "changed");
        if (s->kind == FORCE_FRESH) { REQUIRE(DeleteFileA(tf)); a.text[0] = 0; }
        before = a;
        result = pVerInstallFileA(VIFF_FORCEINSTALL, "file.dll", "out.dll", src, dst, NULL, a.text, &length);
        printf("force %s result=%08lx original=%d changed=%d length_same=%d output_same=%d canary=%d temps=%u\n",
               label, (unsigned long)result, content(df, "original"), content(df, "changed"),
               length == before_length, !memcmp(&before, &a, sizeof(a)),
               filled(a.pre, 16, 0x5a) && filled(a.post, 16, 0x5a), temps(dst));
    }
}
static void resources(const char *fixture)
{
    static const char *keys[] = {"\\", "\\VarFileInfo\\Translation",
        "\\StringFileInfo\\040904E4\\FileDescription", "\\StringFileInfo\\040904E4\\Missing"};
    WCHAR wf[PATH_CAP], key[PATH_CAP];
    unsigned int mode, j;
    wide(wf, fixture);
    for (mode = 0; mode < 4; ++mode) {
        DWORD handle = 0x12345678, size;
        BYTE *data;
        BOOL ok;
        int w = mode & 1;
        size = mode == 0 ? pGetFileVersionInfoSizeA(fixture, &handle) :
               mode == 1 ? pGetFileVersionInfoSizeW(wf, &handle) :
               mode == 2 ? pGetFileVersionInfoSizeExA(FILE_VER_GET_LOCALISED, fixture, &handle) :
                           pGetFileVersionInfoSizeExW(FILE_VER_GET_LOCALISED, wf, &handle);
        REQUIRE(size && size < 1024 * 1024);
        data = calloc(1, size + 32); REQUIRE(data); memset(data + size, 0x5a, 32);
        ok = mode == 0 ? pGetFileVersionInfoA(fixture, 0, size, data) :
             mode == 1 ? pGetFileVersionInfoW(wf, 0, size, data) :
             mode == 2 ? pGetFileVersionInfoExA(FILE_VER_GET_LOCALISED, fixture, 0, size, data) :
                         pGetFileVersionInfoExW(FILE_VER_GET_LOCALISED, wf, 0, size, data);
        printf("resource mode=%u size=%lu handle=%lu ok=%d canary=%d\n", mode,
               (unsigned long)size, (unsigned long)handle, ok, filled(data + size, 32, 0x5a));
        if (ok) for (j = 0; j < 4; ++j) {
            void *value = NULL;
            UINT length = 0;
            size_t bytes, k;
            wide(key, keys[j]);
            ok = w ? pVerQueryValueW(data, key, &value, &length) : pVerQueryValueA(data, keys[j], &value, &length);
            bytes = ok ? length * (size_t)(w && j == 2 ? sizeof(WCHAR) : 1) : 0;
            REQUIRE(!ok || ((ULONG_PTR)value >= (ULONG_PTR)data && bytes <= size &&
                    (ULONG_PTR)value - (ULONG_PTR)data <= size - bytes));
            printf("query mode=%u key=%u ok=%d length=%u bytes=", mode, j, ok, length);
            for (k = 0; k < bytes && k < 128; ++k) printf("%02x", ((BYTE *)value)[k]);
            putchar('\n');
        }
        free(data);
    }
}
static void find_language(const char *root, const char *fixture)
{
    char dir[PATH_CAP], file[PATH_CAP];
    WCHAR wd[PATH_CAP];
    unsigned int w, small;
    path(dir, root, "find"); REQUIRE(CreateDirectoryA(dir, NULL));
    path(file, dir, "file.dll"); REQUIRE(CopyFileA(fixture, file, TRUE)); wide(wd, dir);
    for (w = 0; w < 2; ++w) for (small = 0; small < 2; ++small) {
        struct guard_a a, b;
        struct guard_w c, d;
        UINT cap = small ? 2 : CAP, n = cap, m = cap;
        DWORD result;
        memset(&a, 0x5a, sizeof(a)); memset(&b, 0x5a, sizeof(b));
        memset(&c, 0x5a, sizeof(c)); memset(&d, 0x5a, sizeof(d));
        result = w ? pVerFindFileW(0, L"file.dll", wd, wd, c.text, &n, d.text, &m) :
                     pVerFindFileA(0, "file.dll", dir, dir, a.text, &n, b.text, &m);
        printf("find %c small=%u result=%08lx lengths=%d,%d paths=%d,%d canary=%d\n", w ? 'W' : 'A',
               small, (unsigned long)result, n == strlen(dir) + 1, m == strlen(dir) + 1,
               w ? !memcmp(c.text, wd, (strlen(dir) + 1) * sizeof(WCHAR)) : !memcmp(a.text, dir, strlen(dir) + 1),
               w ? !memcmp(d.text, wd, (strlen(dir) + 1) * sizeof(WCHAR)) : !memcmp(b.text, dir, strlen(dir) + 1),
               w ? (filled(c.pre, 16, 0x5a) && filled(c.post, 16, 0x5a) && filled(d.pre, 16, 0x5a) && filled(d.post, 16, 0x5a)) :
                   (filled(a.pre, 16, 0x5a) && filled(a.post, 16, 0x5a) && filled(b.pre, 16, 0x5a) && filled(b.post, 16, 0x5a)));
    }
    for (small = 0; small < 2; ++small) {
        struct guard_a a;
        struct guard_w b;
        DWORD na, nw;
        memset(&a, 0x5a, sizeof(a)); memset(&b, 0x5a, sizeof(b));
        na = pVerLanguageNameA(0x409, a.text, small); nw = pVerLanguageNameW(0x409, b.text, small);
        printf("language cap=%u length=%lu,%lu unchanged=%d,%d first_zero=%d,%d canary=%d\n", small,
               (unsigned long)na, (unsigned long)nw, filled(a.text, sizeof(a.text), 0x5a),
               filled(b.text, sizeof(b.text), 0x5a), a.text[0] == 0, b.text[0] == 0,
               filled(a.pre, 16, 0x5a) && filled(a.post, 16, 0x5a) && filled(b.pre, 16, 0x5a) && filled(b.post, 16, 0x5a));
    }
}
int main(int argc, char **argv)
{
    static const struct scenario cases[] = {
        {"null-dir", NULLDIR, CAP}, {"null-name", NULLNAME, CAP}, {"missing", MISSING, CAP},
        {"copy", COPY, CAP}, {"readonly", READONLY, CAP}, {"cap0", MISMATCH, 0},
        {"cap8", MISMATCH, 8}, {"cap13", MISMATCH, 13}, {"ample", MISMATCH, CAP},
        {"reuse-same", FORCE_SAME, CAP}, {"reuse-changed", FORCE_CHANGED, CAP}, {"fresh-changed", FORCE_FRESH, CAP},
        {"old-delete", OLD_DELETE, CAP}, {"old-keep", OLD_KEEP, CAP}, {"lock-src", LOCK_SRC, CAP},
        {"lock-dst", LOCK_DST, CAP}, {"lock-old", LOCK_OLD, CAP}, {"readonly-old", READONLY_OLD, CAP},
        {"null-destdir", FALLBACK, CAP}
    };
    static const struct scenario wc[] = {
        {"null-dir", NULLDIR, CAP}, {"null-name", NULLNAME, CAP}, {"missing", MISSING, CAP},
        {"readonly", READONLY, CAP}, {"small", MISMATCH, 4}, {"ample", MISMATCH, CAP},
        {"lock-src", LOCK_SRC, CAP}, {"lock-dst", LOCK_DST, CAP}, {"lock-old", LOCK_OLD, CAP}
    };
    HMODULE module;
    char loaded[32768];
    DWORD attrs;
    unsigned int i;
    REQUIRE(argc == 4 && absolute(argv[2]) && absolute(argv[3]) && strlen(argv[2]) < 160 && strlen(argv[3]) < PATH_CAP);
    attrs = GetFileAttributesA(argv[2]); REQUIRE(attrs != INVALID_FILE_ATTRIBUTES && (attrs & FILE_ATTRIBUTE_DIRECTORY));
    attrs = GetFileAttributesA(argv[3]); REQUIRE(attrs != INVALID_FILE_ATTRIBUTES && !(attrs & FILE_ATTRIBUTE_DIRECTORY));
    module = LoadLibraryA(argv[1]); REQUIRE(module);
    attrs = GetModuleFileNameA(module, loaded, sizeof(loaded));
    REQUIRE(attrs && attrs < sizeof(loaded));
    fprintf(stderr, "loaded module: %s\n", loaded);
#define RESOLVE(name) resolve(module, #name, &p##name, sizeof(p##name))
    RESOLVE(GetFileVersionInfoA); RESOLVE(GetFileVersionInfoExA); RESOLVE(GetFileVersionInfoExW);
    RESOLVE(GetFileVersionInfoSizeA); RESOLVE(GetFileVersionInfoSizeExA); RESOLVE(GetFileVersionInfoSizeExW);
    RESOLVE(GetFileVersionInfoSizeW); RESOLVE(GetFileVersionInfoW); RESOLVE(VerFindFileA); RESOLVE(VerFindFileW);
    RESOLVE(VerInstallFileA); RESOLVE(VerInstallFileW); RESOLVE(VerLanguageNameA); RESOLVE(VerLanguageNameW);
    RESOLVE(VerQueryValueA); RESOLVE(VerQueryValueW);
#undef RESOLVE
    REQUIRE(pGetFileVersionInfoSizeA(argv[3], NULL));
    for (i = 0; i < sizeof(cases) / sizeof(cases[0]); ++i) install(argv[2], argv[3], &cases[i], 0);
    for (i = 0; i < sizeof(wc) / sizeof(wc[0]); ++i) install(argv[2], argv[3], &wc[i], 1);
    resources(argv[3]); find_language(argv[2], argv[3]);
    REQUIRE(FreeLibrary(module));
    return 0;
}
