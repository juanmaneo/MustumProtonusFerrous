#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <winver.h>

static void probe(DWORD flags, LPCWSTR path)
{
    DWORD size = GetFileVersionInfoSizeExW(flags, path, NULL);
    BYTE *data;
    BOOL result;
    WORD *translation;
    UINT length;

    if (!size)
    {
        printf("flags=%lu size=0 ok=0\n", (unsigned long)flags);
        return;
    }
    data = malloc(size);
    if (!data)
    {
        printf("flags=%lu size=%lu ok=0\n", (unsigned long)flags, (unsigned long)size);
        return;
    }
    result = GetFileVersionInfoExW(flags, path, 0, size, data);
    if (result && VerQueryValueW(data, L"\\VarFileInfo\\Translation", (void **)&translation, &length) &&
        length >= 2 * sizeof(WORD))
        printf("flags=%lu size=%lu ok=1 lang=%04x codepage=%04x\n",
               (unsigned long)flags, (unsigned long)size,
               translation[0], translation[1]);
    else
        printf("flags=%lu size=%lu ok=0\n", (unsigned long)flags, (unsigned long)size);
    free(data);
}

int main(void)
{
    WCHAR path[MAX_PATH];

    if (!GetModuleFileNameW(NULL, path, MAX_PATH)) return 2;
    probe(0, path);
    probe(FILE_VER_GET_LOCALISED, path);
    return 0;
}
