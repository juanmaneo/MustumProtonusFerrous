#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

static int check_export(const char *name, unsigned long ordinal)
{
    HMODULE shfolder = LoadLibraryA("shfolder.dll");
    HMODULE shell32 = LoadLibraryA("shell32.dll");
    FARPROC named;
    FARPROC by_ordinal;
    FARPROC target;

    if (!shfolder || !shell32)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 2;
    }
    named = GetProcAddress(shfolder, name);
    by_ordinal = GetProcAddress(shfolder, (LPCSTR)(ULONG_PTR)ordinal);
    target = GetProcAddress(shell32, name);
    if (!named || !by_ordinal || !target || named != by_ordinal || named != target)
    {
        printf("forward-mismatch=%s ordinal=%lu named=%p ordinal_ptr=%p target=%p\n",
               name, ordinal, (void *)named, (void *)by_ordinal, (void *)target);
        return 3;
    }
    printf("%s ordinal=%lu forwards-to-shell32=1\n", name, ordinal);
    return 0;
}

int main(int argc, char **argv)
{
    int index;
    if (argc < 3 || (argc % 2) == 0) return 1;
    for (index = 1; index + 1 < argc; index += 2)
    {
        int result = check_export(argv[index], strtoul(argv[index + 1], NULL, 10));
        if (result) return result;
    }
    return 0;
}
