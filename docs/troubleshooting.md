# Troubleshooting log — ปัญหาและการแก้ไขที่เจอระหว่างพัฒนา

> บันทึกจากการทดสอบจริงของเจ้าของโปรเจกต์ (owner smoke test) + การดีบั๊ก
> เรียงตาม milestone สำหรับอ้างอิงตอนแก้งานรอบถัดไป

## M1 — MIDI parser

| ปัญหา | สาเหตุ | การแก้ |
|---|---|---|
| พาร์สไฟล์บางไฟล์หลุด chunk | คิดว่า CP874 ตารางธรรมดา, chunk บางแบบ reuse buffer จน EOF ผิดจุด | ทำตาราง CP874 จากทดสอบจริง (0x80–0xA0 → CP1252 punct ฯลฯ) + guard ต่อ chunk แบบ fail-closed |
| running status ผิด | สมมติว่า invalid status ให้ skip | fail-closed: ถ้า event ไม่ parse ได้ หยุดเลย ไม่เดินต่อเอง |
| เวลา (tick→ms) ไม่ตรงต้นฉบับ | ต้นฉบับใช้ float ทำ `(uint32_t)(msTime * fResolution * fps) * 1000` | port แบบ f32-exact จน diff ตรงทุก case |

## M2 — Song database / codec

| ปัญหา | สาเหตุ | การแก้ |
|---|---|---|
| อ่าน .lyr ได้ข้อความผิด | QTextStream จัดการ lone `\r` เป็นเนื้อหา (ไม่ใช่ line break) | fixture `mixed2.lyr` + ทำตรงพฤติกรรมเดิม |
| path ใน DB หาไม่เจอเมื่อย้าย root | ต้นฉบับเก็บ path เต็ม | rebuild แบบ strip prefix ให้เป็น relative + ทดสอบ stale-guard |
| dotfile `.mid` | file ซ่อนถูกนับ | ข้าม dotfile ตอน rebuild |

## M3 — เสียง (rustysynth + cpal)

| ปัญหา | สาเหตุ | การแก้ |
|---|---|---|
| เปิด stream แล้วเงียบทันที | cpal API: `host_from_id` คืน Result, `Devices` iterator ใช้ได้ครั้งเดียว, default max config ให้ 768000 Hz/32 ch | filter stereo + เลือก rate ใกล้ 48k |
| เสียงแตก/กระตุกบน WSLg | RDP bridge (RDPSink) resample ผิด rate + buffer สั้นไป | บังคับ ALSA `pulse` @44.1 kHz + callback buffer 1000 ms (`RUSTYKARAOKE_BUFFER_MS` ปรับได้) |
| เสียงขาดหายเป็นช่วง ๆ | `/mnt/wslg/pulseaudio.log`: `data_send: send failed sent -1 bytes` — WSLg RDP sink dropout (ข้อจำกัดแพลตฟอร์ม, wslg#684) | ลดผลกระทบด้วย buffer ใหญ่; กรณีเฟรมเวิร์กซีเรียส พิจารณาเล่นผ่านเสียงฝั่ง Windows โดยตรง |
| รัน build ทับตอนเล่นเพลง | cargo กิน CPU ระหว่าง callback | เล่นเพลงทดสอบแบบตามลำพัง ไม่ build พร้อมกัน |

## M4 — GUI (egui)

| ปัญหา | สาเหตุ | การแก้ |
|---|---|---|
| ดับเบิ้ลคลิกเลือกเพลงแล้วไม่เล่น ไม่มีเสียง (2 ชั้น) | สาเหตุ 2 ชั้น: 1) stream ถูก drop ใน `match` arm (`Ok(_stream)=>{}`) 2) thread loop ใช้ `rx.try_recv()` ตรวจ alive ตัวเอง → **กลืนคำสั่ง Play** ใน channel ทุกรอบ | 1) bind stream นอก match (`_stream_keepalive`) 2) ย้ายการตรวจ disconnect ไปใน `pump()` หลัง drain คำสั่งครบ |
| ไม่เห็น control (ปุ่มพัก/เลื่อนเพลง) | ปุ่มถูก render ไว้หลัง list → อยู่ล่างสุดนอกจอ | ย้าย transport ขึ้นบนสุดของ central panel (ใต้ช่องค้นหา) |
| lyric ภาษาไทยแสดงผลไม่ถูกต้อง / canvas ว่าง (3 จุด) | 1) `Shaping::Basic` วางวรรณยุกต์ผิด 2) บั๊กเครื่องหมาย: swash `placement.top` วัดจาก bitmap ลงมาถึง baseline → bitmap_top = baseline_y − top แต่โค้ด **บวก** ทำ glyph ทุกตัวตกลงใต้ขอบ texture → 0 พิกเซล (ยืนยันด้วย headless probe test) 3) UV-crop ซ่อนส่วนที่ยังไม่ร้อง | 1) `Shaping::Advanced` 2) เปลี่ยนเป็นการลบ + เทสต์ `raster_probe` 3) แบบคาราโอเกะ: ข้อความเต็มสีพื้น + ร้องถึงไหนไฮไลต์ทองทับถึงนั่น |
| Enter ไม่เริ่มเพลงจากคีย์บอร์ด | singleline TextEdit ใน egui 0.38 ไม่ drop focus เมื่อกด Enter เงื่อนไข `lost_focus && Enter` จึงไม่มีวันจริง | ใช้ `key_pressed(Enter)` ตรง ๆ + ArrowDown/Up วนเลือกเพลงขณะพิมพ์ |
| mouse hover บนเนื้อร้องทำเสียงสะดุด | egui repaint ร่วมกับ callback buffer 1 s บน WSLg | ยังไม่แก้ — เลือกทาง M5: สลับไป qtbridge-rust (GUI เดิม Qt) |

## กำลังดำเนินการ (M5)

- ศึกษา [qtbridge-rust](https://github.com/qt/qtbridge-rust) เพื่อ reuse โค้ด GUI เดิมของ HandyKaraoke (C++/Qt) ให้ได้หน้าตา/พฤติกรรมตรงต้นฉบับมากที่สุด
- branch ทำงาน: `qtbridge-gui`
