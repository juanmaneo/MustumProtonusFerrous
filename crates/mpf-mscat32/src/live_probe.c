#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static LONG WINAPI record_unhandled_exception(EXCEPTION_POINTERS *exception_info)
{
    const EXCEPTION_RECORD *record = exception_info->ExceptionRecord;

    if (record->NumberParameters == 2)
    {
        const char *module = (const char *)record->ExceptionInformation[0];
        const char *function = (const char *)record->ExceptionInformation[1];

        printf("code=0x%08lx flags=0x%lx count=%lu module=%s function=%s\n",
               (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters, module, function);
    }
    else
    {
        printf("code=0x%08lx flags=0x%lx count=%lu\n",
               (unsigned long)record->ExceptionCode, (unsigned long)record->ExceptionFlags,
               (unsigned long)record->NumberParameters);
    }
    fflush(stdout);
    return EXCEPTION_EXECUTE_HANDLER;
}

int main(int argc, char **argv)
{
    HMODULE mscat32;
    HMODULE wintrust;
    int i;

    mscat32 = LoadLibraryA("mscat32.dll");
    if (!mscat32)
    {
        fprintf(stderr, "could not load mscat32.dll (error %lu)\n", GetLastError());
        return 2;
    }

    if (argc == 3 && !strcmp(argv[1], "--stub"))
    {
        union
        {
            FARPROC address;
            void (WINAPI *function)(ULONG_PTR, ULONG_PTR);
        } call;

        call.address = GetProcAddress(mscat32, argv[2]);
        if (!call.address)
        {
            fprintf(stderr, "missing stub export %s (error %lu)\n", argv[2], GetLastError());
            return 3;
        }
        SetUnhandledExceptionFilter(record_unhandled_exception);
        call.function(0, 0);
        fprintf(stderr, "stub %s returned without raising its exception\n", argv[2]);
        return 4;
    }

    if (argc < 4 || (argc - 1) % 3)
    {
        fprintf(stderr, "expected name/ordinal/target triplets\n");
        return 5;
    }

    wintrust = LoadLibraryA("wintrust.dll");
    if (!wintrust)
    {
        fprintf(stderr, "could not load wintrust.dll (error %lu)\n", GetLastError());
        return 6;
    }

    for (i = 1; i < argc; i += 3)
    {
        char *end;
        unsigned long ordinal = strtoul(argv[i + 1], &end, 10);
        FARPROC named = GetProcAddress(mscat32, argv[i]);
        FARPROC ordinal_export;

        if (*argv[i + 1] == '\0' || *end != '\0' || ordinal == 0 || ordinal > 65535)
        {
            fprintf(stderr, "invalid ordinal: %s\n", argv[i + 1]);
            return 7;
        }
        ordinal_export = GetProcAddress(mscat32, MAKEINTRESOURCEA((WORD)ordinal));
        if (!named || !ordinal_export)
        {
            fprintf(stderr, "missing mscat32 export %s ordinal %lu (error %lu)\n",
                    argv[i], ordinal, GetLastError());
            return 8;
        }

        if (*argv[i + 2])
        {
            FARPROC target = GetProcAddress(wintrust, argv[i + 2]);
            if (!target || named != target || ordinal_export != target)
            {
                fprintf(stderr, "%s ordinal %lu does not resolve to wintrust.%s\n",
                        argv[i], ordinal, argv[i + 2]);
                return 9;
            }
            printf("%s ordinal=%lu forward=wintrust.%s\n", argv[i], ordinal, argv[i + 2]);
        }
        else
        {
            printf("%s ordinal=%lu stub\n", argv[i], ordinal);
        }
    }

    FreeLibrary(wintrust);
    FreeLibrary(mscat32);
    return 0;
}
