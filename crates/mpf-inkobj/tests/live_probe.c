#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "exports_generated.h"

typedef HRESULT (WINAPI *dll_can_unload_now_fn)(void);
typedef HRESULT (WINAPI *dll_get_class_object_fn)(REFCLSID, REFIID, void **);
typedef HRESULT (WINAPI *dll_server_fn)(void);

int main(void)
{
    HMODULE module = LoadLibraryA("inkobj.dll");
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
        FARPROC proc = GetProcAddress(module, "DllCanUnloadNow");
        dll_can_unload_now_fn function = NULL;
        if (!proc) return 3;
        memcpy(&function, &proc, sizeof(function));
        printf("DllCanUnloadNow hr=%ld\n", (long)function());
    }

    {
        FARPROC proc = GetProcAddress(module, "DllGetClassObject");
        dll_get_class_object_fn function = NULL;
        void *object = (void *)(ULONG_PTR)0x1234;
        HRESULT result;
        if (!proc) return 4;
        memcpy(&function, &proc, sizeof(function));
        result = function(NULL, NULL, &object);
        printf("DllGetClassObject hr=%08lx ppv_unchanged=%d\n",
               (unsigned long)result, object == (void *)(ULONG_PTR)0x1234);
    }

    {
        FARPROC proc = GetProcAddress(module, "DllRegisterServer");
        dll_server_fn function = NULL;
        if (!proc) return 5;
        memcpy(&function, &proc, sizeof(function));
        printf("DllRegisterServer hr=%ld\n", (long)function());
    }

    {
        FARPROC proc = GetProcAddress(module, "DllUnregisterServer");
        dll_server_fn function = NULL;
        if (!proc) return 6;
        memcpy(&function, &proc, sizeof(function));
        printf("DllUnregisterServer hr=%ld\n", (long)function());
    }

    FreeLibrary(module);
    return 0;
}
