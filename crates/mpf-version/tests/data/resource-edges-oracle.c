/* Wine 11.22 kernelbase/version.c:409-433: find_ne_resource stops at the
 * matching name. Every accessed field is backed; only unvisited names are
 * truncated. Run in an artifact directory under the repository's target/. */
#include <windows.h>
#include <winver.h>
#include <stdio.h>
#include <string.h>

#define NE_AT 0x40
#define TABLE_AT 0x80
#define RESOURCE_AT 0x100
#define PAYLOAD_LEN 72
#define OUTPUT_LEN 80

static void put_word(BYTE *bytes, size_t at, WORD value)
{
    bytes[at] = (BYTE)value;
    bytes[at + 1] = (BYTE)(value >> 8);
}

static void put_dword(BYTE *bytes, size_t at, DWORD value)
{
    put_word(bytes, at, (WORD)value);
    put_word(bytes, at + 2, (WORD)(value >> 16));
}

static int write_fixture(const char *name, WORD advertised_count, unsigned int match_index)
{
    BYTE image[RESOURCE_AT + PAYLOAD_LEN] = {0};
    unsigned int index, stored_count = match_index + 1;
    WORD table_end = (WORD)(TABLE_AT + 2 + 8 + stored_count * 12 + 2);
    DWORD written = 0;
    HANDLE file;
    BOOL ok;

    memcpy(image, "MZ", 2);
    put_dword(image, 0x3c, NE_AT);
    memcpy(image + NE_AT, "NE", 2);
    put_word(image, NE_AT + 0x24, TABLE_AT - NE_AT);
    put_word(image, NE_AT + 0x26, table_end - NE_AT);
    put_word(image, TABLE_AT + 2, 0x8010);
    put_word(image, TABLE_AT + 4, advertised_count);
    for (index = 0; index < stored_count; ++index)
    {
        size_t entry = TABLE_AT + 2 + 8 + index * 12;
        put_word(image, entry, RESOURCE_AT);
        put_word(image, entry + 2, PAYLOAD_LEN);
        put_word(image, entry + 6, index == match_index ? 0x8001 : 0x8002);
    }
    put_word(image, RESOURCE_AT, PAYLOAD_LEN);
    put_word(image, RESOURCE_AT + 2, 52);
    memcpy(image + RESOURCE_AT + 4, "VS_VERSION_INFO", 16);
    put_dword(image, RESOURCE_AT + 20, 0xfeef04bd);
    put_dword(image, RESOURCE_AT + 24, 0x00010000);
    put_dword(image, RESOURCE_AT + 28, 0x00020003);
    put_dword(image, RESOURCE_AT + 32, 0x00040005);

    file = CreateFileA(name, GENERIC_WRITE, 0, NULL, CREATE_NEW, FILE_ATTRIBUTE_NORMAL, NULL);
    if (file == INVALID_HANDLE_VALUE) return 0;
    ok = WriteFile(file, image, sizeof(image), &written, NULL) && written == sizeof(image);
    CloseHandle(file);
    return !!ok;
}

static int report(const char *name, DWORD flags)
{
    WCHAR relative[MAX_PATH], path[MAX_PATH];
    BYTE output[OUTPUT_LEN];
    DWORD path_len, size, size_error, info_error, handle = 0xdeadbeef;
    HMODULE module;
    BOOL ok;
    unsigned int index;

    if (!MultiByteToWideChar(CP_ACP, 0, name, -1, relative, MAX_PATH)) return 0;
    path_len = GetFullPathNameW(relative, MAX_PATH, path, NULL);
    if (!path_len || path_len >= MAX_PATH) return 0;
    module = LoadLibraryExW(path, NULL, LOAD_LIBRARY_AS_IMAGE_RESOURCE);
    if (module) FreeLibrary(module);
    SetLastError(0xdeadbeef);
    size = GetFileVersionInfoSizeExW(flags, path, &handle);
    size_error = GetLastError();
    memset(output, 0xa5, sizeof(output));
    SetLastError(0xdeadbeef);
    ok = GetFileVersionInfoExW(flags, path, 0, sizeof(output), output);
    info_error = GetLastError();
    printf("case=%s flags=%lu mapped=%u size=%lu size_error=%lu handle=%lu ok=%u info_error=%lu data=",
           name, (unsigned long)flags, (unsigned int)(module != NULL), (unsigned long)size,
           (unsigned long)size_error, (unsigned long)handle, (unsigned int)!!ok,
           (unsigned long)info_error);
    for (index = 0; index < sizeof(output); ++index) printf("%02x", (unsigned int)output[index]);
    putchar('\n');
    return 1;
}

int main(void)
{
    static const struct
    {
        const char *name;
        WORD count;
        unsigned int match_index;
    } cases[] = {
        {"ne-control.ne", 1, 0},
        {"ne-first-match.ne", 2, 0},
        {"ne-second-match.ne", 3, 1}
    };
    unsigned int index;
    DWORD flags;

    for (index = 0; index < sizeof(cases) / sizeof(cases[0]); ++index)
    {
        if (!write_fixture(cases[index].name, cases[index].count, cases[index].match_index)) return 2;
        for (flags = 0; flags <= FILE_VER_GET_LOCALISED; ++flags)
            if (!report(cases[index].name, flags)) return 2;
    }
    return 0;
}
