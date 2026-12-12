#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static unsigned long expected_ordinal;

static LONG WINAPI capture_exception(EXCEPTION_POINTERS *info)
{
    EXCEPTION_RECORD *record = info->ExceptionRecord;
    const char *module = NULL;
    unsigned long long ordinal = 0;
    int valid = record->ExceptionCode == 0x80000100 &&
                record->ExceptionFlags == EXCEPTION_NONCONTINUABLE &&
                record->NumberParameters == 2;

    if (valid)
    {
        module = (const char *)record->ExceptionInformation[0];
        ordinal = (unsigned long long)record->ExceptionInformation[1];
        valid = module && !strcmp(module, "profapi.dll") && ordinal == expected_ordinal;
    }

    if (valid)
        printf("exception=0x%08lx flags=0x%08lx parameters=%lu module=%s ordinal=%llu\n",
               (unsigned long)record->ExceptionCode,
               (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters,
               module, ordinal);
    else
        printf("unexpected-exception=0x%08lx flags=0x%08lx parameters=%lu\n",
               (unsigned long)record->ExceptionCode,
               (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters);
    fflush(stdout);
    ExitProcess(valid ? 0 : 3);
    return EXCEPTION_EXECUTE_HANDLER;
}

static int run_all_ordinals(void)
{
    char executable[MAX_PATH];
    DWORD length = GetModuleFileNameA(NULL, executable, sizeof(executable));
    unsigned long ordinal;
    if (!length || length >= sizeof(executable)) return 7;

    for (ordinal = 101; ordinal <= 117; ++ordinal)
    {
        char command[MAX_PATH + 32];
        STARTUPINFOA startup;
        PROCESS_INFORMATION process;
        DWORD exit_code;
        ZeroMemory(&startup, sizeof(startup));
        startup.cb = sizeof(startup);
        snprintf(command, sizeof(command), "\"%s\" %lu", executable, ordinal);
        if (!CreateProcessA(NULL, command, NULL, NULL, TRUE, 0, NULL, NULL,
                            &startup, &process))
        {
            printf("child-start-failed=%lu error=%lu\n", ordinal,
                   (unsigned long)GetLastError());
            return 8;
        }
        WaitForSingleObject(process.hProcess, INFINITE);
        if (!GetExitCodeProcess(process.hProcess, &exit_code)) exit_code = 9;
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
        if (exit_code != 0)
        {
            printf("child-failed=%lu exit=%lu\n", ordinal, (unsigned long)exit_code);
            return 10;
        }
    }
    return 0;
}

int main(int argc, char **argv)
{
    HMODULE module;
    FARPROC function;
    if (argc == 1) return run_all_ordinals();
    if (argc != 2) return 2;
    expected_ordinal = strtoul(argv[1], NULL, 10);
    SetUnhandledExceptionFilter(capture_exception);
    module = LoadLibraryA("profapi.dll");
    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 4;
    }
    function = GetProcAddress(module, (LPCSTR)(ULONG_PTR)expected_ordinal);
    if (!function)
    {
        printf("ordinal-missing=%lu error=%lu\n", expected_ordinal,
               (unsigned long)GetLastError());
        return 5;
    }
    ((void (WINAPI *)(void))function)();
    printf("stub-returned=%lu\n", expected_ordinal);
    return 6;
}
