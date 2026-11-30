#include <windows.h>
#include <stdio.h>

static const GUID CLSID_WMVDECODER_MFT =
    {0x82d353df, 0x90bd, 0x4382, {0x8b, 0xc2, 0x3f, 0x61, 0x92, 0xb7, 0x6e, 0x34}};
static const GUID CLSID_WG_WMV_DECODER =
    {0x62ee5ddb, 0x4f52, 0x48e2, {0x89, 0x28, 0x78, 0x7b, 0x02, 0x53, 0xa0, 0xbc}};
static const GUID IID_ICLASSFACTORY =
    {0x00000001, 0x0000, 0x0000, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}};
static const GUID IID_IUNKNOWN =
    {0x00000000, 0x0000, 0x0000, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}};
static const GUID IID_IDISPATCH =
    {0x00020400, 0x0000, 0x0000, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}};

typedef HRESULT (WINAPI *dll_get_class_object_fn)(REFCLSID, REFIID, LPVOID *);
typedef HRESULT (WINAPI *dll_can_unload_now_fn)(void);

int main(void)
{
    HMODULE module = LoadLibraryA("wmvdecod.dll");
    dll_get_class_object_fn get_class_object;
    dll_can_unload_now_fn can_unload_now;
    LPVOID object = NULL;
    HRESULT hr;

    if (!module)
        return 1;

    get_class_object = (dll_get_class_object_fn)GetProcAddress(module, "DllGetClassObject");
    can_unload_now = (dll_can_unload_now_fn)GetProcAddress(module, "DllCanUnloadNow");
    if (!get_class_object || !can_unload_now) {
        FreeLibrary(module);
        return 1;
    }

    hr = get_class_object(&CLSID_WMVDECODER_MFT, &IID_ICLASSFACTORY, &object);
    printf("wmv_classfactory=0x%08lx\n", (unsigned long)(DWORD)hr);
    object = NULL;
    hr = get_class_object(&CLSID_WMVDECODER_MFT, &IID_IUNKNOWN, &object);
    printf("wmv_iunknown=0x%08lx\n", (unsigned long)(DWORD)hr);
    object = NULL;
    hr = get_class_object(&CLSID_WMVDECODER_MFT, &IID_IDISPATCH, &object);
    printf("wmv_idispatch=0x%08lx\n", (unsigned long)(DWORD)hr);
    object = NULL;
    hr = get_class_object(&CLSID_WG_WMV_DECODER, &IID_ICLASSFACTORY, &object);
    printf("unknown_clsid=0x%08lx\n", (unsigned long)(DWORD)hr);
    hr = can_unload_now();
    printf("can_unload_now=0x%08lx\n", (unsigned long)(DWORD)hr);

    FreeLibrary(module);
    return 0;
}
