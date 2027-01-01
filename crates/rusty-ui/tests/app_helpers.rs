//! M4 Task 3: pure UI helpers — song list filtering.

use rusty_ui::app::filter_songs;
use rusty_core::songdb::SongRow;

fn row(id: &str, name: &str, artist: &str) -> SongRow {
    SongRow {
        id: id.into(),
        name: name.into(),
        artist: artist.into(),
        keyname: String::new(),
        tempo: 120,
        songtype: "NCN".into(),
        lyrics: String::new(),
        path: format!("{id}.mid"),
    }
}

#[test]
fn empty_query_returns_all() {
    let rows = vec![row("A", "เพลงไทย", "ศิลปิน"), row("B", "Luk Thung", "Artist")];
    assert_eq!(filter_songs(&rows, "").len(), 2);
}

#[test]
fn thai_substring_matches_name_case_insensitively() {
    let rows = vec![row("A", "เพลงไทย", "ศิลปิน"), row("B", "Luk Thung", "Artist")];
    let hits = filter_songs(&rows, "ไทย");
    assert_eq!(hits, vec![0]);
}

#[test]
fn ascii_query_matches_artist_case_insensitively() {
    let rows = vec![row("A", "เพลงไทย", "ศิลปิน"), row("B", "Luk Thung", "My Artist")];
    let hits = filter_songs(&rows, "artist");
    assert_eq!(hits, vec![1]);
}

#[test]
fn no_match_is_empty() {
    let rows = vec![row("A", "เพลงไทย", "ศิลปิน")];
    assert!(filter_songs(&rows, "xyz").is_empty());
}

#[test]
fn config_roundtrip_keeps_soundfont_path() {
    let dir = std::env::temp_dir().join("rk_m4_config");
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("rusty-karaoke.json");
    let mut c = rusty_core::Config::defaults();
    c.soundfont_path = std::path::PathBuf::from("/tmp/somsak.sf2");
    c.save(&p).unwrap();
    let loaded = rusty_core::Config::load(&p).unwrap();
    assert_eq!(loaded.soundfont_path, c.soundfont_path);
}
