# Oracle spike notes — M1

## Toolchain (Task 2)
- rust-anything 6.5.0 installed via `cargo install rust-anything` (needed rustc >= 1.97; rustup updated 1.95 -> 1.101.0).
- `rust-anything doctor`: cargo/node/python3/cc/go/php ok; optional ruby/java/kotlin/dotnet/pwsh/swift missing — not needed for C path.
- apt: cmake + qtbase5-dev installed OK (Ubuntu 26.04, Qt 5.15.18).
- qmake: see below.
QMake version 3.1
Using Qt version 5.15.18 in /usr/lib/x86_64-linux-gnu
cmake version 4.2.3

## Spike verdict (Task 4)
- `rust-anything analyze .` sees only language-native units (make_fixtures.py -> Python/PyO3 unit); the C++/Qt harness is invisible to it.
- `rust-anything record` requires a `bridge`-made crate (`rust-anything.json`); `bridge . make_fixtures.py` proved the tool only bridges source-language units, not a custom C++ JSONL executable contract.
- Verdict: **golden-file fallback** — `run_golden.py` runs midi_harness over all fixtures/ops; `oracle/golden/*.{input,jsonl}.jsonl` committed as the M1 oracle. Bridge artifacts removed.
