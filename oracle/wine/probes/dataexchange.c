#include <windows.h>
#include <stdio.h>

typedef HRESULT (WINAPI *DllGetClassObjectFn)(REFCLSID clsid, REFIID iid, void **out);

int main(void)
{
    static const GUID null_guid = {0};
    HMODULE module = LoadLibraryW(L"dataexchange.dll");
    DllGetClassObjectFn get_class_object;
    HRESULT hr;

    if (!module)
    {
        fprintf(stderr, "LoadLibraryW(dataexchange.dll) failed: %lu\n", GetLastError());
        return 1;
    }

    get_class_object = (DllGetClassObjectFn)GetProcAddress(module, "DllGetClassObject");
    if (!get_class_object)
    {
        fprintf(stderr, "GetProcAddress(DllGetClassObject) failed: %lu\n", GetLastError());
        FreeLibrary(module);
        return 1;
    }

    hr = get_class_object(&null_guid, &null_guid, NULL);
    printf("class_object=0x%08lx\n", (unsigned long)hr);
    FreeLibrary(module);
    return 0;
}
