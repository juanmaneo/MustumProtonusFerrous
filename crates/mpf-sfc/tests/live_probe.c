#include <windows.h>
#include <stdio.h>
#include <stdlib.h>

static int check_export(unsigned long ordinal, const char *name, const char *target_symbol)
{
    HMODULE sfc = LoadLibraryA("sfc.dll");
    HMODULE sfc_os = LoadLibraryA("sfc_os.dll");
    FARPROC by_ordinal;
    FARPROC by_name = NULL;
    FARPROC target;

    if (!sfc || !sfc_os)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 2;
    }
    by_ordinal = GetProcAddress(sfc, (LPCSTR)(ULONG_PTR)ordinal);
    target = GetProcAddress(sfc_os, target_symbol);
    if (name[0] != '-') by_name = GetProcAddress(sfc, name);
    if (!by_ordinal || !target || by_ordinal != target ||
        (name[0] != '-' && (!by_name || by_name != by_ordinal)) ||
        (name[0] == '-' && GetProcAddress(sfc, target_symbol)))
    {
        printf("forward-mismatch=ordinal:%lu name:%s target:%s ordinal_ptr:%p named_ptr:%p target_ptr:%p\n",
               ordinal, name, target_symbol, (void *)by_ordinal, (void *)by_name, (void *)target);
        return 3;
    }
    printf("ordinal=%lu name=%s target=%s same=1\n", ordinal, name, target_symbol);
    return 0;
}

int main(int argc, char **argv)
{
    int index;
    if (argc < 4 || ((argc - 1) % 3) != 0) return 1;
    for (index = 1; index + 2 < argc; index += 3)
    {
        int result = check_export(strtoul(argv[index], NULL, 10), argv[index + 1], argv[index + 2]);
        if (result) return result;
    }
    return 0;
}
