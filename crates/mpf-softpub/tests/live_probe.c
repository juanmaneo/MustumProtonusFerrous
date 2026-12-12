#include <windows.h>
#include <stdio.h>
#include "exports_generated.h"

int main(void)
{
    HMODULE module = LoadLibraryA("softpub.dll");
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
        int forward_match = -1;

        if (row->module)
        {
            char module_name[64];
            HMODULE target_module;
            FARPROC target;
            int length = snprintf(module_name, sizeof(module_name), "%s.dll", row->module);
            if (length < 0 || (size_t)length >= sizeof(module_name)) return 3;
            target_module = LoadLibraryA(module_name);
            target = target_module ? GetProcAddress(target_module, row->function) : NULL;
            forward_match = target && by_name == target && by_ordinal == target;
        }

        printf("ordinal=%u name=%s named=%d ordinal_present=%d forward_match=",
               (unsigned int)row->ordinal, row->name, by_name != NULL, by_ordinal != NULL);
        if (forward_match < 0) printf("-\n");
        else printf("%d\n", forward_match);
    }

    FreeLibrary(module);
    return 0;
}
