#include <windows.h>
#include <stdint.h>
#include <stdio.h>

#define ARRAY_SIZE(array) (sizeof(array) / sizeof((array)[0]))

typedef HRESULT (WINAPI *CREATE_PORT_FN)(LPVOID, LPVOID, LPVOID);
typedef HRESULT (WINAPI *ENUM_LEGACY_FN)(LPVOID, LPVOID);

static int check_create_port(HMODULE module)
{
    FARPROC named = GetProcAddress(module, "CreateCDirectMusicEmulatePort");
    FARPROC ordinal = GetProcAddress(module, MAKEINTRESOURCEA(1));
    CREATE_PORT_FN function;
    LPVOID arguments[][3] = {
        { NULL, NULL, NULL },
        { (LPVOID)(uintptr_t)1, (LPVOID)(uintptr_t)UINTPTR_MAX, (LPVOID)(uintptr_t)0x1234 },
        { (LPVOID)(uintptr_t)UINTPTR_MAX, (LPVOID)(uintptr_t)0, (LPVOID)(uintptr_t)1 },
    };
    size_t index;

    if (!named || named != ordinal)
    {
        printf("export-mismatch=CreateCDirectMusicEmulatePort ordinal=1\n");
        return 1;
    }
    function = (CREATE_PORT_FN)named;
    for (index = 0; index < ARRAY_SIZE(arguments); ++index)
    {
        HRESULT result = function(arguments[index][0], arguments[index][1], arguments[index][2]);
        if (result != S_OK)
        {
            printf("unexpected-result=CreateCDirectMusicEmulatePort index=%u value=0x%08lx\n",
                   (unsigned int)index, (unsigned long)result);
            return 2;
        }
    }
    printf("CreateCDirectMusicEmulatePort ordinal=1 calls=%u result=0x%08lx\n",
           (unsigned int)ARRAY_SIZE(arguments), (unsigned long)S_OK);
    return 0;
}

static int check_enum_legacy_devices(HMODULE module)
{
    FARPROC named = GetProcAddress(module, "EnumLegacyDevices");
    FARPROC ordinal = GetProcAddress(module, MAKEINTRESOURCEA(2));
    ENUM_LEGACY_FN function;
    LPVOID arguments[][2] = {
        { NULL, NULL },
        { (LPVOID)(uintptr_t)1, (LPVOID)(uintptr_t)UINTPTR_MAX },
        { (LPVOID)(uintptr_t)UINTPTR_MAX, (LPVOID)(uintptr_t)0 },
    };
    size_t index;

    if (!named || named != ordinal)
    {
        printf("export-mismatch=EnumLegacyDevices ordinal=2\n");
        return 3;
    }
    function = (ENUM_LEGACY_FN)named;
    for (index = 0; index < ARRAY_SIZE(arguments); ++index)
    {
        HRESULT result = function(arguments[index][0], arguments[index][1]);
        if (result != S_OK)
        {
            printf("unexpected-result=EnumLegacyDevices index=%u value=0x%08lx\n",
                   (unsigned int)index, (unsigned long)result);
            return 4;
        }
    }
    printf("EnumLegacyDevices ordinal=2 calls=%u result=0x%08lx\n",
           (unsigned int)ARRAY_SIZE(arguments), (unsigned long)S_OK);
    return 0;
}

int main(void)
{
    HMODULE module = LoadLibraryA("dmusic32.dll");
    int result;

    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 5;
    }
    result = check_create_port(module);
    if (!result) result = check_enum_legacy_devices(module);
    FreeLibrary(module);
    return result;
}
