#!/bin/sh
# Builds the wallpaper and its settings app and installs them for the current user. No root needed.
#   ./install.sh            build, install and start
#   ./install.sh --remove   take it off again; settings and your own scenes stay
set -eu
cd "$(dirname "$0")"

name=cosmic-ext-ascii-wallpaper
id=com.krabisko.CosmicExtAsciiWallpaper
bin="${HOME:?}/.local/bin"
data="${XDG_DATA_HOME:-${HOME:?}/.local/share}"
units="${XDG_CONFIG_HOME:-${HOME:?}/.config}/systemd/user"

if [ "${1:-}" = "--remove" ]; then
    systemctl --user disable --now "$name.service" || true
    rm -f "${bin:?}/${name:?}" "${bin:?}/${name:?}-settings"
    rm -f "${units:?}/${name:?}.service"
    rm -f "${data:?}/applications/${id:?}.desktop" "${data:?}/icons/hicolor/scalable/apps/${id:?}.svg"
    for scene in scenes/*.txt; do
        rm -f "${data:?}/${name:?}/bundled/$(basename "$scene")" "${data:?}/${name:?}/bundled/pixels/$(basename "$scene")"
    done
    systemctl --user daemon-reload
    echo "Removed. Your own scenes are still in $data/$name/scenes"
    exit
fi

cargo build --release
install -Dm755 -t "$bin" "target/release/$name" "target/release/$name-settings"
install -Dm644 -t "$data/$name/bundled" scenes/*.txt
install -Dm644 -t "$data/$name/bundled/pixels" scenes/pixels/*.txt
mkdir -p "$data/applications"
# With the full path: not every desktop looks for programs in ~/.local/bin.
sed "s|^Exec=.*|Exec=\"$bin/$name-settings\"|" "settings/data/$id.desktop" > "$data/applications/$id.desktop"
install -Dm644 -t "$data/icons/hicolor/scalable/apps" "settings/data/$id.svg"
mkdir -p "$data/$name/scenes" "$units"
# --remove-destination: replaces a link instead of writing through it.
cp --remove-destination "$name.service" "$units/"
systemctl --user daemon-reload
systemctl --user enable "$name.service"
systemctl --user restart "$name.service"
echo "Done. Open \"ASCII Wallpaper\" from the launcher to choose a scene."
