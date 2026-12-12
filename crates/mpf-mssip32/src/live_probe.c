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
    HMODULE mssip32 = LoadLibraryA("mssip32.dll");

    if (!mssip32)
    {
        fprintf(stderr, "could not load mssip32.dll (error %lu)\n", GetLastError());
        return 2;
    }

    if (argc == 3 && !strcmp(argv[1], "--call"))
    {
        union
        {
            FARPROC address;
            HRESULT (WINAPI *function)(void);
        } call;

        call.address = GetProcAddress(mssip32, argv[2]);
        if (!call.address)
        {
            fprintf(stderr, "missing mssip32 export %s (error %lu)\n", argv[2], GetLastError());
            return 3;
        }
        SetUnhandledExceptionFilter(record_unhandled_exception);
        printf("returned=0x%08lx\n", (unsigned long)call.function());
        return 0;
    }

    if (argc < 4 || (argc - 1) % 3)
    {
        fprintf(stderr, "expected name/ordinal/kind triplets\n");
        return 4;
    }

    for (int i = 1; i < argc; i += 3)
    {
        char *end;
        unsigned long ordinal = strtoul(argv[i + 1], &end, 10);
        FARPROC named = GetProcAddress(mssip32, argv[i]);
        FARPROC ordinal_export;

        if (*argv[i + 1] == '\0' || *end != '\0' || ordinal == 0 || ordinal > 65535)
        {
            fprintf(stderr, "invalid ordinal: %s\n", argv[i + 1]);
            return 5;
        }
        ordinal_export = GetProcAddress(mssip32, MAKEINTRESOURCEA((WORD)ordinal));
        if (!named || !ordinal_export || named != ordinal_export)
        {
            fprintf(stderr, "missing mssip32 export %s ordinal %lu (error %lu)\n",
                    argv[i], ordinal, GetLastError());
            return 6;
        }
        printf("%s ordinal=%lu kind=%s\n", argv[i], ordinal, argv[i + 2]);
    }

    FreeLibrary(mssip32);
    return 0;
}
