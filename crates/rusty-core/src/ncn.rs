//! Port of the original NCN handling: Utils::readCurFile/readLyrics and
//! SongDatabase's static path derivation (SongDatabase.cpp lines 132-186).
//! Oracle-gated byte-for-byte (golden song_cur_lyr).

use std::path::{Path, PathBuf};

use crate::parser::decode_tis620;

/// Qt path form: the original saw QString paths with forward slashes on every
/// platform. Normalize backslashes to '/' at the port boundary so Windows
/// PathBuf forms behave identically to the pinned oracle.
pub fn as_qpath(p: impl AsRef<std::ffi::OsStr>) -> String {
    p.as_ref().to_string_lossy().replace('\\', "/")
}

/// QTextStream::readLine semantics: a line ends at '\n' only; a '\r'
/// immediately before the '\n' is stripped from the line content; a lone '\r'
/// is an ordinary character inside the line (pinned by the mixed2.lyr golden:
/// "AAA\rBBB\rCCC" is ONE line). The last unterminated line is returned too,
/// matching readLine's EOF behavior.
pub fn qt_read_lines(s: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for c in s.chars() {
        if c == '\n' {
            if cur.ends_with('\r') {
                cur.pop();
            }
            lines.push(std::mem::take(&mut cur));
        } else {
            cur.push(c);
        }
    }
    lines.push(cur);
    lines
}

/// Utils::readCurFile: little-endian u16 pairs; tick = (b1 + b2<<8) * resolution / 24
/// (integer truncation). An odd trailing byte still yields an entry with b2 = 0
/// (the original initializes both locals per loop iteration).
pub fn read_cur_file(data: &[u8], resolution: u32) -> Vec<i64> {
    let mut curs = Vec::new();
    let mut i = 0;
    while i < data.len() {
        let b1 = data[i] as i64;
        let b2 = if i + 1 < data.len() { data[i + 1] as i64 } else { 0 };
        curs.push((b1 + (b2 << 8)) * resolution as i64 / 24);
        i += 2;
    }
    curs
}

/// QTextStream::readLine terminator rules: a line ends at \n, \r, or \r\n and
/// the terminator is consumed. `read_lyrics` skips the first 4 lines and
/// returns the rest verbatim (decoded TIS-620).
fn skip_lines(decoded: &str, n: usize) -> &str {
    let mut rest = decoded;
    for _ in 0..n {
        // \r\n counts as one terminator: cutting past the \n consumes both.
        let cut = match rest.find('\n') {
            Some(i) => i + 1,
            None => match rest.find('\r') {
                Some(i) => i + 1,
                None => return "", // EOF: readLine() returns ""
            },
        };
        rest = &rest[cut..];
    }
    rest
}

/// Utils::readLyrics: TIS-620 decode, skip the 4 header lines, keep the rest.
pub fn read_lyrics(data: &[u8]) -> String {
    let decoded = decode_tis620(data);
    skip_lines(&decoded, 4).to_string()
}

/// One Qt `replace(len-4, 4, ext)` step: swap the LAST FOUR QChars when the
/// string is long enough (mirrors QString::replace, which does nothing when
/// the position is out of range).
fn swap_ext(s: &str, ext: &str) -> String {
    if s.chars().count() >= 4 {
        let split = s.char_indices().rev().nth(3).map(|(i, _)| i).unwrap_or(0);
        format!("{}{}", &s[..split], ext)
    } else {
        s.to_string()
    }
}

fn find_existing_variants(base: &Path, mid: &Path, subdir: &str, exts: [&str; 3]) -> Option<PathBuf> {
    let as_str = as_qpath(mid);
    // QString::replace replaces ALL occurrences.
    let redirected = as_str.replace("/Song/", subdir);
    for ext in exts {
        let candidate = swap_ext(&redirected, ext);
        let candidate_path = Path::new(&candidate);
        let to_check = if candidate_path.is_absolute() {
            candidate_path.to_path_buf()
        } else {
            base.join(&candidate)
        };
        if to_check.exists() {
            return Some(PathBuf::from(candidate));
        }
    }
    None
}

/// SongDatabase::getCurFilePath — /Song/ -> /Cursor/, extensions .CUR/.cur/.Cur.
pub fn get_cur_file_path(mid: &Path, base: &Path) -> Option<PathBuf> {
    find_existing_variants(base, mid, "/Cursor/", [".CUR", ".cur", ".Cur"])
}

/// SongDatabase::getLyrFilePath — /Song/ -> /Lyrics/, extensions .LYR/.lyr/.Lyr.
pub fn get_lyr_file_path(mid: &Path, base: &Path) -> Option<PathBuf> {
    find_existing_variants(base, mid, "/Lyrics/", [".LYR", ".lyr", ".Lyr"])
}

/// SongDatabase::isNCNPath — Cursor/, Lyrics/ and Song/ must exist under dir.
pub fn is_ncn_path(dir: &Path) -> bool {
    ["Cursor", "Lyrics", "Song"]
        .iter()
        .all(|sub| dir.join(sub).exists())
}
