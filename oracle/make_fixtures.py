#!/usr/bin/env python3
"""Generate MIDI fixtures for the M1 oracle (stdlib only).

Fixtures pin, per the plan's Review Focus:
- running status + varlen > 0x7F           -> fmt0_ppq96.mid
- TIS-620 lyric bytes (FF 05 path)         -> fmt0_ppq96.mid (incl. 0x98 codec-gap byte)
- KARA text path (@T/@I skipped, \\ / line markers, Words track name)
- UTF-8 lyric bytes                        -> utf8.mid
- SMPTE division                           -> smpte.mid
- multi-tempo map                          -> multi_tempo.mid
- invalid inputs                           -> empty.mid, truncated.mid
"""
import os

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fixtures")


def varlen(n):
    if n == 0:
        return b"\x00"
    out = bytearray()
    while n:
        out.insert(0, (n & 0x7F) | (0x80 if len(out) else 0))
        n >>= 7
    return bytes(out)


def chunk(name, payload):
    return name + len(payload).to_bytes(4, "big") + payload


def meta(num, data, delta=0):
    return varlen(delta) + bytes([0xFF, num]) + varlen(len(data)) + data


def track(events):
    return chunk(b"MTrk", b"".join(events))


def header(fmt, ntracks, division):
    return chunk(b"MThd", bytes([0, fmt]) + ntracks.to_bytes(2, "big") + division)


def note_off(chan, note, delta):     # 0x80
    return varlen(delta) + bytes([0x80 | chan, note, 0x40])


def note_on(chan, note, vel, delta):
    return varlen(delta) + bytes([0x90 | chan, note, vel])


def controller(chan, num, val, delta):
    return varlen(delta) + bytes([0xB0 | chan, num, val])


def program_change(chan, prog, delta):
    return varlen(delta) + bytes([0xC0 | chan, prog])


def pitch_bend(chan, lsb, msb, delta):
    return varlen(delta) + bytes([0xE0 | chan, lsb, msb])


TIS = "¡ÃÐàÃ×Í§ÊËÃéÍÂ".encode("latin-1") + bytes([0x98])  # TIS-620 bytes incl. codec-gap 0x98
UTF8 = "สวัสดีครับ".encode("utf-8")


def ev0096():
    """Track used by fmt0_ppq96 / utf8: tempo+timesig+name, notes with running
    status and a varlen delta > 127, controller/program/pitchbend, lyrics."""
    evs = [
        meta(0x51, (500000).to_bytes(3, "big")),            # 120 bpm
        meta(0x58, bytes([4, 2, 24, 8])),                    # 4/4
        meta(0x03, b"Test"),                                 # track name
        note_on(0, 0x3C, 0x64, 96),
        varlen(96) + bytes([0x3C, 0x00]),                    # running status: 0x90, vel 0 -> NoteOff
        note_on(0, 0x40, 0x7F, 192),
        varlen(128) + bytes([0x40, 0x00]),                   # varlen delta 128, running status NoteOff
        note_on(0, 0x41, 0x64, 0),                           # zero delta
        note_off(0, 0x41, 240),
        controller(0, 7, 0x64, 0),
        program_change(0, 0, 0),
        pitch_bend(0, 0x00, 0x40, 0),                        # center bend
        meta(0x05, TIS, delta=96),                           # FF 05 lyrics, TIS-620
        meta(0x2F, b"", delta=0),                            # end of track
    ]
    return evs


def write(name, data):
    path = os.path.join(OUT, name)
    with open(path, "wb") as f:
        f.write(data)


def main():
    os.makedirs(OUT, exist_ok=True)

    # invalid inputs
    write("empty.mid", b"")
    write("truncated.mid", header(0, 1, (96).to_bytes(2, "big")))  # header, no MTrk chunk

    # fmt0, PPQ 96, TIS-620 lyrics on FF 05 path
    write("fmt0_ppq96.mid", header(0, 1, (96).to_bytes(2, "big")) + track(ev0096()))

    # same but UTF-8 lyrics
    evs = ev0096()
    evs[-2] = meta(0x05, UTF8, delta=96)
    write("utf8.mid", header(0, 1, (96).to_bytes(2, "big")) + track(evs))

    # fmt1 kar: track0 = tempo, track1 named "Words" with FF 01 text path
    t0 = [
        meta(0x51, (600000).to_bytes(3, "big")),             # 100 bpm
        meta(0x58, bytes([4, 2, 24, 8])),
    ]
    t1 = [
        meta(0x03, b"Words"),
        meta(0x01, b"@T Kar Fixture", delta=96),             # skipped (@ prefix)
        meta(0x01, b"@I Some info", delta=0),                # skipped (@ prefix)
        meta(0x01, TIS[:8] + bytes([0x85]), delta=96),       # TIS-620 syllables + codec-gap byte
        # every undefined/defined 0x80-0xA0 slot + undefined 0xDB-0xFF slots,
        # all through the locale codec path — pins the full TIS-620 table
        meta(0x01, bytes(range(0x80, 0xA1)) + bytes(range(0xDB, 0x100)), delta=0),
        meta(0x01, b"/", delta=192),                         # line marker
        meta(0x01, b"OK", delta=96),
        meta(0x01, b"\\", delta=0),                          # line marker
        meta(0x2F, b""),
    ]
    write("fmt1_kar.mid", header(1, 2, (96).to_bytes(2, "big")) + track(t0) + track(t1))

    # SMPTE-30 division: 0xE2 = -30 (SMPTE30), fps byte 30
    smpte_evs = [
        note_on(0, 0x3C, 0x64, 30),
        note_off(0, 0x3C, 30),
        meta(0x51, (500000).to_bytes(3, "big"), delta=0),    # tempo present but unused in SMPTE time math
        meta(0x2F, b""),
    ]
    write("smpte.mid", header(0, 1, bytes([0xE2, 30])) + track(smpte_evs))

    # multi-tempo: 120 -> 90 at tick 384 on track0; notes on track1
    t0 = [
        meta(0x51, (500000).to_bytes(3, "big")),
        meta(0x51, (666666).to_bytes(3, "big"), delta=384),  # ~90 bpm
        meta(0x2F, b""),
    ]
    t1 = [
        note_on(1, 0x43, 0x64, 0),
        note_off(1, 0x43, 480),
        meta(0x2F, b""),
    ]
    write("multi_tempo.mid", header(1, 2, (96).to_bytes(2, "big")) + track(t0) + track(t1))

    # beyond-EOF chunk: header claims 2 tracks but the file ends after track0.
    # Original: reused chunkID buffer retains "MTrk" -> read() returns true;
    # the parse loop is skipped by atEnd. Pins the buffer-reuse semantics.
    bt0 = [
        meta(0x51, (500000).to_bytes(3, "big")),
        meta(0x2F, b""),
    ]
    write("beyond_eof.mid", header(1, 2, (96).to_bytes(2, "big")) + track(bt0))

    make_ncn_and_kar()

    print("fixtures written to", OUT)


# --------------------------------------------------------------- M2: NCN/KAR

def tis_encode(s: str) -> bytes:
    """Unicode -> TIS-620 bytes, inverse of the oracle-pinned Qt table."""
    out = bytearray()
    for ch in s:
        cp = ord(ch)
        if cp < 0x80:
            out.append(cp)
        elif 0x0E01 <= cp <= 0x0E3A:
            out.append(0xA1 + (cp - 0x0E01))
        elif cp == 0x0E3F:
            out.append(0xDF)
        elif 0x0E40 <= cp <= 0x0E5B:
            out.append(0xE0 + (cp - 0x0E40))
        else:
            raise ValueError(f"cannot encode {ch!r} (U+{cp:04X}) to TIS-620")
    return bytes(out)


def song_mid(micros: int) -> bytes:
    """Minimal fmt0 MIDI: tempo + 2 notes + EOT (used for NCN/KAR song files)."""
    evs = [
        meta(0x51, micros.to_bytes(3, "big")),
        note_on(0, 0x3C, 0x64, 96),
        note_off(0, 0x3C, 96),
        meta(0x2F, b""),
    ]
    return header(0, 1, (96).to_bytes(2, "big")) + track(evs)


def make_ncn_and_kar():
    import struct
    ncn = os.path.join(OUT, "ncn")
    kar = os.path.join(OUT, "kar")
    for sub in ("Song", "Cursor", "Lyrics"):
        os.makedirs(os.path.join(ncn, sub), exist_ok=True)
    os.makedirs(kar, exist_ok=True)

    def wf(rel, data):
        with open(os.path.join(ncn, rel), "wb") as f:
            f.write(data)

    # 12345: complete NCN song (bpm 120), .CUR with an odd trailing byte
    wf("Song/12345.mid", song_mid(500000))
    wf("Cursor/12345.CUR", struct.pack("<4H", 10, 24, 200, 7) + bytes([7]))
    lyr = tis_encode("เพลงทดสอบ") + b"\n" + tis_encode("นักร้องตัวอย่าง") + b"\n" \
        + tis_encode("C") + b"\n" + b"\n" \
        + tis_encode("บรรทัดร้องหนึ่ง") + b"\n" \
        + tis_encode("บรรทัดร้องสอง") + b"\n" \
        + tis_encode("บรรทัดร้องสาม") + b"\n" \
        + tis_encode("บรรทัดร้องสี่") + b"\n"
    wf("Lyrics/12345.LYR", lyr)

    # alt: lowercase .cur/.lyr variants (empty payloads — existence-only pins)
    wf("Song/alt.mid", song_mid(500000))
    wf("Cursor/alt.cur", b"")
    wf("Lyrics/alt.lyr", lyr)

    # alt2: mixed-case .Cur (existence pin; no .lyr variant -> lyr miss)
    wf("Song/alt2.mid", song_mid(500000))
    wf("Cursor/alt2.Cur", b"")

    # bad: truncated midi -> firstBpm 0 -> insertNCN false
    # (bad.CUR/bad.LYR exist so the failure lands on the bpm gate specifically)
    wf("Song/bad.mid", song_mid(500000)[:14])
    wf("Cursor/bad.CUR", struct.pack("<2H", 10, 24))
    wf("Lyrics/bad.LYR", tis_encode("เพลงเสีย") + b"\n" + tis_encode("ศิลปิน") + b"\n"
       + b"\n" + b"\n" + tis_encode("บรรทัดร้อง") + b"\n")

    # short: fewer than 4 lyric lines -> readLine() on EOF returns ""
    short = tis_encode("เพลงสั้น") + b"\n" + tis_encode("ศิลปิน") + b"\n" + b"\n" + b"\n"
    wf("Lyrics/short.lyr", short)

    # crlf: CRLF line endings -> QTextStream::readLine strips \r\n
    crlf = tis_encode("เพลงซีอาร์แอลเอฟ") + b"\r\n" + tis_encode("ศิลปิน") + b"\r\n" \
        + b"\r\n" + b"\r\n" \
        + tis_encode("ทดสอบซีอาร์แอลเอฟ") + b"\r\n"
    wf("Lyrics/crlf.lyr", crlf)

    # mixed: LF, lone CR, CRLF and LF in one file -> pins readLine's
    # earliest-terminator rule (Qt consumes "a\r" then "b\r\n" as two lines)
    mixed = tis_encode("เพลงผสม") + b"\n" + tis_encode("ศิลปิน") + b"\r" + b"\n\r\n" \
        + tis_encode("บรรทัดหนึ่ง") + b"\n" + tis_encode("บรรทัดสอง") + b"\r\n" \
        + tis_encode("บรรทัดสาม") + b"\n"
    wf("Lyrics/mixed.lyr", mixed)

    # mixed2: lone \r inside a line followed later by \n — Qt readLine ends
    # the line at the EARLIEST terminator ("AAA\r" then "BB\r\n"), the naive
    # find('\n') rule would swallow "BB" into line 1. Six lines so the
    # readLyrics remainder differs between the two rules ("EEE\nFFF\n").
    mixed2 = b"AAA\rBBB\rCCC\nDDD\nEEE\nFFF\nGGG\n"
    wf("Lyrics/mixed2.lyr", mixed2)

    # kar: multi-dot filename + non-integer first tempo (618927 us -> 96.945 -> 96)
    with open(os.path.join(kar, "song name.v2.kar"), "wb") as f:
        evs = [
            meta(0x51, (618927).to_bytes(3, "big")),
            meta(0x05, "ชื่อเพลงคาราโอเกะ".encode("utf-8"), delta=96),
            note_on(0, 0x3C, 0x64, 96),
            note_off(0, 0x3C, 96),
            meta(0x2F, b""),
        ]
        f.write(header(0, 1, (96).to_bytes(2, "big")) + track(evs))


if __name__ == "__main__":
    main()
