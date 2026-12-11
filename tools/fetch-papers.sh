#!/usr/bin/env bash
# Downloads the aero source reports listed in docs/research/papers/index.tsv into docs/research/papers/ (gitignored) and checks each
# against its sha256. Re-running skips files already present with the right checksum.
set -euo pipefail
dir="$(cd "$(dirname "$0")/.." && pwd)/docs/research/papers"
fail=0
while IFS=$'\t' read -r file sha url _title; do
  [[ -z "$file" || "$file" == \#* ]] && continue
  path="$dir/$file"
  if [[ -f "$path" ]] && [[ "$(shasum -a 256 "$path" | cut -d' ' -f1)" == "$sha" ]]; then
    continue
  fi
  echo "fetching $file"
  curl -sSL --retry 3 -o "$path.part" "$url"
  got="$(shasum -a 256 "$path.part" | cut -d' ' -f1)"
  if [[ "$got" == "$sha" ]]; then
    mv "$path.part" "$path"
  else
    echo "  checksum mismatch for $file ($got)" >&2
    rm -f "$path.part"
    fail=1
  fi
done < "$dir/index.tsv"
exit "$fail"
