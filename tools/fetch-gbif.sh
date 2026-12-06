#!/bin/bash
# Paginate the GBIF backbone for accepted gastropod taxa at one rank.
set -eu
RANK="$1"; PAGES="$2"; OUT="$3"
BK=d7dddbf4-2cf0-4f39-9b2a-bb099caae36c
for i in $(seq 0 $((PAGES-1))); do
  off=$((i*1000))
  curl -s --max-time 90 -A "radula-wordlist-builder" \
    "https://api.gbif.org/v1/species/search?highertaxonKey=225&rank=${RANK}&status=ACCEPTED&datasetKey=${BK}&limit=1000&offset=${off}" \
    -o "${OUT}/${RANK}_${i}.json" || echo "page $i failed" >&2
done
ls "${OUT}" | grep -c "^${RANK}_" 
