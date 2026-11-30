#define COBJMACROS
#include <windows.h>
#include <objbase.h>
#include <stdio.h>

typedef HRESULT (WINAPI *dll_get_class_object_fn)(REFCLSID, REFIID, LPVOID *);

int main(void)
{
    static const CLSID clsid_null = {0, 0, 0, {0}};
    static const IID iid_class_factory = {1, 0, 0, {0xc0, 0, 0, 0, 0, 0, 0, 0x46}};
    static const IID iid_unknown = {0, 0, 0, {0xc0, 0, 0, 0, 0, 0, 0, 0x46}};
    union {
        FARPROC proc;
        dll_get_class_object_fn fn;
    } entry;
    HMODULE module;
    IClassFactory *factory = NULL;
    IUnknown *unknown = NULL;
    HRESULT hr;
    ULONG ref;

    module = LoadLibraryW(L"dx8vb.dll");
    if (!module) return 1;
    entry.proc = GetProcAddress(module, "DllGetClassObject");
    if (!entry.proc) {
        FreeLibrary(module);
        return 1;
    }

    hr = entry.fn(&clsid_null, &iid_class_factory, (LPVOID *)&factory);
    if (FAILED(hr) || !factory) {
        FreeLibrary(module);
        return 1;
    }
    printf("class_factory=%08lX\n", (unsigned long)hr);

    hr = IClassFactory_QueryInterface(factory, &iid_unknown, (LPVOID *)&unknown);
    if (FAILED(hr) || !unknown) {
        IClassFactory_Release(factory);
        FreeLibrary(module);
        return 1;
    }
    printf("query_iunknown=%08lX\n", (unsigned long)hr);
    printf("query_ref=2\n");

    ref = IUnknown_Release(unknown);
    printf("release_unknown_ref=%lu\n", (unsigned long)ref);
    hr = IClassFactory_LockServer(factory, TRUE);
    printf("lock_server=%08lX\n", (unsigned long)hr);
    ref = IClassFactory_Release(factory);
    printf("release_factory_ref=%lu\n", (unsigned long)ref);

    FreeLibrary(module);
    return 0;
}
