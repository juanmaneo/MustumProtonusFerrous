#include <windows.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static const char *expected_name;
static unsigned long expected_ordinal;

static LONG WINAPI capture_exception(EXCEPTION_POINTERS *info)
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
        valid = module && function && !strcmp(module, "hrtfapo.dll") &&
                !strcmp(function, expected_name);
    }

    if (valid)
        printf("%s ordinal=%lu code=0x%08lx flags=0x%lx n=%lu module=[%s] function=[%s]\n",
               expected_name, expected_ordinal,
               (unsigned long)record->ExceptionCode,
               (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters, module, function);
    else
        printf("%s unexpected-exception=0x%08lx flags=0x%lx n=%lu\n",
               expected_name ? expected_name : "?",
               (unsigned long)record->ExceptionCode,
               (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters);
    fflush(stdout);
    ExitProcess(valid ? 0 : 3);
    return EXCEPTION_EXECUTE_HANDLER;
}

static int call_stub(const char *name, unsigned long ordinal)
{
    HMODULE module = LoadLibraryA("hrtfapo.dll");
    FARPROC named;
    FARPROC by_ordinal;
    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 4;
    }
    named = GetProcAddress(module, name);
    by_ordinal = GetProcAddress(module, (LPCSTR)(ULONG_PTR)ordinal);
    if (!named || !by_ordinal || named != by_ordinal)
    {
        printf("export-mismatch=%s ordinal=%lu\n", name, ordinal);
        return 5;
    }
    expected_name = name;
    expected_ordinal = ordinal;
    SetUnhandledExceptionFilter(capture_exception);
    ((void (WINAPI *)(void))named)();
    printf("stub-returned=%s\n", name);
    return 6;
}

static int check_create_hrtf_apo(void)
{
    HMODULE module = LoadLibraryA("hrtfapo.dll");
    FARPROC named;
    FARPROC by_ordinal;
    HRESULT (WINAPI *function)(const void *, void **);
    unsigned char init = 0xff;
    void *slot = (void *)(ULONG_PTR)0xdead;
    const void *init_values[] = { NULL, &init, (const void *)(ULONG_PTR)UINTPTR_MAX };
    void **output_values[] = { NULL, &slot, (void **)(ULONG_PTR)UINTPTR_MAX };
    unsigned int index;

    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 7;
    }
    named = GetProcAddress(module, "CreateHrtfApo");
    by_ordinal = GetProcAddress(module, (LPCSTR)(ULONG_PTR)1);
    if (!named || !by_ordinal || named != by_ordinal)
    {
        printf("export-mismatch=CreateHrtfApo ordinal=1\n");
        return 8;
    }
    function = (HRESULT (WINAPI *)(const void *, void **))named;
    for (index = 0; index < 3; ++index)
    {
        void *before = slot;
        HRESULT result = function(init_values[index], output_values[index]);
        if (result != E_NOTIMPL || slot != before)
        {
            printf("unexpected-result=CreateHrtfApo index=%u value=0x%08lx\n",
                   index, (unsigned long)result);
            return 9;
        }
    }
    printf("CreateHrtfApo ordinal=1 calls=3 result=0x%08lx\n", (unsigned long)E_NOTIMPL);
    fflush(stdout);
    FreeLibrary(module);
    return 0;
}

static int run_all(int argc, char **argv)
{
    char executable[MAX_PATH];
    DWORD length = GetModuleFileNameA(NULL, executable, sizeof(executable));
    int index;
    int result;

    if (!length || length >= sizeof(executable)) return 10;
    result = check_create_hrtf_apo();
    if (result) return result;

    for (index = 1; index + 1 < argc; index += 2)
    {
        char command[MAX_PATH + 256];
        STARTUPINFOA startup;
        PROCESS_INFORMATION process;
        DWORD exit_code;
        ZeroMemory(&startup, sizeof(startup));
        startup.cb = sizeof(startup);
        snprintf(command, sizeof(command), "\"%s\" --child \"%s\" %s",
                 executable, argv[index], argv[index + 1]);
        if (!CreateProcessA(NULL, command, NULL, NULL, TRUE, 0, NULL, NULL,
                            &startup, &process))
        {
            printf("child-start-failed=%s error=%lu\n", argv[index],
                   (unsigned long)GetLastError());
            return 11;
        }
        WaitForSingleObject(process.hProcess, INFINITE);
        if (!GetExitCodeProcess(process.hProcess, &exit_code)) exit_code = 12;
        CloseHandle(process.hThread);
        CloseHandle(process.hProcess);
        if (exit_code != 0)
        {
            printf("child-failed=%s exit=%lu\n", argv[index],
                   (unsigned long)exit_code);
            return 13;
        }
    }
    return 0;
}

int main(int argc, char **argv)
{
    if (argc == 4 && !strcmp(argv[1], "--child"))
        return call_stub(argv[2], strtoul(argv[3], NULL, 10));
    if (argc < 3 || (argc % 2) == 0) return 2;
    return run_all(argc, argv);
}
