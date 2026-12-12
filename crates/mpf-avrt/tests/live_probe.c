#include <windows.h>
#include <stdio.h>
#include <string.h>
#include "exports_generated.h"

#define EXCEPTION_WINE_STUB 0x80000100u
#define EXPORT_STUB 1

typedef HANDLE (WINAPI *set_thread_a_fn)(LPCSTR, DWORD *);
typedef HANDLE (WINAPI *set_thread_w_fn)(LPCWSTR, DWORD *);
typedef HANDLE (WINAPI *set_max_a_fn)(LPCSTR, LPCSTR, DWORD *);
typedef HANDLE (WINAPI *set_max_w_fn)(LPCWSTR, LPCWSTR, DWORD *);
typedef BOOL (WINAPI *query_fn)(HANDLE, ULONG *);
typedef BOOL (WINAPI *handle_bool_fn)(HANDLE);
typedef BOOL (WINAPI *priority_fn)(HANDLE, int);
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
        strcmp(module, "avrt.dll") || strcmp(function, expected_stub))
    {
        printf("stub-mismatch code=%08lx flags=%08lx count=%lu module=%s function=%s\n",
               (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters, module, function);
        fflush(stdout);
        ExitProcess(2);
    }

    printf("stub code=%08lx flags=%08lx count=2 module=avrt.dll function=%s\n",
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

static int call_characteristics(HMODULE module, const char *name, int variant,
                                const void *task1, const void *task2, int has_index,
                                DWORD expected_error, DWORD expected_handle)
{
    FARPROC proc = GetProcAddress(module, name);
    DWORD index = 0xaabbccdd;
    HANDLE result = NULL;
    DWORD last_error;

    if (!proc) return 0;
    SetLastError(5);
    if (variant == 1)
    {
        set_thread_a_fn function = NULL;
        memcpy(&function, &proc, sizeof(function));
        result = function((LPCSTR)task1, has_index ? &index : NULL);
    }
    else if (variant == 2)
    {
        set_thread_w_fn function = NULL;
        memcpy(&function, &proc, sizeof(function));
        result = function((LPCWSTR)task1, has_index ? &index : NULL);
    }
    else if (variant == 3)
    {
        set_max_a_fn function = NULL;
        memcpy(&function, &proc, sizeof(function));
        result = function((LPCSTR)task1, (LPCSTR)task2, has_index ? &index : NULL);
    }
    else
    {
        set_max_w_fn function = NULL;
        memcpy(&function, &proc, sizeof(function));
        result = function((LPCWSTR)task1, (LPCWSTR)task2, has_index ? &index : NULL);
    }

    last_error = GetLastError();
    printf("call name=%s ret=%08lx last_error=%lu index=%08lx\n", name,
           (unsigned long)(ULONG_PTR)result, (unsigned long)last_error, (unsigned long)index);
    return (DWORD)(ULONG_PTR)result == expected_handle && last_error == expected_error &&
           index == 0xaabbccdd;
}

int main(void)
{
    HMODULE module = LoadLibraryA("avrt.dll");
    size_t index;
    static const char task_a[] = "task";
    static const WCHAR task_w[] = L"task";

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

    if (!call_characteristics(module, "AvSetMmThreadCharacteristicsW", 2, NULL, NULL, 1, 1550, 0) ||
        !call_characteristics(module, "AvSetMmThreadCharacteristicsW", 2, task_w, NULL, 0, 6, 0) ||
        !call_characteristics(module, "AvSetMmThreadCharacteristicsW", 2, task_w, NULL, 1, 5, 0x12345678) ||
        !call_characteristics(module, "AvSetMmThreadCharacteristicsA", 1, NULL, NULL, 1, 1550, 0) ||
        !call_characteristics(module, "AvSetMmThreadCharacteristicsA", 1, task_a, NULL, 0, 6, 0) ||
        !call_characteristics(module, "AvSetMmThreadCharacteristicsA", 1, task_a, NULL, 1, 5, 0x12345678) ||
        !call_characteristics(module, "AvSetMmMaxThreadCharacteristicsW", 4, NULL, NULL, 1, 1550, 0) ||
        !call_characteristics(module, "AvSetMmMaxThreadCharacteristicsW", 4, task_w, task_w, 1, 1550, 0) ||
        !call_characteristics(module, "AvSetMmMaxThreadCharacteristicsW", 4, task_w, NULL, 0, 6, 0) ||
        !call_characteristics(module, "AvSetMmMaxThreadCharacteristicsW", 4, task_w, NULL, 1, 5, 0x12345678) ||
        !call_characteristics(module, "AvSetMmMaxThreadCharacteristicsA", 3, NULL, NULL, 1, 1550, 0) ||
        !call_characteristics(module, "AvSetMmMaxThreadCharacteristicsA", 3, task_a, task_a, 1, 1550, 0) ||
        !call_characteristics(module, "AvSetMmMaxThreadCharacteristicsA", 3, task_a, NULL, 0, 6, 0) ||
        !call_characteristics(module, "AvSetMmMaxThreadCharacteristicsA", 3, task_a, NULL, 1, 5, 0x12345678)) return 4;

    {
        FARPROC proc = GetProcAddress(module, "AvQuerySystemResponsiveness");
        query_fn function = NULL;
        ULONG value = 0xdeadbeef;
        BOOL result;
        DWORD last_error;
        if (!proc) return 5;
        memcpy(&function, &proc, sizeof(function));
        SetLastError(5);
        result = function((HANDLE)(ULONG_PTR)0x12345678, &value);
        last_error = GetLastError();
        printf("query ret=%u last_error=%lu value=%08lx\n", (unsigned int)result,
               (unsigned long)last_error, (unsigned long)value);
        if (result || last_error != 5 || value != 0xdeadbeef) return 6;
    }

    {
        FARPROC proc = GetProcAddress(module, "AvRevertMmThreadCharacteristics");
        handle_bool_fn function = NULL;
        BOOL result;
        DWORD last_error;
        if (!proc) return 7;
        memcpy(&function, &proc, sizeof(function));
        SetLastError(5);
        result = function((HANDLE)(ULONG_PTR)0x12345678);
        last_error = GetLastError();
        printf("revert ret=%u last_error=%lu\n", (unsigned int)result, (unsigned long)last_error);
        if (!result || last_error != 5) return 8;
    }

    {
        FARPROC proc = GetProcAddress(module, "AvSetMmThreadPriority");
        priority_fn function = NULL;
        BOOL result;
        DWORD last_error;
        if (!proc) return 9;
        memcpy(&function, &proc, sizeof(function));
        SetLastError(5);
        result = function((HANDLE)(ULONG_PTR)0x12345678, -2);
        last_error = GetLastError();
        printf("priority ret=%u last_error=%lu\n", (unsigned int)result, (unsigned long)last_error);
        if (!result || last_error != 5) return 10;
    }

    if (!AddVectoredExceptionHandler(1, capture_stub)) return 11;
    for (index = 0; index < sizeof(exports) / sizeof(exports[0]); ++index)
    {
        const struct export_row *row = &exports[index];
        FARPROC proc;
        HANDLE thread;
        DWORD exit_code;

        if (row->kind != EXPORT_STUB) continue;
        expected_stub = row->name;
        proc = GetProcAddress(module, row->name);
        if (!proc) return 12;
        thread = CreateThread(NULL, 0, invoke_stub, (void *)proc, 0, NULL);
        if (!thread) return 13;
        WaitForSingleObject(thread, INFINITE);
        if (!GetExitCodeThread(thread, &exit_code) || exit_code != 0) return 14;
        CloseHandle(thread);
    }

    FreeLibrary(module);
    return 0;
}
