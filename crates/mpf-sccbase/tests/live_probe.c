#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static const char *expected_name;

static LONG WINAPI capture_stub(EXCEPTION_POINTERS *info)
{
    EXCEPTION_RECORD *record = info->ExceptionRecord;
    const char *module = NULL;
    const char *function = NULL;
    int valid = record->ExceptionCode == 0x80000100 &&
                record->ExceptionFlags == EXCEPTION_NONCONTINUABLE &&
                record->NumberParameters == 2;

    if (valid)
    {
        module = (const char *)record->ExceptionInformation[0];
        function = (const char *)record->ExceptionInformation[1];
        valid = module && function && !strcmp(module, "sccbase.dll") &&
                !strcmp(function, expected_name);
    }
    if (valid)
        printf("%s code=0x%08lx flags=0x%lx n=%lu module=[%s] function=[%s]\n",
               expected_name, (unsigned long)record->ExceptionCode,
               (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters, module, function);
    else
        printf("%s unexpected-exception=0x%08lx flags=0x%lx n=%lu\n",
               expected_name, (unsigned long)record->ExceptionCode,
               (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters);
    fflush(stdout);
    ExitProcess(valid ? 0 : 1);
    return EXCEPTION_EXECUTE_HANDLER;
}

static int run_entry(const char *name, unsigned long ordinal, const char *kind)
{
    HMODULE module = LoadLibraryA("sccbase.dll");
    FARPROC named;
    FARPROC by_ordinal;
    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 2;
    }
    named = GetProcAddress(module, name);
    by_ordinal = GetProcAddress(module, (LPCSTR)(ULONG_PTR)ordinal);
    if (!named || !by_ordinal || named != by_ordinal)
    {
        printf("export-mismatch=%s ordinal=%lu\n", name, ordinal);
        return 3;
    }
    if (!strcmp(kind, "private"))
    {
        printf("%s ordinal=%lu kind=private\n", name, ordinal);
        return 0;
    }
    expected_name = name;
    SetUnhandledExceptionFilter(capture_stub);
    ((void (WINAPI *)(void))named)();
    printf("stub-returned=%s\n", name);
    return 4;
}

static int run_all(int argc, char **argv)
{
    char executable[MAX_PATH];
    DWORD length = GetModuleFileNameA(NULL, executable, sizeof(executable));
    int index;
    if (!length || length >= sizeof(executable)) return 5;

    for (index = 1; index + 2 < argc; index += 3)
    {
        char command[MAX_PATH + 256];
        STARTUPINFOA startup;
        PROCESS_INFORMATION process;
        DWORD exit_code;
        ZeroMemory(&startup, sizeof(startup));
        startup.cb = sizeof(startup);
        snprintf(command, sizeof(command), "\"%s\" --child \"%s\" %s %s",
                 executable, argv[index], argv[index + 1], argv[index + 2]);
        if (!CreateProcessA(NULL, command, NULL, NULL, TRUE, 0, NULL, NULL,
                            &startup, &process))
        {
            printf("child-start-failed=%s error=%lu\n", argv[index],
                   (unsigned long)GetLastError());
            return 6;
        }
        WaitForSingleObject(process.hProcess, INFINITE);
        if (!GetExitCodeProcess(process.hProcess, &exit_code)) exit_code = 7;
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
        if (exit_code != 0)
        {
            printf("child-failed=%s exit=%lu\n", argv[index], (unsigned long)exit_code);
            return 8;
        }
    }
    return 0;
}

int main(int argc, char **argv)
{
    if (argc == 5 && !strcmp(argv[1], "--child"))
        return run_entry(argv[2], strtoul(argv[3], NULL, 10), argv[4]);
    if (argc < 4 || (argc - 1) % 3 != 0) return 1;
    return run_all(argc, argv);
}
