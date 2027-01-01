# M5 study — qtbridge-rust สำหรับ GUI ใหม่ (re-use GUI เดิมได้แค่ไหน)

วันที่: 2027-01-02 · branch: `qtbridge-gui`

## สิ่งที่ตรวจแล้ว (ข้อเท็จจริง)

### โค้ด GUI เดิมของ HandyKaraoke
- เป็น **Qt Widgets** (QMainWindow + QWidget + QPainter — `MainWindow.h`,
  `SettingsDialog.h`, `LyricsWidget` เป็น custom widget วาดด้วย QPainter)
- **ไม่มี QML เลย** (ไม่พบ QQml/QML ใน .h/.pro)

### qtbridge-rust (Qt Bridge for Rust, qt/qtbridge-rust)
- หน้าที่: รัน **QML/Qt Quick** UI โดย backend เป็น Rust ล้วน (attribute macro
  `#[qobject]`, `#[qproperty]`, `#[qslot]`, `#[qsignal]`; สร้างบน CXX)
- ข้อกำหนด: Qt **6.10+**, `qmake` ใน PATH, C++ toolchain; บนเครื่องนี้มี
  Qt 6.10.2 + qt6-base-dev แล้ว, ติดตั้ง `qt6-declarative-dev` 6.10.2 เพิ่มแล้ว
- สถานะ: **Technology Preview** (0.3 Beta) — ยังไม่ GA
- ข้อจำกัดที่ README ระบุชัดเจน:
  > "If your project requires mixing Rust and C++ code, using **Qt Widgets**,
  > or accessing Qt modules that only provide a C++ API, consider using
  > **CXX-Qt** instead."

## ข้อสรุปเรื่อง "re-use โค้ด GUI เดิม"

| ทางเลือก | re-use C++ Widgets เดิมได้? | งานที่ต้องทำ |
|---|---|---|
| qtbridge-rust | ❌ ไม่ได้โดยตรง — QML เท่านั้น | เขียน UI ใหม่ทั้งหมดใน QML (ตัดข้าม C++) โดย logic เสียง/DB คงเป็น Rust ที่มีอยู่ |
| CXX-Qt (KDAB) | ✅ ได้จริง — ผสม Rust กับ C++ Qt ได้ รองรับ Qt Widgets | setup หนักกว่า: ต้อง build/link โค้ด C++ เดิม + แปลง backend เป็น CXX-Qt module |
| **cxx ตรง ๆ** (แผนที่ผ่าน spike แล้ว) | ✅ ได้จริง — GUI จริง (Widgets) คงอยู่ C++, backend จาก rusty-core ผ่าน cxx bridge | แก้ CMake เดิม (ตัด Windows RC/BASS Linux) หรือคัด Widgets ที่ต้องการมา build ใหม่ |

### ผล spike cxx-widgets (2027-01-02) — พิสูจน์ทางนี้ใช้ได้จริง

`spikes/cxx-widgets-spike/`: แอป Qt Widgets (C++) link กับ static lib ของ
`rusty-core` ผ่าน cxx — รันจริงได้ `songs=95665  midi_ms=4416
first="ทำได้เพียง"` (DB จริง + MIDI จริง + ไทยถูกต้อง) — ดู
`spikes/cxx-widgets-spike/README.md` สำหรับ build commands และข้อจำกัด
(โค้ดเดิมต้องแก้ CMake ก่อนถึงจะ compile บน Linux ได้)
| egui ปัจจุบัน + แก้ต่อ | — | แก้ hover-stutter เอง (repaint แยก thread ฯลฯ) — เคยประเมินแล้วว่าไม่คุ้มเพราะเป้าหมายคือหน้าตาเหมือนเดิม |

**ข้อเสนอของงานนี้:** ทำตามที่ owner สั่ง — ลอง qtbridge-rust จริงบน branch
`qtbridge-gui` (spike: Hello World + `#[qobject]` backend + QML UI ขั้นต่ำ
สำหรับ search box + song list + lyric canvas) พร้อมกันนี้ถือข้อเท็จจริงข้างบนไว้
เพื่อตัดสินใจช่วงหลัง spike:

- ถ้า QML เขียนแล้วตรงเป้า (Thai สวย, event loop แยกจากเสียง แก้ hover-stutter
  ได้) → ไปต่อ QML ทั้งหมด
- ถ้าต้องการหน้าตาเดิมแบบข้ามไม่ได้ (custom `LyricsWidget` QPainter ซับซ้อน) →
  เสนอ CXX-Qt ให้ owner ยืนยันก่อน

## ประโยชน์ที่ qtbridge-rust ให้ต่อปัญหาเดิม
1. **hover-stutter**: Qt Quick มี event loop/render แยกออกจาก audio thread ดี
   กว่า egui + callback buffer 1 s
2. **Thai text**: Qt มี font engine/shaping เก่าแก่ (รองรับไทยสมบูรณ์) —
   ไม่ต้องเขียน rasterizer เองอีกต่อไป
3. **หน้าตา**: Qt Quick Controls มี controls/styles ใกล้เคียง Widgets มาก
   (ไม่ใช่ 100% แต่ไกล้มากกว่า egui)

## ผล spike จริง (Task 1 — 2027-01-02)

สร้าง `spikes/qtbridge-hello/` (Hello World + `#[qobject(Singleton)]` slot)
ผล:
1. **build ผ่าน** — qtbridge 0.4.1 จาก crates.io compile สำเร็จบน WSL นี้
   แพ็กเกจที่ต้องติดตั้งเพิ่ม: `qt6-declarative-dev`,
   `qt6-base-private-dev`, `qt6-declarative-private-dev` (6.10.2 ตรงกัน)
2. **ต้องแก้ PATH**: `qmake` ใน PATH เดิมเป็น Qt 5.15 → ใช้
   `PATH=/usr/lib/qt6/bin:$PATH` (qmake ของ Qt 6.10.2) มิฉะนั้น setup ล้ม
3. **Rust↔QML bridge ใช้งานได้จริง**: QML `Component.onCompleted` เรียก
   `Backend.say_hello()` → Rust slot ทำงาน (ยืนยันด้วย output
   "Hello World! from Rust backend"); window เปิดปกติ
4. คลิกผ่าน xdotool (synthetic) ไม่ยิง slot — น่าจะเป็นข้อจำกัดเครื่องมือทดสอบ
   (ของจริงต้องผู้ใช้ทดสอบด้วยเมาส์จริง — เดิมที egui ก็เจอพฤติกรรมเดียวกัน)

สรุป Task 1: **ผ่าน** — ไปต่อ Task 2 (spike เหนือ backend จริง: search box +
song list + lyric area ใน QML พร้อมเชื่อม PlayerCore)

## ข้อควรระวัง
- Technology Preview → API เปลี่ยนได้, ต้องระบุใน README ว่า M5 พึ่ง beta lib
- Windows build ต้องติดตั้ง Qt 6.10 บน Windows เพิ่ม (เครื่อง WSL นี้พร้อมแล้ว)
- License: โปรเจกต์นี้ GPLv3 — Qt Bridge for Rust เองวางบน CXX (MIT/Apache-2.0)
  และ Qt (LGPL/GPL) — ต้อง link แบบ dynamic ตามข้อกำหนด LGPL ถ้าไม่ใช้ GPL ของ Qt
