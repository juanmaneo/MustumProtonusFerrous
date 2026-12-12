#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "exports_generated.h"

typedef BOOL (WINAPI *setup_color_matching_w_fn)(void *);

int main(void)
{
    HMODULE module = LoadLibraryA("icmui.dll");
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
        FARPROC proc = GetProcAddress(module, "SetupColorMatchingW");
        setup_color_matching_w_fn function = NULL;
        BOOL result;
        DWORD error;
        if (!proc) return 3;
        memcpy(&function, &proc, sizeof(function));
        SetLastError(0xdeadbeef);
        result = function(NULL);
        error = GetLastError();
        printf("SetupColorMatchingW result=%d last_error=%lu\n",
               result, (unsigned long)error);
    }

    FreeLibrary(module);
    return 0;
}
