#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "exports_generated.h"

typedef void *(WINAPI *snmp_mgr_open_fn)(char *, char *, int, int);
typedef BOOL (WINAPI *snmp_mgr_trap_listen_fn)(HANDLE *);

int main(void)
{
    HMODULE module = LoadLibraryA("mgmtapi.dll");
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
        FARPROC proc = GetProcAddress(module, "SnmpMgrOpen");
        snmp_mgr_open_fn function = NULL;
        if (!proc) return 3;
        memcpy(&function, &proc, sizeof(function));
        printf("SnmpMgrOpen null=%d\n", function(NULL, NULL, 0, 0) == NULL);
    }

    {
        FARPROC proc = GetProcAddress(module, "SnmpMgrTrapListen");
        snmp_mgr_trap_listen_fn function = NULL;
        HANDLE available = (HANDLE)(ULONG_PTR)0x1234;
        BOOL result;
        DWORD error;
        if (!proc) return 4;
        memcpy(&function, &proc, sizeof(function));
        SetLastError(0xdead);
        result = function(&available);
        error = GetLastError();
        printf("SnmpMgrTrapListen result=%d last_error=%lu unchanged=%d\n",
               result, (unsigned long)error,
               available == (HANDLE)(ULONG_PTR)0x1234);
    }

    FreeLibrary(module);
    return 0;
}
