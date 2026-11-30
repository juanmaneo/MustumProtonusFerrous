#define COBJMACROS
#include <windows.h>
#include <stdio.h>

typedef HRESULT (WINAPI *get_class_object_fn)(REFCLSID, REFIID, void **);
typedef HRESULT (WINAPI *can_unload_fn)(void);

static const GUID clsid_user_identity_manager =
    {0xa9ae6c91, 0x1d1b, 0x11d2, {0xb2, 0x1a, 0x00, 0xc0, 0x4f, 0xa3, 0x57, 0xfa}};
static const GUID iid_iunknown =
    {0x00000000, 0x0000, 0x0000, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}};
static const GUID iid_iclassfactory =
    {0x00000001, 0x0000, 0x0000, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}};
static const GUID iid_ienum_user_identity =
    {0xa9ae6c8f, 0x1d1b, 0x11d2, {0xb2, 0x1a, 0x00, 0xc0, 0x4f, 0xa3, 0x57, 0xfa}};
static const GUID iid_iuser_identity_manager =
    {0xa9ae6c90, 0x1d1b, 0x11d2, {0xb2, 0x1a, 0x00, 0xc0, 0x4f, 0xa3, 0x57, 0xfa}};

int main(void)
{
    HMODULE module = LoadLibraryA("msident.dll");
    get_class_object_fn get_class_object;
    can_unload_fn can_unload;
    IClassFactory *factory = NULL;
    void *object = NULL;
    HRESULT get_factory, get_unknown, get_bad_clsid;
    HRESULT create_manager, create_enumerator, lock_server, unload;

    if (!module) return 1;
    get_class_object = (get_class_object_fn)GetProcAddress(module, "DllGetClassObject");
    can_unload = (can_unload_fn)GetProcAddress(module, "DllCanUnloadNow");
    if (!get_class_object || !can_unload) {
        FreeLibrary(module);
        return 1;
    }

    get_factory = get_class_object(&clsid_user_identity_manager, &iid_iclassfactory,
                                   (void **)&factory);
    get_unknown = get_class_object(&clsid_user_identity_manager, &iid_iunknown, &object);
    get_bad_clsid = get_class_object(&iid_iunknown, &iid_iclassfactory, &object);
    create_manager = IClassFactory_CreateInstance(factory, NULL, &iid_iuser_identity_manager,
                                                   &object);
    create_enumerator = IClassFactory_CreateInstance(factory, NULL, &iid_ienum_user_identity,
                                                      &object);
    lock_server = IClassFactory_LockServer(factory, TRUE);
    unload = can_unload();

    printf("get_factory=%08X\n", (unsigned int)get_factory);
    printf("get_unknown=%08X\n", (unsigned int)get_unknown);
    printf("get_bad_clsid=%08X\n", (unsigned int)get_bad_clsid);
    printf("create_manager=%08X\n", (unsigned int)create_manager);
    printf("create_enumerator=%08X\n", (unsigned int)create_enumerator);
    printf("lock_server=%08X\n", (unsigned int)lock_server);
    printf("can_unload=%08X\n", (unsigned int)unload);

    FreeLibrary(module);
    return 0;
}
