# cxx-widgets-spike — reuse โค้ด GUI จริง (cxx bridge)

พิสูจน์ว่าแอป Qt Widgets (สายเดียวกับ GUI เดิมของ HandyKaraoke) เรียก
backend ของเราผลลัพธ์จริงได้ผ่าน [cxx](https://cxx.rs) (ตัวเดียวกับที่
CXX-Qt สร้างขึ้น แต่ไม่ผูกกับ QML) — GUI อยู่ฝั่ง C++ ตามเดิม,
parser/DB มาจาก `rusty-core` (Rust)

ผลรันจริง 2027-01-02 (WSL, Qt 5.15):

```
[cxx-spike] songs= 95665  midi_ms= 4416  first= "ทำได้เพียง"
```

- `songs=` = จำนวนแถวใน `Data/Database.db3` จริง (ของ rebuild ระบบเรา)
- `midi_ms=` = เวลารวมของ `oracle/fixtures/fmt0_ppq96.mid` จาก M1 time math
- `first=` = ชื่อเพลงแถวแรก (TIS-620→UTF-8 ถูกต้อง)

## โครงสร้าง

- `Cargo.toml` + `build.rs` + `src/lib.rs` — crate `rusty_bridge`
  (staticlib) ประกาศ bridge ผ่าน `#[cxx::bridge]`:
  `song_count`, `midi_duration_ms`, `song_title`
- `main.cpp` — Qt Widgets mini-app (QLabel + QPushButton) เรียกฟังก์ชัน
  จาก generated header (`rusty_bridge/src/lib.rs.h`) แล้วโชว์ผล

## Build & run (บน WSL นี้)

```sh
# 1) Rust side -> static lib + generated header
cd spikes/cxx-widgets-spike && cargo build

# 2) C++ Qt side -> link static lib
g++ -std=c++17 -fPIC main.cpp \
  -I target/cxxbridge \
  $(pkg-config --cflags --libs Qt5Widgets Qt5Gui Qt5Core) \
  target/debug/librusty_bridge.a \
  -lpthread -ldl -lm -lgcc_s -lutil \
  -o qt_spike

# 3) run
./qt_spike
```

ข้อสังเกตจาก spike: header ที่ cxx สร้างประกาศ extern-Rust ฟังก์ชันไว้
**นอก namespace** (เรียกเป็นฟรีฟังก์ชัน `::song_count(...)`),
`rust::String` ต้องแปลงด้วย `QString::fromUtf8(data, size)` (ไม่มี
`std::string&` conversion ตรง)

## ข้อจำกัดที่ตรวจแล้ว

- โค้ดเดิม (CMakeLists + .pro) build บน Linux ตรง ๆ ไม่ได้: CMake ล้มที่
  RC compiler (Windows resource) + BASS ฝั่ง Linux มีแค่ `libbass.so`
  (ไม่มี bassmidi/bassfx/bassmix .so ที่โปรเจกต์ต้องใช้) → ถ้าจะ
  compile MainWindow จริงบน Linux ต้องแก้ CMake ตัดส่วน Windows
- ทางเลือกถ้าอยาก reuse จริงทันที: ทำ "MainWindow ใหม่" ที่คัดส่วน
  Widgets ที่ต้องการ (LyricsWidget + SongListWidget + SettingsDialog)
  มาผูกกับ rusty_bridge — เพราะจุดเจ็บเดิมคือ backend ไม่ใช่ UI
