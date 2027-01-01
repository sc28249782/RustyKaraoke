# M5 Plan — qtbridge-rust GUI (spike ก่อน, แล้วตัดสินใจ)

branch: `qtbridge-gui` · ก่อนหน้า: M4 (egui baseline ใช้งานได้บน main)

## เป้าหมายตาม owner
GUI ใหม่ที่ "หน้าตาเหมือนเดิม" ของ HandyKaraoke ให้ได้มากที่สุด, แก้ปัญหา
(1) lyric render/ปาดเนื้อร้องยังไม่ดี (2) mouse hover บนเนื้อร้องทำเสียงสะดุด
โดยศึกษา qtbridge-rust ก่อน (ดู `2027-01-02-qtbridge-rust-study.md`)

## ข้อเท็จจริงที่ยืนยันแล้ว
- GUI เดิม = Qt Widgets + QPainter custom widget (ไม่มี QML)
- qtbridge-rust = QML/Qt Quick เท่านั้น → re-use C++ เดิมตรง ๆ ไม่ได้;
  ต้องเขียน UI ใหม่ใน QML โดย logic เดิม (parser/DB/audio) เป็น Rust คงเดิม
- เครื่อง WSL: Qt 6.10.2 + qt6-base-dev + qt6-declarative-dev +
  qt6-base-private-dev ติดตั้งแล้ว; qmake ต้องใช้จาก /usr/lib/qt6/bin
  (qmake ใน PATH เดิมเป็น Qt 5.15)
- rustc 1.101.0 ≥ ต้องการ 1.88 ✓

## Tasks

### Task 1 — Hello World spike (scratch, ไม่ผูกกับ repo)
- สร้างแอป QML + `#[qobject(Singleton)]` backend จาก crates.io qtbridge
- เกณฑ์: compile ผ่าน + window เปิด + slot จาก QML พิมพ์จาก Rust
- สถานะ: กำลัง build (proc_ecc95b6d504d)

### Task 2 — Spike เหนือ backend จริงของเรา ✅ (2027-01-02)
- `crates/rusty-ui-qml`: SongsModel (QListModel, search 150 แถวแรก) +
  Player singleton (slots คุมเล่น/พัก/seek/bpm/ทรานสโพส, poll() อ่าน
  snapshot ทุก 50 ms → qproperties รวม active lyric line + sweep)
- `qml/Main.qml`: lyric area (base text + gold sweep clipped), transport,
  progress bar, search box (Enter เล่นแถวแรก), ListView Kanit
- **ยืนยันจริง**: พิมพ์ "mild" → Enter → เล่นได้ (RDPSink RUNNING, monitor
  rms 4625), หน้าจอโชว์เนื้อร้องไทย + transport + list ไฮไลต์ถูกแถว
- บทเรียน: reset_unnotified ต้องเป็น no-op, property notify emit เอง,
  ชื่อ slot ห้ามชน qproperty (bpm_by/transpose_by)
- ค้างสำหรับ owner ทดสอบ: hover บนเนื้อร้องสะดุดไหม (QML update แบบ item
  เดียวควรเบากว่า egui), double-click รายการ, ปาดเนื้อร้องเพิ่มเติม (ถ้าต้อง
  แม่นแบบ LyricsWidget เดิม ให้ port cursor-consumption logic ที่เหลือ)

### Task 3 — ตัดสินใจพร้อม owner
- เทียบผล spike กับเป้าหมาย "หน้าตาเหมือนเดิม"
- ถ้า LyricsWidget เดิมซับซ้อนเกินแปลงเป็น QML → เสนอ CXX-Qt
  (mix C++/Rust, Qt Widgets ได้จริง) ให้ owner ยืนยันก่อนไปต่อ

## Gate ของ M5 (เหมือน M4)
- cargo test --workspace + clippy -D warnings + Windows check
- oracle diff ต้องคง ALL_MATCH (โค้ด core/audio ไม่แก้)
- owner ทดสอบ: search, เล่น, ปาดเนื้อร้อง, hover บนเนื้อร้องไม่สะดุดเสียง
