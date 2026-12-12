#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "exports_generated.h"

#define EXCEPTION_WINE_STUB 0x80000100u

typedef HRESULT (WINAPI *dll_can_unload_now_fn)(void);
typedef HRESULT (WINAPI *dll_server_fn)(void);
typedef HRESULT (WINAPI *init_fn)(DWORD);
typedef void (WINAPI *stub_fn)(void);

static const char *expected_stub;

static LONG CALLBACK capture_stub(PEXCEPTION_POINTERS pointers)
{
    EXCEPTION_RECORD *record = pointers->ExceptionRecord;
    const char *module = (const char *)record->ExceptionInformation[0];
    const char *function = (const char *)record->ExceptionInformation[1];

    if (record->ExceptionCode != EXCEPTION_WINE_STUB ||
        record->ExceptionFlags != EXCEPTION_NONCONTINUABLE ||
        record->NumberParameters != 2 ||
        strcmp(module, "msctfmonitor.dll") || strcmp(function, expected_stub))
    {
        printf("stub-mismatch code=%08lx flags=%08lx count=%lu module=%s function=%s\n",
               (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters, module, function);
        fflush(stdout);
        ExitProcess(2);
    }

    printf("stub code=%08lx flags=%08lx count=%lu module=%s function=%s\n",
           (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
           (unsigned long)record->NumberParameters, module, function);
    fflush(stdout);
    ExitProcess(0);
}

int main(int argc, char **argv)
{
    HMODULE module = LoadLibraryA("msctfmonitor.dll");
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
        printf("DllCanUnloadNow hr=%08lx\n", (unsigned long)function());
    }

    {
        FARPROC proc = GetProcAddress(module, "DllRegisterServer");
        dll_server_fn function = NULL;
        if (!proc) return 4;
        memcpy(&function, &proc, sizeof(function));
        printf("DllRegisterServer hr=%08lx\n", (unsigned long)function());
    }

    {
        FARPROC proc = GetProcAddress(module, "DllUnregisterServer");
        dll_server_fn function = NULL;
        if (!proc) return 5;
        memcpy(&function, &proc, sizeof(function));
        printf("DllUnregisterServer hr=%08lx\n", (unsigned long)function());
    }

    {
        FARPROC proc = GetProcAddress(module, "InitLocalMsCtfMonitor");
        init_fn function = NULL;
        const DWORD flags[] = {0, 1, 0x80000000u, 0xffffffffu};
        if (!proc) return 6;
        memcpy(&function, &proc, sizeof(function));
        for (index = 0; index < sizeof(flags) / sizeof(flags[0]); ++index)
            printf("InitLocalMsCtfMonitor flags=%08lx hr=%08lx\n",
                   (unsigned long)flags[index], (unsigned long)function(flags[index]));
    }

    if (argc > 1)
    {
        FARPROC proc;
        stub_fn function = NULL;
        expected_stub = argv[1];
        if (!AddVectoredExceptionHandler(1, capture_stub)) return 7;
        proc = GetProcAddress(module, expected_stub);
        if (!proc) return 8;
        memcpy(&function, &proc, sizeof(function));
        function();
        printf("stub-returned\n");
        return 9;
    }

    FreeLibrary(module);
    return 0;
}
