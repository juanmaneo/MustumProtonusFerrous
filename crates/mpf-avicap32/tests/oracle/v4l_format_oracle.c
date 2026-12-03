/*
 * Oracle harness for crates/mpf-avicap32 (not built by cargo).
 *
 * The three functions below copy the statements from Wine 11.22
 * dlls/avicap32/v4l.c (get_device_desc) verbatim apart from the wrapper
 * signatures. Build and run:
 *   gcc -fsanitize=address,undefined -g -o oracle v4l_format_oracle.c && ./oracle
 */
#include <stdio.h>
#include <linux/videodev2.h>

typedef unsigned short WORD;


static int capture_bit(unsigned int capabilities, unsigned int device_caps)
{
    /* v4l.c: is_capture_device selection under #ifdef V4L2_CAP_DEVICE_CAPS */
    int is_capture_device;
#ifdef V4L2_CAP_DEVICE_CAPS
    if (capabilities & V4L2_CAP_DEVICE_CAPS)
        is_capture_device = device_caps & V4L2_CAP_VIDEO_CAPTURE;
    else
#endif
        is_capture_device = capabilities & V4L2_CAP_VIDEO_CAPTURE;
    return is_capture_device;
}

static int version_text(const char *driver, unsigned int version, char out[32])
{
    /* v4l.c: ret = snprintf(version, ARRAY_SIZE(version), "%s v%u.%u.%u", ...) */
    int ret;
    ret = snprintf(out, 32, "%s v%u.%u.%u", driver,
            (version >> 16) & 0xff, (version >> 8) & 0xff, version & 0xff);
    return ret;
}

int main(void)
{
    static const WORD indexes[] = {0, 9, 10, 255, 65535};
    static const unsigned int caps[][2] = {
        {0x00000000, 0x00000001}, {0x00000001, 0x00000000}, {0x80000000, 0x00000001},
        {0x80000001, 0x00000000}, {0x80000000, 0x00000000}, {0x00000002, 0x00000000},
        {0xfffffffe, 0xffffffff}, {0x7ffffffe, 0x00000001}, {0x7fffffff, 0x00000000},
    };
    static const unsigned int versions[] = {
        0x00050f08, 0x00000000, 0xffffffff, 0x01000000, 0x00ff0000,
        0x0000ff00, 0x00010203, 0x00010203, 0x00010203, 0x00000001,
    };
    static const char *drivers[] = {
        "uvcvideo", "", "drv", "drv", "drv", "drv", "ab", "abcdefghijklmno",
        NULL, "\xff\x80",
    };
    char device[16], version[32];
    unsigned int i;
    int ret;

    for (i = 0; i < sizeof(indexes) / sizeof(indexes[0]); i++) {
        WORD index = indexes[i];
        /* v4l.c: snprintf(device, sizeof(device), "/dev/video%u", params->index); */
        snprintf(device, sizeof(device), "/dev/video%u", index);
        printf("D%u %s\n", i + 1, device);
    }
    for (i = 0; i < sizeof(caps) / sizeof(caps[0]); i++)
        printf("C%u %d\n", i + 1, capture_bit(caps[i][0], caps[i][1]) ? 1 : 0);
    for (i = 0; i < 10; i++) {
        char long_driver[41];
        const char *driver = drivers[i];
        if (i == 8) {
            /* V9: 40 x's, kept in a local buffer */
            int j;
            for (j = 0; j < 40; j++) long_driver[j] = 'x';
            long_driver[40] = 0;
            driver = long_driver;
        }
        ret = version_text(driver, versions[i], version);
        printf("V%u ret=%d %s\n", i + 1, ret, version);
    }
    return 0;
}
