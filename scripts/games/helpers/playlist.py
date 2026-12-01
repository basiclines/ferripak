"""Write RetroArch's Ferripak playlist from the games folder.

    python3 scripts/games/helpers/playlist.py GAMES_DIR CORE_PATH PLAYLIST.lpl

Each game is listed once, by file name. When both GAME.aot and GAME.wasm exist, the playlist
uses the faster native .aot.
"""
import json
import sys
from pathlib import Path

games, core, out = Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3])
name = "Ferripak Core (WebAssembly games)"  # must match display_name in ferripak_libretro.info
files = {}
for game in sorted(games.glob("*.wasm")) + sorted(games.glob("*.aot")):
    files[game.stem] = game  # .aot comes second, so it wins
items = [{"path": str(path), "label": label, "core_path": core, "core_name": name,
          "crc32": "DETECT", "db_name": out.name} for label, path in sorted(files.items())]
# The scan_* fields let RetroArch's "Refresh Playlist" pick up games dropped into the folder later.
out.write_text(json.dumps({
    "version": "1.5", "default_core_path": core, "default_core_name": name,
    "label_display_mode": 0, "right_thumbnail_mode": 0, "left_thumbnail_mode": 0,
    "thumbnail_match_mode": 0, "sort_mode": 0,
    "scan_content_dir": str(games), "scan_file_exts": "aot|wasm", "scan_dat_file_path": "",
    "scan_search_recursively": True, "scan_search_archives": False,
    "scan_filter_dat_content": False, "scan_overwrite_playlist": False,
    "items": items}, indent=2) + "\n")
print(f"Playlist {out} lists: " + ", ".join(i["label"] for i in items))
