#define COBJMACROS
#include <windows.h>
#include <objbase.h>
#include <stdio.h>

/* Only class-factory operations are used; no audio object or device is created. */
typedef HRESULT (WINAPI *dll_get_class_object_fn)(REFCLSID, REFIID, LPVOID *);

int main(void)
{
    static const CLSID clsid_directsound = {
        0x47d4d946, 0x62e8, 0x11cf, {0x93, 0xbc, 0x44, 0x45, 0x53, 0x54, 0x00, 0x00}
    };
    static const IID iid_class_factory = {
        1, 0, 0, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}
    };
    static const IID iid_unknown = {
        0, 0, 0, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}
    };
    static const IID iid_unsupported = {0xdeadbeef, 0, 0, {0}};
    union {
        FARPROC proc;
        dll_get_class_object_fn fn;
    } entry;
    HMODULE dsound;
    IClassFactory *factory;
    IUnknown *unknown;
    LPVOID ppv;
    HRESULT hr;

    dsound = LoadLibraryW(L"dsound.dll");
    if (!dsound) return 1;
    entry.proc = GetProcAddress(dsound, "DllGetClassObject");
    if (!entry.proc) {
        FreeLibrary(dsound);
        return 1;
    }

    factory = NULL;
    hr = entry.fn(&clsid_directsound, &iid_class_factory, (LPVOID *)&factory);
    if (FAILED(hr) || !factory) {
        FreeLibrary(dsound);
        return 1;
    }

    unknown = NULL;
    hr = IClassFactory_QueryInterface(factory, &iid_unknown, (LPVOID *)&unknown);
    printf("query_iunknown=0x%08lx,same=%d\n", (unsigned long)hr,
           (LPVOID)unknown == (LPVOID)factory);

    ppv = (LPVOID)1;
    hr = IClassFactory_QueryInterface(factory, &iid_unsupported, &ppv);
    printf("query_unsupported=0x%08lx,ppv_null=%d\n", (unsigned long)hr, ppv == NULL);

    hr = IClassFactory_QueryInterface(factory, &iid_unsupported, NULL);
    printf("query_null_out=0x%08lx\n", (unsigned long)hr);

    if (unknown) IUnknown_Release(unknown);
    IClassFactory_Release(factory);
    FreeLibrary(dsound);
    return 0;
}
