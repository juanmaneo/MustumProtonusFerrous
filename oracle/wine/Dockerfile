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
    && chmod 0755 /usr/local/bin/run-probe

ENV WINEDEBUG=-all \
    WINEARCH=win64 \
    WINEPREFIX=/tmp/mpf-wine-prefix
ENTRYPOINT ["/usr/local/bin/run-probe"]
