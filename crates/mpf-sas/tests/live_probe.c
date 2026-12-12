#include <windows.h>
#include <stdio.h>
#include <string.h>

static LONG WINAPI capture_stub(EXCEPTION_POINTERS *info)
{
    EXCEPTION_RECORD *record = info->ExceptionRecord;
    int valid = record->ExceptionCode == 0x80000100 &&
                record->ExceptionFlags == EXCEPTION_NONCONTINUABLE &&
                record->NumberParameters == 2 &&
                !strcmp((const char *)record->ExceptionInformation[0], "sas.dll") &&
                !strcmp((const char *)record->ExceptionInformation[1], "SendSAS");

    if (valid)
        printf("SendSAS ordinal=1 code=0x%08lx flags=0x%lx n=%lu module=[%s] function=[%s]\n",
               (unsigned long)record->ExceptionCode,
               (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters,
               (const char *)record->ExceptionInformation[0],
               (const char *)record->ExceptionInformation[1]);
    else
        printf("unexpected-exception=0x%08lx flags=0x%lx n=%lu\n",
               (unsigned long)record->ExceptionCode,
               (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters);
    fflush(stdout);
    ExitProcess(valid ? 0 : 1);
    return EXCEPTION_EXECUTE_HANDLER;
}

int main(void)
{
    HMODULE module = LoadLibraryA("sas.dll");
    FARPROC named;
    FARPROC ordinal;
    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 2;
    }
    named = GetProcAddress(module, "SendSAS");
    ordinal = GetProcAddress(module, (LPCSTR)(ULONG_PTR)1);
    if (!named || !ordinal || named != ordinal)
    {
        printf("export-mismatch\n");
        return 3;
    }
    SetUnhandledExceptionFilter(capture_stub);
    ((void (WINAPI *)(void))named)();
    printf("stub-returned\n");
    return 4;
}
