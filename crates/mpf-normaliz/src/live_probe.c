#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv)
{
    HMODULE normaliz;
    HMODULE kernel32;
    int i;

    if (argc < 4 || (argc - 1) % 3)
    {
        fprintf(stderr, "expected name/ordinal/target triplets\n");
        return 2;
    }

    normaliz = LoadLibraryA("normaliz.dll");
    if (!normaliz)
    {
        fprintf(stderr, "could not load normaliz.dll (error %lu)\n", GetLastError());
        return 3;
    }
    kernel32 = LoadLibraryA("kernel32.dll");
    if (!kernel32)
    {
        fprintf(stderr, "could not load kernel32.dll (error %lu)\n", GetLastError());
        return 4;
    }

    for (i = 1; i < argc; i += 3)
    {
        char *end;
        unsigned long ordinal = strtoul(argv[i + 1], &end, 10);
        FARPROC named = GetProcAddress(normaliz, argv[i]);
        FARPROC ordinal_export;
        FARPROC target = GetProcAddress(kernel32, argv[i + 2]);

        if (*argv[i + 1] == '\0' || *end != '\0' || ordinal == 0 || ordinal > 65535)
        {
            fprintf(stderr, "invalid ordinal: %s\n", argv[i + 1]);
            return 5;
        }
        ordinal_export = GetProcAddress(normaliz, MAKEINTRESOURCEA((WORD)ordinal));
        if (!named || !ordinal_export || !target || named != target || ordinal_export != target)
        {
            fprintf(stderr, "%s ordinal %lu does not resolve to kernel32.%s\n",
                    argv[i], ordinal, argv[i + 2]);
            return 6;
        }
        printf("%s ordinal=%lu forward=kernel32.%s\n", argv[i], ordinal, argv[i + 2]);
    }

    FreeLibrary(kernel32);
    FreeLibrary(normaliz);
    return 0;
}
