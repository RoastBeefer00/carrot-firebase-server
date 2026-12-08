#!/usr/bin/env bash
# Times deployed services against each other, reading only.
#
#   rust/port/bench-deployed.sh NAME=URL NAME=URL...
#
# Without a session only addresses that never touch the database are timed. To
# include signed-in pages, put the value of your `userid` cookie in
# CARROT_COOKIE; it is passed to curl on stdin, never printed or saved.
#
# Firestore cost: one read per signed-in request, N x 4 pages per service
# (120 each at the default N), plus about 1,047 per service for each instance
# that has to start, since it loads every recipe. No writes.
set -euo pipefail
[ $# -ge 2 ] || { echo "usage: $0 NAME=URL NAME=URL..." >&2; exit 2; }
names=() urls=()
for service in "$@"; do
  names+=("${service%%=*}")
  urls+=("${service#*=}")
done
N=${N:-30}
cookie=${CARROT_COOKIE:-}

# Requests share one connection, at 5 a second: well under the 20/s limit.
sample() { # url count
  local urls=() i
  for ((i = 0; i < $2; i++)); do urls+=(-o /dev/null "$1"); done
  { [ -n "$cookie" ] && printf 'cookie = "userid=%s"\n' "$cookie"; true; } |
    curl -sS -K - --rate 5/s -w '%{http_code} %{time_starttransfer} %{time_total} %{size_download}\n' "${urls[@]}"
}

paths=(/dist/app.js /dist/tailwind.css /login)
[ -n "$cookie" ] && paths+=(/ /recipes /api/groceries '/api/recipes/typeahead?filter=ingredients&search=garlic')

out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
# Wake them all before timing anything.
for base in "${urls[@]}"; do curl -sS -o /dev/null -w "warm-up $base: %{http_code} in %{time_total}s\n" "$base/dist/app.js"; done

printf '\n%-52s %14s %8s %8s %8s %8s %4s\n' address service status p50_ms p95_ms bytes n
for path in "${paths[@]}"; do
  for i in "${!names[@]}"; do : >"$out/$i"; done
  # Three alternating rounds, so a slow moment on the network hits them all.
  for _ in 1 2 3; do
    for i in "${!names[@]}"; do sample "${urls[$i]}$path" $((N / 3)) >>"$out/$i"; done
  done
  for i in "${!names[@]}"; do
    status=$(awk '{print $1}' "$out/$i" | sort | uniq -c | awk '{printf "%s%s", sep, $2; sep=","}')
    sort -n -k2 "$out/$i" | awk -v p="$path" -v a="${names[$i]}" -v s="$status" '
      { t[NR] = $2 * 1000; b = $4 }
      END { printf "%-52s %14s %8s %8.1f %8.1f %8d %4d\n", p, a, s, t[int(NR * 0.5 + 0.5)], t[int(NR * 0.95 + 0.5)], b, NR }'
  done
done
