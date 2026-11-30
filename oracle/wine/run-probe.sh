#!/bin/sh
set -eu
probe=${1:-shlwapi}
case "$probe" in
    shlwapi|shell32|dsound|winhttp|wininet|bcrypt|version|advapi32|amstream|\
    atlthunk|cards|cryptxml|dataexchange|dx8vb|infosoft|l3codecx_ax|msident|msvdsp|mswsock|\
    nddeapi|ntdsapi|wevtapi|wmvdecod) ;;
    *) printf 'unknown probe: %s\n' "$probe" >&2; exit 2 ;;
esac
printf 'oracle_version='
wine --version
exec wine "/oracle/${probe}_probe.exe"
