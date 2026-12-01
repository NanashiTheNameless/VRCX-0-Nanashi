#!/usr/bin/env bash
set -euo pipefail

cache="${XDG_CACHE_HOME:-$HOME/.cache}/tauri"
mkdir -p "$cache"
temporary="$(mktemp -d "$cache/.download-XXXXXX")"
trap 'rm -rf "$temporary"' EXIT

is_elf() {
    [[ "$(od -An -tx1 -N4 "$1" 2>/dev/null | tr -d ' \n')" == 7f454c46 ]]
}

download_tool() {
    local name="$1" url="$2" attempt
    if is_elf "$cache/$name"; then
        chmod +x "$cache/$name"
        return 0
    fi
    for attempt in 1 2 3 4 5; do
        if curl --fail --location --silent --show-error \
            --connect-timeout 30 --max-time 180 \
            --output "$temporary/$name" "$url" && is_elf "$temporary/$name"; then
            chmod +x "$temporary/$name"
            mv -f "$temporary/$name" "$cache/$name"
            return 0
        fi
        echo "::warning::Invalid or failed AppImage tool download: $name (attempt $attempt of 5)" >&2
        if ((attempt < 5)); then
            sleep "$((attempt * 15))"
        fi
    done
    echo "::error::Could not download a valid ELF executable: $name" >&2
    return 1
}

download_tool AppRun-x86_64 \
    https://github.com/tauri-apps/binary-releases/releases/download/apprun-old/AppRun-x86_64
download_tool linuxdeploy-07333c6-x86_64.AppImage \
    https://github.com/tauri-apps/binary-releases/releases/download/linuxdeploy-07333c6/linuxdeploy-x86_64.AppImage
download_tool linuxdeploy-plugin-appimage.AppImage \
    https://github.com/linuxdeploy/linuxdeploy-plugin-appimage/releases/download/continuous/linuxdeploy-plugin-appimage-x86_64.AppImage
