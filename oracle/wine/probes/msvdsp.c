#include <windows.h>
#include <stdio.h>

typedef HRESULT (WINAPI *dll_get_class_object_fn)(REFCLSID, REFIID, void **);
typedef HRESULT (WINAPI *dll_can_unload_now_fn)(void);

int main(void)
{
    HMODULE module = LoadLibraryW(L"msvdsp.dll");
    dll_get_class_object_fn get_class_object;
    dll_can_unload_now_fn can_unload_now;
    GUID clsid = {0x01f36ce2, 0x0907, 0x4d8b, {0x97, 0x9d, 0xf1, 0x51, 0xbe, 0x91, 0xc8, 0x83}};
    GUID riid = {0x798059f0, 0x89ca, 0x4160, {0xb3, 0x25, 0xae, 0xb4, 0x8e, 0xfe, 0x4f, 0x9a}};
    void *out = (void *)1;
    HRESULT hr;

    if (!module) return 1;
    get_class_object = (dll_get_class_object_fn)GetProcAddress(module, "DllGetClassObject");
    can_unload_now = (dll_can_unload_now_fn)GetProcAddress(module, "DllCanUnloadNow");
    if (!get_class_object || !can_unload_now) return 2;

    hr = get_class_object(&clsid, &riid, &out);
    printf("class_object=0x%08lx\n", (unsigned long)(DWORD)hr);
    hr = can_unload_now();
    printf("can_unload=0x%08lx\n", (unsigned long)(DWORD)hr);

    FreeLibrary(module);
    return 0;
}
