#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "exports_generated.h"

#define EXCEPTION_WINE_STUB 0x80000100u
#define EXPORT_STUB 1

typedef BOOL (WINAPI *access_check_fn)(DWORD, HANDLE, void *, HANDLE, void *, void **, DWORD, void *, void **);
typedef BOOL (WINAPI *free_context_fn)(HANDLE);
typedef BOOL (WINAPI *free_resource_manager_fn)(HANDLE);
typedef BOOL (WINAPI *initialize_context_fn)(DWORD, HANDLE, HANDLE, LARGE_INTEGER *, LUID, void *, HANDLE *);
typedef BOOL (WINAPI *initialize_resource_manager_fn)(DWORD, void *, void *, void *, const WCHAR *, HANDLE *);
typedef BOOL (WINAPI *install_security_event_source_fn)(DWORD, void *);
typedef DWORD (WINAPI *stub_fn)(void);

static const char *expected_stub;

static LONG CALLBACK capture_stub(PEXCEPTION_POINTERS pointers)
{
    EXCEPTION_RECORD *record = pointers->ExceptionRecord;
    const char *module = (const char *)record->ExceptionInformation[0];
    const char *function = (const char *)record->ExceptionInformation[1];

    if (record->ExceptionCode != EXCEPTION_WINE_STUB ||
        record->ExceptionFlags != EXCEPTION_NONCONTINUABLE ||
        record->NumberParameters != 2 ||
        strcmp(module, "authz.dll") || strcmp(function, expected_stub))
    {
        printf("stub-mismatch code=%08lx flags=%08lx count=%lu module=%s function=%s\n",
               (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters, module, function);
        fflush(stdout);
        ExitProcess(2);
    }

    printf("stub code=%08lx flags=%08lx count=2 module=authz.dll function=%s\n",
           (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags, function);
    fflush(stdout);
    ExitThread(0);
}

static DWORD WINAPI invoke_stub(void *parameter)
{
    stub_fn function = NULL;
    FARPROC proc = (FARPROC)parameter;
    memcpy(&function, &proc, sizeof(function));
    return function();
}

static int check_bool(HMODULE module, const char *name, DWORD expected_last_error)
{
    FARPROC proc = GetProcAddress(module, name);
    BOOL result = TRUE;
    DWORD last_error;

    if (!proc) return 0;
    SetLastError(5);
    if (!strcmp(name, "AuthzAccessCheck"))
    {
        access_check_fn function = NULL;
        void *reply = (void *)(ULONG_PTR)0x1234;
        void *result_handle = (void *)(ULONG_PTR)0x5678;
        memcpy(&function, &proc, sizeof(function));
        result = function(0, NULL, NULL, NULL, NULL, NULL, 0, reply, &result_handle);
        if (reply != (void *)(ULONG_PTR)0x1234 || result_handle != (void *)(ULONG_PTR)0x5678) return 0;
    }
    else if (!strcmp(name, "AuthzFreeContext"))
    {
        free_context_fn function = NULL;
        memcpy(&function, &proc, sizeof(function));
        result = function(NULL);
    }
    else if (!strcmp(name, "AuthzFreeResourceManager"))
    {
        free_resource_manager_fn function = NULL;
        memcpy(&function, &proc, sizeof(function));
        result = function(NULL);
    }
    else if (!strcmp(name, "AuthzInitializeContextFromSid") || !strcmp(name, "AuthzInitializeContextFromToken"))
    {
        initialize_context_fn function = NULL;
        HANDLE output = (HANDLE)(ULONG_PTR)0x1234;
        memcpy(&function, &proc, sizeof(function));
        result = function(0, NULL, NULL, NULL, (LUID){0, 0}, NULL, &output);
        if (output != (HANDLE)(ULONG_PTR)0x1234) return 0;
    }
    else if (!strcmp(name, "AuthzInitializeResourceManager"))
    {
        initialize_resource_manager_fn function = NULL;
        HANDLE output = (HANDLE)(ULONG_PTR)0x1234;
        memcpy(&function, &proc, sizeof(function));
        result = function(0, NULL, NULL, NULL, NULL, &output);
        if (output != (HANDLE)(ULONG_PTR)0x1234) return 0;
    }
    else
    {
        install_security_event_source_fn function = NULL;
        memcpy(&function, &proc, sizeof(function));
        result = function(0, NULL);
    }

    last_error = GetLastError();
    printf("call name=%s ret=%u last_error=%lu\n", name, (unsigned int)result, (unsigned long)last_error);
    return result == FALSE && last_error == (DWORD)expected_last_error;
}

int main(int argc, char **argv)
{
    HMODULE module = LoadLibraryA("authz.dll");
    size_t index;

    (void)argc;
    (void)argv;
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
        if (!by_name || !by_ordinal || by_name != by_ordinal) return 3;
    }

    if (!check_bool(module, "AuthzAccessCheck", 120) ||
        !check_bool(module, "AuthzFreeContext", 120) ||
        !check_bool(module, "AuthzFreeResourceManager", 120) ||
        !check_bool(module, "AuthzInitializeContextFromSid", 120) ||
        !check_bool(module, "AuthzInitializeContextFromToken", 120) ||
        !check_bool(module, "AuthzInitializeResourceManager", 120) ||
        !check_bool(module, "AuthzInstallSecurityEventSource", 120)) return 4;

    if (!AddVectoredExceptionHandler(1, capture_stub)) return 5;
    for (index = 0; index < sizeof(exports) / sizeof(exports[0]); ++index)
    {
        const struct export_row *row = &exports[index];
        FARPROC proc;
        HANDLE thread;
        DWORD exit_code;

        if (row->kind != EXPORT_STUB) continue;
        expected_stub = row->name;
        proc = GetProcAddress(module, row->name);
        if (!proc) return 6;
        thread = CreateThread(NULL, 0, invoke_stub, (void *)proc, 0, NULL);
        if (!thread) return 7;
        WaitForSingleObject(thread, INFINITE);
        if (!GetExitCodeThread(thread, &exit_code) || exit_code != 0) return 8;
        CloseHandle(thread);
    }

    FreeLibrary(module);
    return 0;
}
