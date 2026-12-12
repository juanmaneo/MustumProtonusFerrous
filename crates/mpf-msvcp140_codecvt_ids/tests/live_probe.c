#include <windows.h>
#include <stdio.h>
#include "exports_generated.h"

int main(void)
{
    HMODULE module = LoadLibraryA("msvcp140_codecvt_ids.dll");
    const SIZE_T *addresses[sizeof(exports) / sizeof(exports[0])];
    size_t index;

    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 2;
    }
    if (sizeof(SIZE_T) != 4) return 3;

    for (index = 0; index < sizeof(exports) / sizeof(exports[0]); ++index)
    {
        const struct export_row *row = &exports[index];
        FARPROC by_name = GetProcAddress(module, row->name);
        FARPROC by_ordinal = GetProcAddress(module, MAKEINTRESOURCEA(row->ordinal));
        const SIZE_T *data = (const SIZE_T *)by_name;
        int distinct = data != NULL;
        size_t previous;

        for (previous = 0; previous < index; ++previous)
            if (addresses[previous] == data) distinct = 0;
        addresses[index] = data;

        printf("ordinal=%u name=%s named=%d ordinal_present=%d same_address=%d size=%u value=",
               (unsigned int)row->ordinal, row->name, by_name != NULL, by_ordinal != NULL,
               by_name != NULL && by_name == by_ordinal, (unsigned int)sizeof(SIZE_T));
        if (data) printf("%u", (unsigned int)*data);
        else printf("missing");
        printf(" distinct=%d\n", distinct);
    }

    FreeLibrary(module);
    return 0;
}
