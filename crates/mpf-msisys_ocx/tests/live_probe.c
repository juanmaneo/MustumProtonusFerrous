#include <windows.h>
#include <objbase.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef HRESULT (WINAPI *dll_get_class_object_fn)(REFCLSID, REFIID, LPVOID *);

static int check_class_object(FARPROC address)
{
    static const GUID clsid = {0x12345678, 0x1234, 0x5678, {1, 2, 3, 4, 5, 6, 7, 8}};
    static const GUID iid = {0x87654321, 0x4321, 0x8765, {8, 7, 6, 5, 4, 3, 2, 1}};
    static const GUID zero = {0};
    const GUID *class_values[] = {NULL, &clsid, &zero};
    const GUID *interface_values[] = {NULL, &iid, &zero};
    void **output_values[] = {NULL, NULL};
    HRESULT (WINAPI *function)(REFCLSID, REFIID, LPVOID *) =
        (dll_get_class_object_fn)address;
    void *slot = (void *)(ULONG_PTR)0xdeadbeef;
    unsigned int calls = 0;
    unsigned int class_index, interface_index, output_index;

    output_values[1] = &slot;
    for (class_index = 0; class_index < 3; ++class_index)
    {
        for (interface_index = 0; interface_index < 3; ++interface_index)
        {
            for (output_index = 0; output_index < 2; ++output_index)
            {
                void *before = slot;
                HRESULT result = function(class_values[class_index],
                                          interface_values[interface_index],
                                          output_values[output_index]);
                if (result != CLASS_E_CLASSNOTAVAILABLE || slot != before)
                {
                    printf("class-object-mismatch row=%u hr=0x%08lx slot=%p\n",
                           calls, (unsigned long)result, slot);
                    return 1;
                }
                ++calls;
            }
        }
    }
    printf("DllGetClassObject calls=%u result=0x%08lx slot_preserved=1\n",
           calls, (unsigned long)CLASS_E_CLASSNOTAVAILABLE);
    return 0;
}

int main(int argc, char **argv)
{
    HMODULE module;
    int index;

    if (argc < 3 || (argc % 2) == 0) return 2;
    module = LoadLibraryA("msisys.ocx");
    if (!module)
    {
        printf("load-failed=%lu\n", (unsigned long)GetLastError());
        return 3;
    }
    for (index = 1; index + 1 < argc; index += 2)
    {
        FARPROC named = GetProcAddress(module, argv[index]);
        FARPROC ordinal = GetProcAddress(module, (LPCSTR)(ULONG_PTR)strtoul(argv[index + 1], NULL, 10));
        if (!named || !ordinal || named != ordinal)
        {
            printf("export-mismatch=%s ordinal=%s\n", argv[index], argv[index + 1]);
            return 4;
        }
        if (!strcmp(argv[index], "DllGetClassObject") && check_class_object(named)) return 5;
        if (!strcmp(argv[index], "DllCanUnloadNow"))
            printf("DllCanUnloadNow result=0x%08lx\n",
                   (unsigned long)((HRESULT (WINAPI *)(void))named)());
        if (!strcmp(argv[index], "DllRegisterServer"))
            printf("DllRegisterServer result=0x%08lx\n",
                   (unsigned long)((HRESULT (WINAPI *)(void))named)());
        if (!strcmp(argv[index], "DllUnregisterServer"))
            printf("DllUnregisterServer result=0x%08lx\n",
                   (unsigned long)((HRESULT (WINAPI *)(void))named)());
        printf("export %s ordinal=%s resolved=1\n", argv[index], argv[index + 1]);
    }
    FreeLibrary(module);
    return 0;
}
