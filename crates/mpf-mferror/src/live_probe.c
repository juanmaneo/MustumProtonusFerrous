#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

int main(int argc, char **argv)
{
    HMODULE module;
    int i;

    if (argc < 2)
    {
        fprintf(stderr, "expected at least one HRESULT argument\n");
        return 2;
    }

    module = LoadLibraryA("mferror.dll");
    if (!module)
    {
        fprintf(stderr, "could not load mferror.dll (error %lu)\n", GetLastError());
        return 3;
    }

    for (i = 1; i < argc; ++i)
    {
        char *end;
        unsigned long hresult = strtoul(argv[i], &end, 16);
        WCHAR *message = NULL;
        DWORD length;
        DWORD j;

        if (*argv[i] == '\0' || *end != '\0')
        {
            fprintf(stderr, "invalid HRESULT: %s\n", argv[i]);
            return 4;
        }

        length = FormatMessageW(FORMAT_MESSAGE_FROM_HMODULE | FORMAT_MESSAGE_ALLOCATE_BUFFER |
                                    FORMAT_MESSAGE_IGNORE_INSERTS,
                                (LPCVOID)module, hresult, 0, (LPWSTR)&message, 0, NULL);
        if (!length)
        {
            fprintf(stderr, "FormatMessageW failed for %08lx (error %lu)\n", hresult, GetLastError());
            return 5;
        }

        printf("%08lx:", hresult);
        for (j = 0; j < length; ++j)
            printf("%04x", (unsigned int)message[j]);
        putchar('\n');
        LocalFree(message);
    }

    FreeLibrary(module);
    return 0;
}
