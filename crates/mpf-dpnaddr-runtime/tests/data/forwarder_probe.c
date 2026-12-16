/* Loader oracle: dpnet here is Wine's runtime, not the ported dpnet. */
#include <windows.h>
#include <stdio.h>
#include <string.h>

typedef HRESULT (WINAPI *create_fn)(const GUID *, void **, IUnknown *);

static int cold_forward(const char *dll, const char *mode)
{
    HMODULE module, target, owner = NULL;
    const IMAGE_DOS_HEADER *dos;
    const IMAGE_NT_HEADERS *nt;
    FARPROC forwarded, direct;
    char path[MAX_PATH];
    int pre = GetModuleHandleA("dpnet.dll") == NULL;
    module = LoadLibraryA(dll);
    if (!module || !GetModuleFileNameA(module, path, sizeof(path))) return 20;
    fprintf(stderr, "loaded module: %s\n", path);
    printf("cold-mode=%s\npre-load-target-absent=%d\npost-load-target-absent=%d\n",
           mode, pre, GetModuleHandleA("dpnet.dll") == NULL);
    if (!strcmp(mode, "name")) forwarded = GetProcAddress(module, "DirectPlay8AddressCreate");
    else if (!strcmp(mode, "ordinal")) forwarded = GetProcAddress(module, MAKEINTRESOURCEA(1));
    else return 21;
    target = GetModuleHandleA("dpnet.dll");
    printf("forward-present=%d\ntarget-autoloaded=%d\n", !!forwarded, !!target);
    if (!target || !GetModuleFileNameA(target, path, sizeof(path))) return 22;
    fprintf(stderr, "loaded target: %s\n", path);
    dos = (const IMAGE_DOS_HEADER *)target;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew < 0 || dos->e_lfanew > 0x100000) return 23;
    nt = (const IMAGE_NT_HEADERS *)((const unsigned char *)target + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE) return 24;
    printf("target-machine=%04x\n", (unsigned int)nt->FileHeader.Machine);
    direct = GetProcAddress(target, "DirectPlay8Create");
    printf("target-export-present=%d\nforward-is-target=%d\n", !!direct, forwarded && forwarded == direct);
    if (!direct || !GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, (LPCSTR)direct, &owner)) return 25;
    printf("target-owned-by-dpnet=%d\ncomplete\n", owner == target);
    FreeLibrary(module);
    return 0;
}

int main(int argc, char **argv)
{
    static const char *bad[] = {"directplay8addresscreate", "DirectPlay8Create",
        "_DirectPlay8AddressCreate@12", "DirectPlay8AddressCreate@12", "NoSuchExport"};
    static const GUID invalid_guid = {0xdeadbeef, 0x1234, 0x5678, {0,1,2,3,4,5,6,7}};
    char path[MAX_PATH];
    DWORD size, handle;
    UINT value_size;
    void *version, *value;
    VS_FIXEDFILEINFO *fixed;
    HMODULE module, target, owner = NULL;
    const IMAGE_DOS_HEADER *dos;
    const IMAGE_NT_HEADERS *nt;
    FARPROC by_name, by_ordinal, direct;
    create_fn call[3];
    unsigned int i;
    if (argc == 3) return cold_forward(argv[1], argv[2]);
    if (argc != 2) return 2;
    module = LoadLibraryA(argv[1]);
    if (!module || !GetModuleFileNameA(module, path, sizeof(path))) return 3;
    fprintf(stderr, "loaded module: %s\n", path);
    size = GetFileVersionInfoSizeA(path, &handle);
    if (!size || !(version = HeapAlloc(GetProcessHeap(), 0, size))) return 7;
    if (!GetFileVersionInfoA(path, 0, size, version) ||
        !VerQueryValueA(version, "\\", &value, &value_size) || value_size < sizeof(*fixed)) return 8;
    fixed = value;
    printf("version-signature=%08lx\nfile-version=%lu.%lu.%lu.%lu\nproduct-version=%lu.%lu.%lu.%lu\nfile-type=%lu\n",
           (unsigned long)fixed->dwSignature,
           (unsigned long)HIWORD(fixed->dwFileVersionMS), (unsigned long)LOWORD(fixed->dwFileVersionMS),
           (unsigned long)HIWORD(fixed->dwFileVersionLS), (unsigned long)LOWORD(fixed->dwFileVersionLS),
           (unsigned long)HIWORD(fixed->dwProductVersionMS), (unsigned long)LOWORD(fixed->dwProductVersionMS),
           (unsigned long)HIWORD(fixed->dwProductVersionLS), (unsigned long)LOWORD(fixed->dwProductVersionLS),
           (unsigned long)fixed->dwFileType);
    if (!VerQueryValueA(version, "\\StringFileInfo\\040904B0\\FileDescription", &value, &value_size) || !value_size) return 9;
    printf("description=%s\n", (const char *)value);
    if (!VerQueryValueA(version, "\\StringFileInfo\\040904B0\\FileVersion", &value, &value_size) || !value_size) return 10;
    printf("file-version-string=%s\n", (const char *)value);
    if (!VerQueryValueA(version, "\\StringFileInfo\\040904B0\\ProductVersion", &value, &value_size) || !value_size) return 11;
    printf("product-version-string=%s\n", (const char *)value);
    HeapFree(GetProcessHeap(), 0, version);
    target = LoadLibraryA("dpnet.dll");
    if (!target || !GetModuleFileNameA(target, path, sizeof(path))) return 4;
    fprintf(stderr, "loaded target: %s\n", path);
    dos = (const IMAGE_DOS_HEADER *)target;
    if (dos->e_magic != IMAGE_DOS_SIGNATURE || dos->e_lfanew < 0 || dos->e_lfanew > 0x100000) return 12;
    nt = (const IMAGE_NT_HEADERS *)((const unsigned char *)target + dos->e_lfanew);
    if (nt->Signature != IMAGE_NT_SIGNATURE) return 13;
    printf("target-machine=%04x\n", (unsigned int)nt->FileHeader.Machine);
    by_name = GetProcAddress(module, "DirectPlay8AddressCreate");
    by_ordinal = GetProcAddress(module, MAKEINTRESOURCEA(1));
    direct = GetProcAddress(target, "DirectPlay8Create");
    printf("name-present=%d\nordinal-present=%d\ntarget-present=%d\n", !!by_name, !!by_ordinal, !!direct);
    printf("name-is-target=%d\nordinal-is-target=%d\n", by_name && by_name == direct, by_ordinal && by_ordinal == direct);
    if (!direct || !GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, (LPCSTR)direct, &owner)) return 5;
    printf("target-owned-by-dpnet=%d\n", owner == target);
    for (i = 0; i < sizeof(bad)/sizeof(bad[0]); ++i)
        printf("missing-%s=%d\n", bad[i], !GetProcAddress(module, bad[i]));
    printf("missing-ordinal-2=%d\n", !GetProcAddress(module, MAKEINTRESOURCEA(2)));
    if (!by_name || !by_ordinal || !direct || by_name != direct || by_ordinal != direct || owner != target) return 6;
    _Static_assert(sizeof(create_fn) == sizeof(FARPROC), "function pointer size");
    memcpy(&call[0], &by_name, sizeof(by_name));
    memcpy(&call[1], &by_ordinal, sizeof(by_ordinal));
    memcpy(&call[2], &direct, sizeof(direct));
    for (i = 0; i < 3; ++i) {
        void *out = (void *)(ULONG_PTR)0x1234;
        HRESULT null_out = call[i](&invalid_guid, NULL, NULL);
        HRESULT invalid = call[i](&invalid_guid, &out, NULL);
        printf("call-%u-null=%08lx invalid=%08lx unchanged=%d\n", i,
               (unsigned long)null_out, (unsigned long)invalid, out == (void *)(ULONG_PTR)0x1234);
    }
    puts("complete");
    FreeLibrary(target);
    FreeLibrary(module);
    return 0;
}
