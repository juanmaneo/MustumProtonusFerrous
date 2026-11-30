#define COBJMACROS
#include <windows.h>
#include <objbase.h>
#include <dsound.h>
#include <stdio.h>

/* The probe creates an uninitialized DirectSound COM object, but never opens a device. */
typedef HRESULT (WINAPI *dll_get_class_object_fn)(REFCLSID, REFIID, LPVOID *);

int main(void)
{
    static const CLSID clsid_directsound = {
        0x47d4d946, 0x62e8, 0x11cf, {0x93, 0xbc, 0x44, 0x45, 0x53, 0x54, 0x00, 0x00}
    };
    static const CLSID clsid_directsound8 = {
        0x3901cc3f, 0x84b5, 0x4fa4, {0xba, 0x35, 0xaa, 0x81, 0x72, 0xb8, 0xa0, 0x9b}
    };
    static const IID iid_class_factory = {
        1, 0, 0, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}
    };
    static const IID iid_unknown = {
        0, 0, 0, {0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46}
    };
    static const IID iid_directsound = {
        0x279afa83, 0x4981, 0x11ce, {0xa5, 0x21, 0x00, 0x20, 0xaf, 0x0b, 0xe5, 0x60}
    };
    static const IID iid_directsound8 = {
        0xc50a7e93, 0xf395, 0x4834, {0x9e, 0xf6, 0x7f, 0xa9, 0x9d, 0xe5, 0x09, 0x66}
    };
    static const IID iid_unsupported = {0xdeadbeef, 0, 0, {0}};
    union {
        FARPROC proc;
        dll_get_class_object_fn fn;
    } entry;
    HMODULE dsound;
    IClassFactory *factory, *factory8;
    IUnknown *unknown;
    IDirectSound *sound;
    IDirectSound8 *sound8;
    LPVOID ppv;
    DWORD config, certified;
    DSCAPS caps;
    HRESULT hr, get_status, null_status, set_status, certification_status, caps_status;
    HRESULT cooperative_status;

    hr = CoInitializeEx(NULL, COINIT_APARTMENTTHREADED);
    if (FAILED(hr)) return 1;

    dsound = LoadLibraryW(L"dsound.dll");
    if (!dsound) {
        CoUninitialize();
        return 1;
    }
    entry.proc = GetProcAddress(dsound, "DllGetClassObject");
    if (!entry.proc) {
        FreeLibrary(dsound);
        CoUninitialize();
        return 1;
    }

    factory = NULL;
    hr = entry.fn(&clsid_directsound, &iid_class_factory, (LPVOID *)&factory);
    if (FAILED(hr) || !factory) {
        FreeLibrary(dsound);
        CoUninitialize();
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

    sound = NULL;
    hr = IClassFactory_CreateInstance(factory, NULL, &iid_directsound, (LPVOID *)&sound);
    if (FAILED(hr) || !sound) {
        if (unknown) IUnknown_Release(unknown);
        IClassFactory_Release(factory);
        FreeLibrary(dsound);
        CoUninitialize();
        return 1;
    }

    config = 0xdeadbeef;
    get_status = IDirectSound_GetSpeakerConfig(sound, &config);
    printf("speaker_get_uninitialized=0x%08lx,unchanged=%d\n",
           (unsigned long)get_status, config == 0xdeadbeef);
    null_status = IDirectSound_GetSpeakerConfig(sound, NULL);
    printf("speaker_get_null_uninitialized=0x%08lx\n", (unsigned long)null_status);
    set_status = IDirectSound_SetSpeakerConfig(sound, DSSPEAKER_STEREO);
    printf("speaker_set_uninitialized=0x%08lx\n", (unsigned long)set_status);

    cooperative_status = IDirectSound_SetCooperativeLevel(sound, NULL, DSSCL_NORMAL);
    printf("cooperative_uninitialized=0x%08lx\n", (unsigned long)cooperative_status);

    caps.dwSize = sizeof(caps);
    caps.dwFlags = 0xdeadbeef;
    caps_status = IDirectSound_GetCaps(sound, &caps);
    printf("caps_uninitialized=0x%08lx,unchanged=%d\n",
           (unsigned long)caps_status, caps.dwFlags == 0xdeadbeef);
    caps_status = IDirectSound_GetCaps(sound, NULL);
    printf("caps_null_uninitialized=0x%08lx\n", (unsigned long)caps_status);

    factory8 = NULL;
    hr = entry.fn(&clsid_directsound8, &iid_class_factory, (LPVOID *)&factory8);
    if (FAILED(hr) || !factory8) {
        IDirectSound_Release(sound);
        if (unknown) IUnknown_Release(unknown);
        IClassFactory_Release(factory);
        FreeLibrary(dsound);
        CoUninitialize();
        return 1;
    }

    sound8 = NULL;
    hr = IClassFactory_CreateInstance(factory8, NULL, &iid_directsound8, (LPVOID *)&sound8);
    if (FAILED(hr) || !sound8) {
        IClassFactory_Release(factory8);
        IDirectSound_Release(sound);
        if (unknown) IUnknown_Release(unknown);
        IClassFactory_Release(factory);
        FreeLibrary(dsound);
        CoUninitialize();
        return 1;
    }

    certified = 0xdeadbeef;
    certification_status = IDirectSound8_VerifyCertification(sound8, &certified);
    printf("certification_uninitialized=0x%08lx,unchanged=%d\n",
           (unsigned long)certification_status, certified == 0xdeadbeef);
    certification_status = IDirectSound8_VerifyCertification(sound8, NULL);
    printf("certification_null_uninitialized=0x%08lx\n", (unsigned long)certification_status);
    hr = IDirectSound8_Compact(sound8);
    printf("compact_uninitialized=0x%08lx\n", (unsigned long)hr);

    IDirectSound8_Release(sound8);
    IClassFactory_Release(factory8);
    IDirectSound_Release(sound);
    if (unknown) IUnknown_Release(unknown);
    IClassFactory_Release(factory);
    FreeLibrary(dsound);
    CoUninitialize();
    return 0;
}
