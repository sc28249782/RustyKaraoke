#!/bin/bash
# M1 close-out check: the Rust dump-midi CLI must emit the exact same read-op
# JSONL as the original C++ harness for every fixture.
set -e
cd "$(dirname "$0")"
[ -x ./midi_harness ] || make -s midi_harness
for f in fixtures/*.mid; do
  n=$(basename "$f" .mid)
  op="{\"op\":\"read\",\"file\":\"$(pwd)/$f\",\"seekFileChunkID\":false}"
  h=$(echo "$op" | ./midi_harness)
  r=$(cargo run -q -p rusty-core --bin dump-midi -- "$f")
  if [ "$h" != "$r" ]; then
    echo "MISMATCH $n"
    exit 1
  fi
done
echo "ALL_MATCH"
