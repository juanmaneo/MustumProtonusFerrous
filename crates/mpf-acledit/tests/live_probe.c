#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "exports_generated.h"

int main(void)
{
    HMODULE module = LoadLibraryA("acledit.dll");
    size_t index;

    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 2;
    }

    for (index = 0; index < sizeof(exports) / sizeof(exports[0]); ++index)
    {
        const struct export_row *row = &exports[index];
        FARPROC by_name = GetProcAddress(module, row->name);
        FARPROC by_ordinal = GetProcAddress(module, MAKEINTRESOURCEA(row->ordinal));

        printf("ordinal=%u name=%s named=%d ordinal_present=%d same=%d\n",
               (unsigned int)row->ordinal, row->name, by_name != NULL,
               by_ordinal != NULL, by_name == by_ordinal);
    }

    {
        FARPROC proc = GetProcAddress(module, "FMExtensionProcW");
        LONG (WINAPI *function)(HWND, WPARAM, LPARAM) = NULL;
        if (!proc) return 3;
        memcpy(&function, &proc, sizeof(function));
        printf("FMExtensionProcW result=%ld\n", function(NULL, 0, 0));
    }

    {
        FARPROC proc = GetProcAddress(module, "DllMain");
        BOOL (WINAPI *function)(HINSTANCE, DWORD, LPVOID) = NULL;
        if (!proc) return 4;
        memcpy(&function, &proc, sizeof(function));
        printf("DllMain detach=%d\n", function(module, DLL_PROCESS_DETACH, NULL));
    }

    FreeLibrary(module);
    return 0;
}
