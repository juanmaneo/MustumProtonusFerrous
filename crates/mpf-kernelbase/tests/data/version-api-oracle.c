#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <winver.h>

static const BYTE ne_query_block[48] = {
    48, 0, 0, 0,
    'V', 'S', '_', 'V', 'E', 'R', 'S', 'I', 'O', 'N', '_', 'I', 'N', 'F', 'O', 0,
    28, 0, 0, 0,
    'G', 'r', 'o', 'u', 'p', 0, 0, 0,
    16, 0, 3, 0,
    'N', 'a', 'm', 'e', 0, 0, 0, 0,
    'A', 'B', 0, 0
};

static void print_wide(const WCHAR *value, UINT length)
{
    char utf8[512];
    int bytes;

    bytes = WideCharToMultiByte(CP_UTF8, 0, value, (int)length, utf8, sizeof(utf8) - 1, NULL, NULL);
    if (bytes < 0) bytes = 0;
    utf8[bytes] = 0;
    printf("%s", utf8);
}

static void print_hex(const unsigned char *bytes, UINT length)
{
    UINT i;

    for (i = 0; i < length; ++i) printf("%02x", bytes[i]);
}

static void show_info_w_boundary(const WCHAR *path, const char *label, DWORD size)
{
    unsigned char *data = malloc(size ? size : 1);
    BOOL ok;

    memset(data, 0xa5, size ? size : 1);
    ok = GetFileVersionInfoExW(FILE_VER_GET_LOCALISED, path, 0, size, data);
    printf("%s=%d bytes=", label, ok);
    print_hex(data, size);
    putchar('\n');
    free(data);
}

static int tmp_shape_a(const char *tmp)
{
    size_t len = strlen(tmp);

    return len > 4 && tmp[0] == 'v' && tmp[1] == 'e' && tmp[2] == 'r' &&
           !strcmp(tmp + len - 4, ".tmp");
}

static void show_find_a(const char *label, DWORD flags, const char *name,
                        const char *win_dir, const char *app_dir)
{
    char cur[1024], dest[1024];
    UINT cur_len = 1024, dest_len = 1024;
    DWORD ret;

    memset(cur, 0, sizeof(cur));
    memset(dest, 0, sizeof(dest));
    ret = VerFindFileA(flags, (LPSTR)name, (LPSTR)win_dir, (LPSTR)app_dir,
                       cur, &cur_len, dest, &dest_len);
    printf("%s=%lu cur=%s dest=%s\n", label, (unsigned long)ret, cur, dest);
}

static void show_find_w(const char *label, DWORD flags, const WCHAR *name,
                        const WCHAR *win_dir, const WCHAR *app_dir)
{
    WCHAR cur[1024], dest[1024];
    UINT cur_len = 1024, dest_len = 1024;
    DWORD ret;

    memset(cur, 0, sizeof(cur));
    memset(dest, 0, sizeof(dest));
    ret = VerFindFileW(flags, (LPWSTR)name, (LPWSTR)win_dir, (LPWSTR)app_dir,
                       cur, &cur_len, dest, &dest_len);
    printf("%s=%lu cur=", label, (unsigned long)ret);
    print_wide(cur, lstrlenW(cur));
    printf(" dest=");
    print_wide(dest, lstrlenW(dest));
    putchar('\n');
}

int main(int argc, char **argv)
{
    WCHAR path[1024], app_path_w[1024], src_path_w[1024], dest_path_w[1024], mismatch_path_w[1024];
    WCHAR dest_file_w[1024], cur_small_w[16], dest_small_w[16];
    DWORD size_w, size_a, size_standard_w, size_standard_a, install_a, install_w;
    UINT tmp_len_a = 260, tmp_len_w = 260, len, cur_len, dest_len;
    DWORD boundary_sizes[7], boundary_index, declared_len;
    char tmp_a[260], dest_file_a[1024], cur_small_a[16], dest_small_a[16];
    WCHAR tmp_w[260];
    void *data_w, *data_a, *value;
    BOOL ok;
    char name_a[64];
    WCHAR name_w[64];
    UINT name_len;
    unsigned int i;
    HMODULE version_dll;
    static const char *exports[] = {
        "GetFileVersionInfoA", "GetFileVersionInfoExA", "GetFileVersionInfoExW",
        "GetFileVersionInfoSizeA", "GetFileVersionInfoSizeExA", "GetFileVersionInfoSizeExW",
        "GetFileVersionInfoSizeW", "GetFileVersionInfoW", "VerFindFileA", "VerFindFileW",
        "VerInstallFileA", "VerInstallFileW", "VerLanguageNameA", "VerLanguageNameW",
        "VerQueryValueA", "VerQueryValueW",
    };

    if (argc != 8 || !MultiByteToWideChar(CP_UTF8, 0, argv[1], -1, path, 1024) ||
        !MultiByteToWideChar(CP_UTF8, 0, argv[2], -1, app_path_w, 1024) ||
        !MultiByteToWideChar(CP_UTF8, 0, argv[3], -1, src_path_w, 1024) ||
        !MultiByteToWideChar(CP_UTF8, 0, argv[5], -1, dest_path_w, 1024) ||
        !MultiByteToWideChar(CP_UTF8, 0, argv[7], -1, mismatch_path_w, 1024)) return 2;

    version_dll = GetModuleHandleA("version.dll");
    for (i = 0; i < sizeof(exports) / sizeof(exports[0]); ++i)
        printf("export=%s:%d\n", exports[i], GetProcAddress(version_dll, exports[i]) != NULL);

    show_find_a("findA", 0, "fixture.dll", NULL, argv[2]);
    show_find_w("findW", 0, L"fixture.dll", NULL, app_path_w);

    cur_len = 2;
    dest_len = 2;
    len = VerFindFileA(0, (LPSTR)"fixture.dll", NULL, argv[2], cur_small_a, &cur_len,
                       dest_small_a, &dest_len);
    printf("findASmall=%lu curlen_ok=%d destlen_ok=%d\n", (unsigned long)len,
           cur_len == strlen(argv[2]) + 1, dest_len == strlen(argv[2]) + 1);
    cur_len = 2;
    dest_len = 2;
    len = VerFindFileW(0, (LPWSTR)L"fixture.dll", NULL, app_path_w, cur_small_w,
                       &cur_len, dest_small_w, &dest_len);
    printf("findWSmall=%lu curlen_ok=%d destlen_ok=%d\n", (unsigned long)len,
           cur_len == (UINT)lstrlenW(app_path_w) + 1,
           dest_len == (UINT)lstrlenW(app_path_w) + 1);

    show_find_a("findAShared", VFFF_ISSHAREDFILE, "fixture.dll",
                "C:\\windows\\system32", argv[2]);
    show_find_w("findWShared", VFFF_ISSHAREDFILE, L"fixture.dll",
                L"C:\\windows\\system32", app_path_w);
    show_find_a("findASharedAbsent", VFFF_ISSHAREDFILE, "absent.dll",
                "C:\\windows\\system32", argv[2]);
    show_find_w("findWSharedAbsent", VFFF_ISSHAREDFILE, L"absent.dll",
                L"C:\\windows\\system32", app_path_w);

    install_a = VerInstallFileA(0, "fixture.dll", "fixture.dll", argv[3], argv[4], NULL,
                                tmp_a, &tmp_len_a);
    sprintf(dest_file_a, "%s\\fixture.dll", argv[4]);
    printf("installA=%lu exists=%d\n", (unsigned long)install_a,
           GetFileAttributesA(dest_file_a) != INVALID_FILE_ATTRIBUTES);
    lstrcpyW(dest_file_w, dest_path_w);
    lstrcatW(dest_file_w, L"\\fixture.dll");
    tmp_len_w = 260;
    install_w = VerInstallFileW(0, L"fixture.dll", L"fixture.dll", src_path_w, dest_path_w,
                                NULL, tmp_w, &tmp_len_w);
    printf("installW=%lu exists=%d\n", (unsigned long)install_w,
           GetFileAttributesW(dest_file_w) != INVALID_FILE_ATTRIBUTES);

    tmp_len_a = 260;
    tmp_a[0] = 0;
    install_a = VerInstallFileA(0, "fixture.dll", "fixture.dll", argv[3], argv[6], NULL,
                                tmp_a, &tmp_len_a);
    printf("installMismatchA=%lu tmpok=%d\n", (unsigned long)install_a,
           (install_a & VIF_TEMPFILE) && tmp_shape_a(tmp_a));
    sprintf(dest_file_a, "%s\\fixture.dll", argv[6]);
    install_a = VerInstallFileA(VIFF_FORCEINSTALL, "fixture.dll", "fixture.dll", argv[3],
                                argv[6], NULL, tmp_a, &tmp_len_a);
    printf("installForceA=%lu exists=%d\n", (unsigned long)install_a,
           GetFileAttributesA(dest_file_a) != INVALID_FILE_ATTRIBUTES);

    tmp_len_w = 260;
    tmp_w[0] = 0;
    install_w = VerInstallFileW(0, L"fixture.dll", L"fixture.dll", src_path_w, mismatch_path_w,
                                NULL, tmp_w, &tmp_len_w);
    printf("installMismatchW=%lu tmpok=%d\n", (unsigned long)install_w,
           (install_w & VIF_TEMPFILE) != 0);

    SetLastError(0xdeadbeef);
    size_w = GetFileVersionInfoSizeExW(FILE_VER_GET_LOCALISED, path, NULL);
    printf("sizeW=%lu err=%lu\n", (unsigned long)size_w, (unsigned long)GetLastError());
    SetLastError(0xdeadbeef);
    size_a = GetFileVersionInfoSizeExA(FILE_VER_GET_LOCALISED, argv[1], NULL);
    printf("sizeA=%lu err=%lu\n", (unsigned long)size_a, (unsigned long)GetLastError());
    SetLastError(0xdeadbeef);
    size_standard_w = GetFileVersionInfoSizeW(path, NULL);
    printf("sizeWDefault=%lu err=%lu\n", (unsigned long)size_standard_w, (unsigned long)GetLastError());
    SetLastError(0xdeadbeef);
    size_standard_a = GetFileVersionInfoSizeA(argv[1], NULL);
    printf("sizeADefault=%lu err=%lu\n", (unsigned long)size_standard_a, (unsigned long)GetLastError());

    data_w = calloc(size_w ? size_w : 1, 1);
    SetLastError(0xdeadbeef);
    ok = GetFileVersionInfoExW(FILE_VER_GET_LOCALISED, path, 0, size_w, data_w);
    printf("infoW=%d err=%lu\n", ok, (unsigned long)GetLastError());
    declared_len = ((const WORD *)data_w)[0];
    boundary_sizes[0] = 2;
    boundary_sizes[1] = 7;
    boundary_sizes[2] = declared_len > 2 ? declared_len - 1 : 2;
    boundary_sizes[3] = declared_len;
    boundary_sizes[4] = declared_len + 3;
    boundary_sizes[5] = declared_len + 4;
    boundary_sizes[6] = size_w;
    for (boundary_index = 0; boundary_index < 7; ++boundary_index)
    {
        char label[64];
        sprintf(label, "infoBoundaryW%lu", (unsigned long)boundary_sizes[boundary_index]);
        show_info_w_boundary(path, label, boundary_sizes[boundary_index]);
    }
    value = NULL;
    len = 0;
    ok = VerQueryValueW(data_w, L"\\StringFileInfo\\040904E4\\FileDescription", &value, &len);
    printf("queryW=%d len=%u value=", ok, len);
    if (ok) print_wide(value, len);
    putchar('\n');
    value = NULL;
    len = 0;
    ok = VerQueryValueW(data_w, L"\\", &value, &len);
    printf("rootW=%d len=%u sig=%08x\n", ok, len, ok ? (unsigned int)*(const DWORD *)value : 0u);
    value = NULL;
    len = 0;
    ok = VerQueryValueW(data_w, L"\\VarFileInfo\\Translation", &value, &len);
    printf("transW=%d len=%u bytes=", ok, len);
    if (ok) print_hex(value, len);
    putchar('\n');
    value = NULL;
    len = 0;
    ok = VerQueryValueW(data_w, L"\\stringfileinfo\\040904e4\\filedescription", &value, &len);
    printf("caseW=%d len=%u value=", ok, len);
    if (ok) print_wide(value, len);
    putchar('\n');
    value = NULL;
    len = 0;
    ok = VerQueryValueW(data_w, L"\\StringFileInfo\\040904E4\\NoSuch", &value, &len);
    printf("missingW=%d len=%u\n", ok, len);

    data_a = calloc(size_a ? size_a : 1, 1);
    SetLastError(0xdeadbeef);
    ok = GetFileVersionInfoExA(FILE_VER_GET_LOCALISED, argv[1], 0, size_a, data_a);
    printf("infoA=%d err=%lu\n", ok, (unsigned long)GetLastError());
    value = NULL;
    len = 0;
    ok = VerQueryValueA(data_a, "\\StringFileInfo\\040904E4\\FileDescription", &value, &len);
    printf("queryA=%d len=%u value=", ok, len);
    if (ok) printf("%.*s", (int)len, (const char *)value);
    putchar('\n');
    value = NULL;
    len = 0;
    ok = VerQueryValueA(data_a, "\\", &value, &len);
    printf("rootA=%d len=%u sig=%08x\n", ok, len, ok ? (unsigned int)*(const DWORD *)value : 0u);
    value = NULL;
    len = 0;
    ok = VerQueryValueA(data_a, "\\VarFileInfo\\Translation", &value, &len);
    printf("transA=%d len=%u bytes=", ok, len);
    if (ok) print_hex(value, len);
    putchar('\n');
    value = NULL;
    len = 0;
    ok = VerQueryValueA(data_a, "\\stringfileinfo\\040904e4\\filedescription", &value, &len);
    printf("caseA=%d len=%u value=", ok, len);
    if (ok) printf("%.*s", (int)len, (const char *)value);
    putchar('\n');

    SetLastError(0xdeadbeef);
    size_w = GetFileVersionInfoSizeExW(0, NULL, NULL);
    printf("nullSize=%lu err=%lu\n", (unsigned long)size_w, (unsigned long)GetLastError());
    SetLastError(0xdeadbeef);
    size_w = GetFileVersionInfoSizeExW(0, L"", NULL);
    printf("emptySize=%lu err=%lu\n", (unsigned long)size_w, (unsigned long)GetLastError());
    SetLastError(0xdeadbeef);
    ok = GetFileVersionInfoExW(0, path, 0, 0, NULL);
    printf("nullData=%d err=%lu\n", ok, (unsigned long)GetLastError());

    SetLastError(0xdeadbeef);
    name_len = VerLanguageNameA(0x0414, name_a, sizeof(name_a));
    printf("languageA=%u bytes=", name_len);
    for (i = 0; i + 1 < name_len; ++i) printf("%02x", (unsigned char)name_a[i]);
    putchar('\n');
    name_len = VerLanguageNameW(0x0414, name_w, sizeof(name_w) / sizeof(name_w[0]));
    printf("languageW=%u value=", name_len);
    if (name_len) print_wide(name_w, name_len - 1);
    putchar('\n');

    {
        BYTE ne_data[256] = {0};
        LPVOID ne_value = NULL;
        UINT ne_len = 0;

        memcpy(ne_data, ne_query_block, sizeof(ne_query_block));
        ok = VerQueryValueW(ne_data, L"\\group\\name", &ne_value, &ne_len);
        printf("neQueryW=%d len=%u scratch=%d bytes=", ok, ne_len,
               ok && (const BYTE *)ne_value >= ne_data + sizeof(ne_query_block));
        if (ok) print_hex(ne_value, ne_len * sizeof(WCHAR));
        putchar('\n');
    }

    free(data_w);
    free(data_a);
    return 0;
}
