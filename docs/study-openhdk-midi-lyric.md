# OpenHDK study — MIDI/lyric contracts เทียบกับ RustyKaraoke

> แหล่ง: https://github.com/sc28249782/OpenHDK (สาย modernize ของ HandyKaraoke,
> C++ + FluidSynth/miniaudio) — วันที่ศึกษา 2027-01-02
> เอกสารหลัก: `docs/LYRIC-TIMELINE-CONTRACT.md` (OHK-LYR-030),
> `docs/NCN24-TERMINAL-SUB-PROPOSAL.md` (PR #94),
> `docs/NCN24-CUR-FRAMING-PROPOSAL.md` (PR #96), media-clock handoff contract

## 1. สาระสำคัญของ OpenHDK (จาก contract ที่ accepted)

### 1.1 Lyric timeline (OHK-LYR-030)
- **cue = event fragment จริงจากไฟล์** — ไม่เดา syllable, ไม่แตก fragment ลง note,
  ไม่ insert space, ไม่เดา duration; เวลามาจาก compiled tick + integer µs ของ
  tempo map เต็ม (ห้ามคำนวณซ้ำจาก single BPM)
- display sequence = `Text` / `LineBreak` / `ParagraphBreak` ops ตามลำดับต้นฉบับ;
  ทุก op ของ cue เดียวกันใช้ tick/เวลาของ event นั้นร่วมกัน (ไม่มี sub-cue timing)
- consumer เดินตาม media clock ไม่ใช่ wall time; forward-only (ตำแหน่งย้อน
  ต้อง reset); ปล่อย cue แต่ละอันครั้งเดียวต่อการไล่หน้า; poll ที่ตำแหน่งเดิม
  ไม่ emit ใหม่; ห้ามล็อก/alloc/decode ใน audio callback (publish ตำแหน่ง
  ผ่าน lock-free handoff แยก — MEDIA-CLOCK-HANDOFF-CONTRACT)

### 1.2 KAR track selection
1. **FF 05 (Lyric meta) มาก่อนเสมอ** — ถ้ามีหลาย track ที่มี FF 05 ไม่ว่าง →
   AmbiguousLyricTrack; ถ้ามีอันเดียว → ใช้ FF 05
2. FF 01 (Text meta) ใช้ได้เมื่อ **ไม่มี FF 05 เลย** และ Track Name (`FF 03`)
   ของ track คือ `Words` หรือ `Lyrics` (trim space/tab, fold case)
3. payload ขึ้นต้น `@` = metadata (ไม่ใช่เนื้อร้อง) — `@T` = title ตัวแรก;
   ห้ามเดาแยก title/artist จาก heuristic
4. ห้าม merge FF 01/FF 05, ห้าม merge track หลายภาษา, ห้าม fallback หลัง
   decode ล้ม; `NoLyrics` ไม่ใช่ error (มีดนตรีไม่มีเนื้อร้อง = valid)

### 1.3 Marker semantics (ต่อ profile)
| Profile | กติกา |
|---|---|
| FF 05 lyric | CR/LF/CRLF ใน payload = LineBreak; `/` `\` `@` เป็นตัวอักษรปกติ |
| FF 01 named (`Words`/`Lyrics`) | `/` นำหน้า = LineBreak, `\` นำหน้า = ParagraphBreak (กิน marker ติดกันตามลำดับ), ที่เหลือเป็น text; CR/LF เหมือน FF 05; marker กลางคำเป็น literal |

### 1.4 Text encoding
- เลือก decoder แบบ explicit (`UTF-8` default ของ KAR, `TIS-620` ของ NCN24) —
  ห้ามเดาจาก locale/byte pattern, ห้ามลอง encoding สำรอง, ห้าม replacement char
- TIS-620 ต้อง mapping ตายตัว + reject undefined bytes; C0 ยกเว้น CR/LF/Tab = fail

### 1.5 NCN24 framing (คำตัดสินใจ profile 2 ฉบับ)
- **LYR first-SUB EOF (PR #94)**: byte `0x1A` แรกใน .lyr = logical EOF —
  ตัดทุกอย่างหลังมัน (CRLF ทิ้งซ้ำ ฯลฯ); ต้องหา 4 หัวข้อ terminate ครบภายใน
  prefix; ตัวอักษรหลัง EOF ไม่กิน cursor position และไม่เป็น cue; ตัวอักษรผิด
  ก่อน EOF ยัง fail ตาม offset จริง (อ้าง: MSVC CRT text mode ตีความ Ctrl+Z =
  EOF — เป็นทางเลือก profile ไม่ใช่ข้อกล่าวว่า Qt legacy ทำแบบนี้)
- **CUR optional terminal FF (PR #96)**: ความยาวคู่ = LE u16 words จน EOF;
  ความยาวคี่ต้องลงท้าย `FF` เป๊ะ (ตัด 1 byte ท้ายออก), tail คี่อื่น = reject;
  ห้าม scan หา FF แรก, ห้าม pad, **คำต้อง nondecreasing (เท่ากันก็ได้)**
- สองอย่างนี้ = framing ของ NCN24 เท่านั้น — ห้ามยุบไปรวมกับ decoder กลาง;
  OpenHDK เองยังไม่มี NCN normalizer ในแอป (evidence gate OPEN)

## 2. เทียบกับ RustyKaraoke ปัจจุบัน (branch qtbridge-gui, base M1–M4)

| หัวข้อ | OpenHDK | ของเรา (ตอนนี้) | ประเมิน |
|---|---|---|---|
| เวลา/tick | tempo map เต็ม → integer µs | M1 port ตรงต้นฉบับ (f32 quirk `(u32)(ms*res*fps)*1000`) + tempo events เต็ม | ตรงกันเชิงพฤติกรรมกับ HandyKaraoke เดิม; ถ้าจะ modernize เป็น integer µs ต้องรับผลต่าง quirk |
| KAR selection | FF 05 ก่อน, FF 01 named track สำรอง, `@` = metadata | รับ lyrics จาก parser (FF 05 accumulate + FF 01 ผ่านกติกาต้นฉบับที่ port) — ยังไม่มีทางเลือก explicit-track กับ AmbiguousLyricTrack | กรณี .kar ธรรมดาตรงกัน; ไฟล์แปลก (หลาย track ภาษา) อาจต่าง — ควรเทียบต้นฉบับ HandyKaraoke ก่อนแก้ |
| marker FF 01/05 | ตาราง 1.3 | port LyricsWidget::setLyrics ตรงตัว (ผ่าน golden 8 cases) | ตรงต้นฉบับเดิม = เป้าหมายของเราอยู่แล้ว |
| LYR 0x1A | first-SUB EOF (profile) | ไม่มีการจัดการ SUB — ตรง legacy reader (Qt readAll ไม่จัดการ SUB ชัดเจน); ทดสอบ golden ของเรา pin พฤติกรรมต้นฉบับ | เห็นด้วยที่จะพิจารณาเป็น improvement (2.1 ด้านล่าง) แต่มันเปลี่ยนผล oracle |
| CUR คี่ | ลงท้าย FF เป๊ะ → ตัดทิ้ง; คี่อื่น reject | รับทุก odd tail เป็น (b1, b2=0) — ตรง Utils::readCurFile ต้นฉบับ (byte-exact, oracle ALL_MATCH) | เสี่ยงแถว cursor ปลอม (เช่น tail `FF` → tick 255·res/24) แต่ display ของเราใช้ cursor จับคู่ตัวอักษร → แถวเกินไม่ทำอันตราย; ยังไม่แก้ (รักษา byte-exact) |
| ตำแหน่ง lyric vs นาฬิกา | media clock, forward-only consumer | poll() คำนวณ active syllable จาก cursor ทุก 50 ms — stateless, seek ย้อนแก้เอง | ของเราง่ายกว่าและ seek-safe; ไม่ต้องทำ consumer/queue แบบ OpenHDK |
| อย่าล็อก/alloc ใน audio callback | บังคับ (lock-free handoff) | callback = synth render ล้วน; lyric/text อยู่ฝั่ง pump+GUI | ตรง requirement อยู่แล้ว |

## 3. ข้อเสนอถัดไป (เรียงตามคุณค่า)

1. **NCN real-file ครอบคลุม framing จริง**: รวบรวม .lyr/.cur จริงจาก /mnt/ncn
   ที่มี `0x1A` และ CUR คี่/ลงท้าย FF — วัดว่าของเรา (ที่ตรงต้นฉบับ) แสดงผล
   ต่างจาก OpenHDK ไหมก่อนตัดสินใจเปลี่ยน; อย่าแก้ตาม doc ลอย ๆ โดยไม่มีไฟล์จริง
2. **KAR selection parity test**: ทำ harness เทียบเลือก track เนื้อร้องกับ
   HandyKaraoke เดิมบน .kar จริง (FF 05/FF 01 ปนกัน, หลาย track ภาษา) —
   ใช้รูปแบบเดียวกับ oracle/diff_dump.sh
3. **TIS-620 strictness**: ตรวจว่า codec ของเรา reject undefined byte หรือ
   map เงียบ ๆ (ต้นฉบับ QTextStream เดาได้) — ถ้า map เงียบ ให้เพิ่ม strict
   decoder ไว้ตรวจ (แสดงเตือน) โดยไม่เปลี่ยนพฤติกรรมแสดงผล
4. **CUR odd-tail guard ระดับ display** (ไม่แตะ oracle): กรอง cursor entry
   ที่เกิดจาก odd tail ตอนแสดงผล (หลัง read_cur_file) เช่น ตัด entry สุดท้าย
   ถ้า data คี่และ byte สุดท้ายไม่ใช่คำที่สมเหตุผล — ทำเป็น display-policy ให้
   owner ตัดสินด้วยไฟล์จริง
5. อย่าทำ media-clock consumer/queue แบบ OpenHDK ตอนนี้ — โมเดล recompute
   จาก cursor ของเราเหมาะกับ GUI ที่มี seek; ยืมเฉพาะหลัก "ไม่แตะ audio callback"

## 4. ข้อจำกัดของการศึกษานี้
- ยังไม่ได้อ่าน MEDIA-CLOCK-HANDOFF-CONTRACT ฉบับเต็ม + KARAOKE-LIBRARY-CONTRACT
  (อ่านหัวข้อสรุปจาก README/INDEX แล้ว) — ต่อเมื่อจะทำงานพวก library/catalog
- NCN24 ของ OpenHDK เป็น profile ใหม่ที่เขากำหนดเอง (evidence ยัง OPEN) —
  ใช้เป็นแนวคิด ไม่ใช่สเปกสากลของทุกไฟล์ NCN
