#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

static int check_export(const char *name, unsigned long ordinal)
{
    HMODULE security = LoadLibraryA("security.dll");
    HMODULE secur32 = LoadLibraryA("secur32.dll");
    FARPROC by_name;
    FARPROC by_ordinal;
    FARPROC target;

    if (!security || !secur32)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 2;
    }
    by_name = GetProcAddress(security, name);
    by_ordinal = GetProcAddress(security, (LPCSTR)(ULONG_PTR)ordinal);
    target = GetProcAddress(secur32, name);
    if (!by_name || !by_ordinal || !target || by_name != by_ordinal || by_name != target)
    {
        printf("forward-mismatch=%s ordinal=%lu named=%p ordinal_ptr=%p target=%p\n",
               name, ordinal, (void *)by_name, (void *)by_ordinal, (void *)target);
        return 3;
    }
    printf("export=%s ordinal=%lu forwards-to-secur32=1\n", name, ordinal);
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
