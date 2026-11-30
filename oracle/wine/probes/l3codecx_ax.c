#define COBJMACROS
#include <windows.h>
#include <stdio.h>
#include <objbase.h>

typedef HRESULT (WINAPI *dll_get_class_object_fn)(REFCLSID, REFIID, void **);

static const GUID clsid_mpeg_layer3_decoder =
    {0x38be3000, 0xdbf4, 0x11d0, {0x86, 0x0e, 0x00, 0xa0, 0x24, 0xcf, 0xef, 0x6d}};
static const GUID clsid_wg_mp3_decoder =
    {0x84cd8e3e, 0xb221, 0x434a, {0x88, 0x82, 0x9d, 0x6c, 0x8d, 0xf4, 0x90, 0xe1}};
static const GUID iid_iunknown =
    {0x00000000, 0x0000, 0x0000, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}};
static const GUID iid_iclass_factory =
    {0x00000001, 0x0000, 0x0000, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}};

static void print_hr(const char *key, HRESULT hr)
{
    printf("%s=%08lx\n", key, (unsigned long)(ULONG)hr);
}

int main(void)
{
    HMODULE module = LoadLibraryA("l3codecx.ax");
    dll_get_class_object_fn get_class_object;
    IClassFactory *factory = NULL;
    IUnknown *unknown = NULL;
    void *object = NULL;
    HRESULT hr;

    if (!module) return 1;
    get_class_object = (dll_get_class_object_fn)GetProcAddress(module, "DllGetClassObject");
    if (!get_class_object) {
        FreeLibrary(module);
        return 1;
    }

    hr = get_class_object(&clsid_mpeg_layer3_decoder, &iid_iclass_factory, &object);
    print_hr("get_factory_hr", hr);
    factory = (IClassFactory *)object;
    printf("factory_nonnull=%u\n", factory != NULL);

    object = NULL;
    hr = factory->lpVtbl->QueryInterface(factory, &iid_iunknown, &object);
    print_hr("query_iunknown_hr", hr);
    printf("query_iunknown_nonnull=%u\n", object != NULL);

    object = NULL;
    hr = factory->lpVtbl->QueryInterface(factory, &clsid_wg_mp3_decoder, &object);
    print_hr("query_unsupported_hr", hr);
    printf("query_unsupported_null=%u\n", object == NULL);
    printf("addref=%lu\n", (unsigned long)factory->lpVtbl->AddRef(factory));
    printf("release=%lu\n", (unsigned long)factory->lpVtbl->Release(factory));
    print_hr("lock_true_hr", factory->lpVtbl->LockServer(factory, TRUE));
    print_hr("lock_false_hr", factory->lpVtbl->LockServer(factory, FALSE));

    object = NULL;
    hr = get_class_object(&clsid_wg_mp3_decoder, &iid_iclass_factory, &object);
    print_hr("unknown_clsid_hr", hr);
    printf("unknown_clsid_null=%u\n", object == NULL);

    object = NULL;
    hr = get_class_object(&clsid_mpeg_layer3_decoder, &clsid_wg_mp3_decoder, &object);
    print_hr("known_unsupported_iid_hr", hr);
    printf("known_unsupported_iid_null=%u\n", object == NULL);

    FreeLibrary(module);
    return 0;
}
