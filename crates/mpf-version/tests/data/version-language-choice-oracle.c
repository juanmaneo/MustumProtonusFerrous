#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <winver.h>

static void report(DWORD flags, LPCWSTR path)
{
    DWORD size = GetFileVersionInfoSizeExW(flags, path, NULL);
    BYTE *data;
    WORD *translation;
    UINT length;

    if (!size)
    {
        printf("flags=%lu ok=0\n", (unsigned long)flags);
        return;
    }
    data = malloc(size);
    if (!data)
    {
        printf("flags=%lu ok=0\n", (unsigned long)flags);
        return;
    }
    if (GetFileVersionInfoExW(flags, path, 0, size, data) &&
        VerQueryValueW(data, L"\\VarFileInfo\\Translation", (void **)&translation, &length) &&
        length >= 2 * sizeof(WORD))
        printf("flags=%lu lang=%04x\n", (unsigned long)flags, translation[0]);
    else
        printf("flags=%lu ok=0\n", (unsigned long)flags);
    free(data);
}

int main(void)
{
    WCHAR path[MAX_PATH];

    if (!GetModuleFileNameW(NULL, path, MAX_PATH)) return 2;
    if (!SetThreadLocale(0x040c)) return 3;
    SetThreadUILanguage(0x040c);
    printf("prefs=%04x,%04x,%04x\n", (unsigned int)LOWORD(GetThreadLocale()),
           (unsigned int)GetUserDefaultLangID(), (unsigned int)GetSystemDefaultLangID());
    report(0, path);
    report(FILE_VER_GET_LOCALISED, path);
    return 0;
}
