# Sourced by the install scripts. Reads RetroArch's core, info and playlist folders from retroarch.cfg.
case $(uname -s) in
  Darwin) retroarch_home=$HOME/Library/Application\ Support/RetroArch ;;
  *) retroarch_home=$HOME/.config/retroarch ;;
esac
cfg=$retroarch_home/retroarch.cfg
[[ $(uname -s) != Darwin ]] || cfg=$retroarch_home/config/retroarch.cfg
cfg=${RETROARCH_CONFIG:-$cfg}
setting() { # setting KEY FALLBACK
  local value
  value=$(sed -n "s|^$1 = \"\(.*\)\"\$|\1|p" "$cfg" 2>/dev/null | tail -1)
  [[ -z $value || $value == default ]] && value=$2
  echo "${value/#\~/$HOME}"
}
cores=$(setting libretro_directory "$retroarch_home/cores")
info=$(setting libretro_info_path "$retroarch_home/cores")
playlists=$(setting playlist_directory "$retroarch_home/playlists")
if [[ $(uname -s) == Darwin ]]; then
  info=$(setting libretro_info_path "$retroarch_home/info")
  playlists=$(setting playlist_directory "$HOME/Documents/RetroArch/playlists")
fi
