FROM docker.io/library/debian:bookworm-slim

ARG DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
       ca-certificates wine wine64 gcc-mingw-w64-x86-64-posix \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /oracle
COPY shlwapi_probe.c /oracle/shlwapi_probe.c
COPY probes/shell32.c /oracle/shell32_probe.c
COPY probes/dsound.c /oracle/dsound_probe.c
COPY probes/winhttp.c /oracle/winhttp_probe.c
COPY probes/wininet.c /oracle/wininet_probe.c
COPY probes/bcrypt.c /oracle/bcrypt_probe.c
COPY probes/version.c /oracle/version_probe.c
COPY probes/advapi32.c /oracle/advapi32_probe.c
COPY probes/amstream.c /oracle/amstream_probe.c
COPY probes/atlthunk.c /oracle/atlthunk_probe.c
COPY probes/cards.c /oracle/cards_probe.c
COPY probes/cryptxml.c /oracle/cryptxml_probe.c
COPY probes/dataexchange.c /oracle/dataexchange_probe.c
COPY probes/dx8vb.c /oracle/dx8vb_probe.c
COPY probes/infosoft.c /oracle/infosoft_probe.c
COPY probes/l3codecx_ax.c /oracle/l3codecx_ax_probe.c
COPY probes/msident.c /oracle/msident_probe.c
COPY probes/msvdsp.c /oracle/msvdsp_probe.c
COPY probes/mswsock.c /oracle/mswsock_probe.c
COPY probes/nddeapi.c /oracle/nddeapi_probe.c
COPY probes/ntdsapi.c /oracle/ntdsapi_probe.c
COPY probes/wevtapi.c /oracle/wevtapi_probe.c
COPY probes/wmvdecod.c /oracle/wmvdecod_probe.c
COPY run-probe.sh /usr/local/bin/run-probe
RUN x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/shlwapi_probe.c -o /oracle/shlwapi_probe.exe -lshlwapi \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/shell32_probe.c -o /oracle/shell32_probe.exe -lshell32 \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/dsound_probe.c -o /oracle/dsound_probe.exe -lole32 \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/winhttp_probe.c -o /oracle/winhttp_probe.exe -lwinhttp \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/wininet_probe.c -o /oracle/wininet_probe.exe -lwininet \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/bcrypt_probe.c -o /oracle/bcrypt_probe.exe -lbcrypt \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/version_probe.c -o /oracle/version_probe.exe -lversion \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/advapi32_probe.c -o /oracle/advapi32_probe.exe -ladvapi32 \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/amstream_probe.c -o /oracle/amstream_probe.exe -lole32 \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/atlthunk_probe.c -o /oracle/atlthunk_probe.exe \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/cards_probe.c -o /oracle/cards_probe.exe \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/cryptxml_probe.c -o /oracle/cryptxml_probe.exe \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/dataexchange_probe.c -o /oracle/dataexchange_probe.exe \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/dx8vb_probe.c -o /oracle/dx8vb_probe.exe \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/infosoft_probe.c -o /oracle/infosoft_probe.exe -luuid \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/l3codecx_ax_probe.c -o /oracle/l3codecx_ax_probe.exe \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/msident_probe.c -o /oracle/msident_probe.exe \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/msvdsp_probe.c -o /oracle/msvdsp_probe.exe \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/mswsock_probe.c -o /oracle/mswsock_probe.exe -lws2_32 \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/nddeapi_probe.c -o /oracle/nddeapi_probe.exe \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/ntdsapi_probe.c -o /oracle/ntdsapi_probe.exe -lntdsapi \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/wevtapi_probe.c -o /oracle/wevtapi_probe.exe -lwevtapi \
    && x86_64-w64-mingw32-gcc-posix -Wall -Wextra -O2 \
      /oracle/wmvdecod_probe.c -o /oracle/wmvdecod_probe.exe \
    && chmod 0755 /usr/local/bin/run-probe

ENV WINEDEBUG=-all \
    WINEARCH=win64 \
    WINEPREFIX=/tmp/mpf-wine-prefix
ENTRYPOINT ["/usr/local/bin/run-probe"]
