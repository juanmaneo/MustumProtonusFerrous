/* Live oracle probe for GetFileVersionInfoSizeW / GetFileVersionInfoExW and
 * VerQueryValueA.
 *
 * The probe carries its own VERSIONINFO resource (see version-info-oracle.rc),
 * so it queries itself. It prints the size the size-call reports, the block's
 * declared wLength, the four bytes the ExW call writes at wLength (the "FE2X"
 * scratch signature), and the ANSI bytes VerQueryValueA returns for a text
 * value. */
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <winver.h>

static int report_truncated_case(LPCWSTR path, unsigned int index, DWORD size)
{
    BYTE *buffer = malloc(size);
    DWORD i;
    BOOL result;

    if (!buffer) return 0;
    memset(buffer, 0xa5, size);
    result = GetFileVersionInfoExW(FILE_VER_GET_LOCALISED, path, 0, size, buffer);
    printf("trunc%u_size=%lu trunc%u_ok=%u trunc%u_data=", index, (unsigned long)size,
           index, (unsigned int)!!result, index);
    for (i = 0; i < size; i++) printf("%02x", (unsigned)buffer[i]);
    putchar('\n');
    free(buffer);
    return 1;
}

int main(int argc, char **argv)
{
    WCHAR path[MAX_PATH];
    DWORD handle = 0, size, i;
    BYTE *buffer;
    WORD w_length;

    (void)argc;
    if (!MultiByteToWideChar(CP_ACP, 0, argv[0], -1, path, MAX_PATH)) return 2;

    size = GetFileVersionInfoSizeW(path, &handle);
    printf("size=%lu\n", (unsigned long)size);
    if (!size) return 0;

    buffer = (BYTE *)calloc(size, 1);
    if (!buffer) return 2;
    if (!GetFileVersionInfoExW(FILE_VER_GET_LOCALISED, path, 0, size, buffer)) {
        printf("exw=0\n");
        free(buffer);
        return 0;
    }

    w_length = *(WORD *)buffer;
    printf("wLength=%u sig=", (unsigned)w_length);
    for (i = 0; i < 4; i++) printf("%02x", (unsigned)buffer[w_length + i]);
    putchar('\n');

    {
        DWORD sizes[] = { 2, 7, w_length > 2 ? w_length - 1 : 2,
                          w_length, w_length + 3, w_length + 4, size };
        unsigned int index;

        for (index = 0; index < sizeof(sizes) / sizeof(sizes[0]); index++)
            if (!report_truncated_case(path, index, sizes[index])) return 2;
    }

    {
        LPVOID ptr = NULL;
        UINT len = 0;
        if (VerQueryValueA(buffer, "\\StringFileInfo\\040904b0\\FileDescription", &ptr, &len)) {
            printf("desc=");
            for (i = 0; i < len; i++) printf("%02x", (unsigned)((BYTE *)ptr)[i]);
            putchar('\n');
        } else {
            printf("desc=missing\n");
        }

        ptr = NULL;
        len = 0;
        if (VerQueryValueA(buffer, "\\VarFileInfo\\Translation", &ptr, &len)) {
            printf("translation_len=%lu translation=", (unsigned long)len);
            for (i = 0; i < len; i++) printf("%02x", (unsigned)((BYTE *)ptr)[i]);
            putchar('\n');
        } else {
            printf("translation=missing\n");
        }

        ptr = NULL;
        len = 0;
        if (VerQueryValueA(buffer, "\\StringFileInfo\\040904b0\\Empty", &ptr, &len)) {
            printf("empty_len=%lu empty=", (unsigned long)len);
            for (i = 0; i < len; i++) printf("%02x", (unsigned)((BYTE *)ptr)[i]);
            putchar('\n');
        } else {
            printf("empty=missing\n");
        }
    }

    free(buffer);
    return 0;
}
