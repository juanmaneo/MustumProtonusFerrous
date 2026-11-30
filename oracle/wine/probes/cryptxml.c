#include <windows.h>
#include <stdio.h>

typedef void *HCRYPTXML;
typedef struct {
    DWORD cbData;
    BYTE *pbData;
} CRYPT_XML_BLOB;
typedef struct {
    DWORD cbSize;
    DWORD dwErrorStatus;
    DWORD dwInfoStatus;
} CRYPT_XML_STATUS;

typedef HRESULT (WINAPI *crypt_xml_open_fn)(const void *, DWORD, const void *, ULONG,
                                            const CRYPT_XML_BLOB *, HCRYPTXML *);
typedef HRESULT (WINAPI *crypt_xml_get_status_fn)(HCRYPTXML, CRYPT_XML_STATUS *);
typedef HRESULT (WINAPI *crypt_xml_verify_fn)(HCRYPTXML, HANDLE, DWORD);
typedef HRESULT (WINAPI *crypt_xml_close_fn)(HCRYPTXML);

int main(void)
{
    HMODULE module = LoadLibraryA("cryptxml.dll");
    crypt_xml_open_fn open_to_decode;
    crypt_xml_get_status_fn get_status;
    crypt_xml_verify_fn verify_signature;
    crypt_xml_close_fn close_handle;
    HCRYPTXML doc = NULL;
    BYTE bytes[] = "SIGNED";
    CRYPT_XML_BLOB blob = { sizeof(bytes) - 1, bytes };
    CRYPT_XML_STATUS status;
    HRESULT hr;

    if (!module) return 2;
    open_to_decode = (crypt_xml_open_fn)GetProcAddress(module, "CryptXmlOpenToDecode");
    get_status = (crypt_xml_get_status_fn)GetProcAddress(module, "CryptXmlGetStatus");
    verify_signature = (crypt_xml_verify_fn)GetProcAddress(module, "CryptXmlVerifySignature");
    close_handle = (crypt_xml_close_fn)GetProcAddress(module, "CryptXmlClose");
    if (!open_to_decode || !get_status || !verify_signature || !close_handle) return 2;

    hr = open_to_decode(NULL, 0, NULL, 0, NULL, &doc);
    printf("open_null_blob=%08X\n", (unsigned int)hr);

    hr = open_to_decode(NULL, 0, NULL, 0, &blob, &doc);
    printf("open=%08X\n", (unsigned int)hr);
    if (hr != S_OK) return 2;

    hr = get_status(doc, &status);
    printf("initial_status_hr=%08X\n", (unsigned int)hr);
    printf("initial_error=%08X\n", (unsigned int)status.dwErrorStatus);
    printf("initial_info=%08X\n", (unsigned int)status.dwInfoStatus);

    hr = verify_signature(doc, NULL, 0);
    printf("verify_doc=%08X\n", (unsigned int)hr);

    hr = get_status(doc, &status);
    printf("after_verify_status_hr=%08X\n", (unsigned int)hr);
    printf("after_verify_error=%08X\n", (unsigned int)status.dwErrorStatus);
    printf("after_verify_info=%08X\n", (unsigned int)status.dwInfoStatus);

    hr = close_handle(doc);
    printf("close=%08X\n", (unsigned int)hr);
    FreeLibrary(module);
    return 0;
}
