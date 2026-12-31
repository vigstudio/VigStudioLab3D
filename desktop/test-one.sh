#!/bin/bash
set -eu
cd "$(dirname "$0")"
exe="$PWD/target/release/vigstudio-lab"
command -v wmctrl >/dev/null || { echo "Cần wmctrl để đóng cửa sổ thử cũ."; exit 1; }
exec 9>target/.launch.lock
flock -n 9 || { echo "Đang mở bản thử."; exit 1; }
for pid in $(pgrep -u "$UID" -x vigstudio-lab || true);do
  actual=$(readlink "/proc/$pid/exe" || true)
  [[ "${actual% (deleted)}" = "$exe" ]] || continue
  wmctrl -lp | awk -v p="$pid" '$3==p{print $1}' | while read -r window; do wmctrl -ic "$window";done
  for i in {1..25};do kill -0 "$pid" 2>/dev/null || break;sleep .15;done
  if kill -0 "$pid" 2>/dev/null;then echo "Cửa sổ còn hoạt động. Không mở bản thứ hai.";exit 1;fi
done
"$exe" "$@" 9>&- &
child=$!
sleep .3
exec 9>&-
wait "$child"
