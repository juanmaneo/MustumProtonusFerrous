#include <windows.h>
#include <mmreg.h>
#include <stdio.h>

typedef struct IAudioData IAudioData;

typedef struct IAudioDataVtbl
{
    HRESULT (STDMETHODCALLTYPE *QueryInterface)(IAudioData *, REFIID, void **);
    ULONG (STDMETHODCALLTYPE *AddRef)(IAudioData *);
    ULONG (STDMETHODCALLTYPE *Release)(IAudioData *);
    HRESULT (STDMETHODCALLTYPE *SetBuffer)(IAudioData *, DWORD, BYTE *, DWORD);
    HRESULT (STDMETHODCALLTYPE *GetInfo)(IAudioData *, DWORD *, BYTE **, DWORD *);
    HRESULT (STDMETHODCALLTYPE *SetActual)(IAudioData *, DWORD);
    HRESULT (STDMETHODCALLTYPE *GetFormat)(IAudioData *, WAVEFORMATEX *);
    HRESULT (STDMETHODCALLTYPE *SetFormat)(IAudioData *, const WAVEFORMATEX *);
} IAudioDataVtbl;

struct IAudioData
{
    const IAudioDataVtbl *lpVtbl;
};

static const GUID CLSID_AMAudioData =
    {0xf2468580, 0xaf8a, 0x11d0, {0x82, 0x12, 0x00, 0xc0, 0x4f, 0xc3, 0x2c, 0x45}};
static const GUID IID_IAudioData =
    {0x54c719c0, 0xaf60, 0x11d0, {0x82, 0x12, 0x00, 0xc0, 0x4f, 0xc3, 0x2c, 0x45}};

static void print_format(const char *name, HRESULT status, const WAVEFORMATEX *format)
{
    printf("%s=%08lx,%u,%u,%lu,%lu,%u,%u,%u\n", name, (unsigned long)status,
           format->wFormatTag, format->nChannels, (unsigned long)format->nSamplesPerSec,
           (unsigned long)format->nAvgBytesPerSec, format->nBlockAlign,
           format->wBitsPerSample, format->cbSize);
}

int main(void)
{
    IAudioData *audio = NULL;
    WAVEFORMATEX format = {0};
    HRESULT hr;

    hr = CoInitialize(NULL);
    if (FAILED(hr))
    {
        fprintf(stderr, "CoInitialize failed: %08lx\n", (unsigned long)hr);
        return 1;
    }

    hr = CoCreateInstance(&CLSID_AMAudioData, NULL, CLSCTX_INPROC_SERVER, &IID_IAudioData,
                          (void **)&audio);
    if (FAILED(hr))
    {
        fprintf(stderr, "CoCreateInstance failed: %08lx\n", (unsigned long)hr);
        CoUninitialize();
        return 1;
    }

    printf("get_null=%08lx\n", (unsigned long)audio->lpVtbl->GetFormat(audio, NULL));
    format.wFormatTag = 0xdead;
    format.nChannels = 0xdead;
    format.nSamplesPerSec = 0xdeadbeef;
    format.nAvgBytesPerSec = 0xdeadbeef;
    format.nBlockAlign = 0xdead;
    format.wBitsPerSample = 0xdead;
    format.cbSize = 0xdead;
    hr = audio->lpVtbl->GetFormat(audio, &format);
    print_format("default", hr, &format);

    printf("set_null=%08lx\n", (unsigned long)audio->lpVtbl->SetFormat(audio, NULL));
    format.wFormatTag = WAVE_FORMAT_EXTENSIBLE;
    printf("set_non_pcm=%08lx\n",
           (unsigned long)audio->lpVtbl->SetFormat(audio, &format));

    format.wFormatTag = WAVE_FORMAT_PCM;
    format.nChannels = 2;
    format.nSamplesPerSec = 44100;
    format.nAvgBytesPerSec = 176400;
    format.nBlockAlign = 4;
    format.wBitsPerSample = 16;
    format.cbSize = 0;
    printf("set_pcm=%08lx\n", (unsigned long)audio->lpVtbl->SetFormat(audio, &format));

    format.wFormatTag = 0xdead;
    format.nChannels = 0xdead;
    format.nSamplesPerSec = 0xdeadbeef;
    format.nAvgBytesPerSec = 0xdeadbeef;
    format.nBlockAlign = 0xdead;
    format.wBitsPerSample = 0xdead;
    format.cbSize = 0xdead;
    hr = audio->lpVtbl->GetFormat(audio, &format);
    print_format("updated", hr, &format);

    audio->lpVtbl->Release(audio);
    CoUninitialize();
    return 0;
}
