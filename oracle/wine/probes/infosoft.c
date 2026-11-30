#define COBJMACROS

#include <windows.h>
#include <indexsrv.h>
#include <stdio.h>

static const CLSID CLSID_wb_Neutral =
    {0x369647e0, 0x17b0, 0x11ce, {0x99, 0x50, 0x00, 0xaa, 0x00, 0x4b, 0xbb, 0x1f}};
static const IID IID_WordBreaker =
    {0xd53552c8, 0x77e3, 0x101a, {0xb5, 0x52, 0x08, 0x00, 0x2b, 0x33, 0xb0, 0xe6}};

typedef HRESULT (WINAPI *PFN_DLL_GET_CLASS_OBJECT)(REFCLSID, REFIID, LPVOID *);

int main(void)
{
    HMODULE module = NULL;
    PFN_DLL_GET_CLASS_OBJECT get_class_object;
    IClassFactory *factory = NULL;
    IWordBreaker *breaker = NULL;
    BOOL license_required = TRUE;
    HRESULT hr;
    int result = 1;

    module = LoadLibraryA("infosoft.dll");
    if (!module)
        goto done;

    get_class_object = (PFN_DLL_GET_CLASS_OBJECT)GetProcAddress(module, "DllGetClassObject");
    if (!get_class_object)
        goto done;

    hr = get_class_object(&CLSID_wb_Neutral, &IID_IClassFactory, (LPVOID *)&factory);
    if (FAILED(hr))
        goto done;

    hr = IClassFactory_CreateInstance(factory, NULL, &IID_WordBreaker, (LPVOID *)&breaker);
    if (FAILED(hr))
        goto done;

    hr = IWordBreaker_Init(breaker, TRUE, 16, &license_required);
    if (FAILED(hr))
        goto done;

    printf("license_required=%d\n", license_required ? 1 : 0);
    result = 0;

done:
    if (breaker)
        IWordBreaker_Release(breaker);
    if (factory)
        IClassFactory_Release(factory);
    if (module)
        FreeLibrary(module);
    return result;
}
