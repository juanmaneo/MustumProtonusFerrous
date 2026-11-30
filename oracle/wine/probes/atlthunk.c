#include <windows.h>
#include <stdio.h>

typedef struct AtlThunkData AtlThunkData;
typedef AtlThunkData *(WINAPI *allocate_data_fn)(void);
typedef void (WINAPI *init_data_fn)(AtlThunkData *, void *, SIZE_T);
typedef void (WINAPI *free_data_fn)(AtlThunkData *);
typedef LRESULT (CALLBACK *thunk_proc)(HWND, UINT, WPARAM, LPARAM);
typedef thunk_proc (WINAPI *data_to_code_fn)(AtlThunkData *);

typedef struct {
    HMODULE module;
    allocate_data_fn allocate_data;
    init_data_fn init_data;
    free_data_fn free_data;
    data_to_code_fn data_to_code;
} atlthunk_api;

static LRESULT CALLBACK return_first_argument(HWND hwnd, UINT message,
                                               WPARAM wparam, LPARAM lparam)
{
    (void)message;
    (void)wparam;
    (void)lparam;
    return (LRESULT)(ULONG_PTR)hwnd;
}

static int load_api(atlthunk_api *api)
{
    api->module = LoadLibraryA("atlthunk.dll");
    if (!api->module) return 0;
    api->allocate_data = (allocate_data_fn)GetProcAddress(api->module, "AtlThunk_AllocateData");
    api->init_data = (init_data_fn)GetProcAddress(api->module, "AtlThunk_InitData");
    api->free_data = (free_data_fn)GetProcAddress(api->module, "AtlThunk_FreeData");
    api->data_to_code = (data_to_code_fn)GetProcAddress(api->module, "AtlThunk_DataToCode");
    return api->allocate_data && api->init_data && api->free_data && api->data_to_code;
}

int main(void)
{
    atlthunk_api api;
    AtlThunkData *data;
    thunk_proc thunk;
    LRESULT forwarded;

    if (!load_api(&api)) return 1;
    data = api.allocate_data();
    if (!data) {
        FreeLibrary(api.module);
        return 1;
    }

    api.init_data(data, (void *)return_first_argument, (SIZE_T)0x12345678);
    thunk = api.data_to_code(data);
    forwarded = thunk(NULL, 0, 0, 0);
    printf("forwarded_first_arg=0x%08lX\n", (unsigned long)forwarded);

    api.free_data(data);
    FreeLibrary(api.module);
    return 0;
}
