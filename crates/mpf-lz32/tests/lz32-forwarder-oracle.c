#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv)
{
    HMODULE lz32;
    HMODULE kernel32;
    int i;

    if (argc < 3 || argc % 2 != 1)
    {
        fprintf(stderr, "expected name/ordinal argument pairs\n");
        return 2;
    }

    lz32 = LoadLibraryA("lz32.dll");
    kernel32 = GetModuleHandleA("kernel32.dll");
    if (!lz32 || !kernel32)
    {
        fprintf(stderr, "could not load lz32.dll or find kernel32.dll (error %lu)\n",
                GetLastError());
        return 3;
    }

    for (i = 1; i < argc; i += 2)
    {
        char *end;
        unsigned long ordinal = strtoul(argv[i + 1], &end, 10);
        FARPROC named;
        FARPROC ordinal_export;
        FARPROC target;

        if (*argv[i + 1] == '\0' || *end != '\0' || ordinal == 0 || ordinal > 65535)
        {
            fprintf(stderr, "invalid ordinal: %s\n", argv[i + 1]);
            return 4;
        }

        named = GetProcAddress(lz32, argv[i]);
        ordinal_export = GetProcAddress(lz32, MAKEINTRESOURCEA((WORD)ordinal));
        target = GetProcAddress(kernel32, argv[i]);
        if (!named || !ordinal_export || !target || named != target || ordinal_export != target)
        {
            fprintf(stderr, "%s ordinal %lu does not resolve to kernel32.%s\n",
                    argv[i], ordinal, argv[i]);
            return 5;
        }
        printf("%s ordinal=%lu named=kernel32 ordinal=kernel32\n", argv[i], ordinal);
    }

    FreeLibrary(lz32);
    return 0;
}
