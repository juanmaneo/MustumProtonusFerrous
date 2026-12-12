#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "exports_generated.h"

#define EXCEPTION_WINE_STUB 0x80000100u

typedef HRESULT (WINAPI *hresult_fn)(void);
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
        strcmp(module, "connect.dll") || strcmp(function, expected_stub))
    {
        printf("stub-mismatch code=%08lx flags=%08lx count=%lu module=%s function=%s\n",
               (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters, module, function);
        fflush(stdout);
        ExitProcess(2);
    }

    printf("stub code=%08lx flags=%08lx count=2 module=connect.dll function=%s\n",
           (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
           function);
    fflush(stdout);
    ExitProcess(0);
}

int main(int argc, char **argv)
{
    HMODULE module = LoadLibraryA("connect.dll");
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
        hresult_fn function = NULL;
        if (!proc) return 3;
        memcpy(&function, &proc, sizeof(function));
        printf("DllCanUnloadNow hr=%08lx\n", (unsigned long)function());
    }

    {
        FARPROC proc = GetProcAddress(module, "IsInternetConnected");
        hresult_fn function = NULL;
        if (!proc) return 4;
        memcpy(&function, &proc, sizeof(function));
        printf("IsInternetConnected hr=%08lx\n", (unsigned long)function());
    }

    if (argc > 1)
    {
        FARPROC proc;
        stub_fn function = NULL;
        expected_stub = argv[1];
        if (!AddVectoredExceptionHandler(1, capture_stub)) return 5;
        proc = GetProcAddress(module, expected_stub);
        if (!proc) return 6;
        memcpy(&function, &proc, sizeof(function));
        function();
        printf("stub-returned\n");
        return 7;
    }

    FreeLibrary(module);
    return 0;
}
