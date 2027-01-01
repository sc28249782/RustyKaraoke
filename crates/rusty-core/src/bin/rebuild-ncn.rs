// one-off: build a fresh Database.db3 from the real NCN tree (M2 rebuild path)
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let db = std::path::PathBuf::from(args.get(1).cloned().unwrap_or_default());
    let ncn = std::path::PathBuf::from(args.get(2).cloned().unwrap_or_default());
    let kar = std::path::PathBuf::from(args.get(3).cloned().unwrap_or_default());
    let dbobj = match rusty_core::songdb::SongDb::open(&db) {
        Ok(d) => d,
        Err(e) => { eprintln!("open: {e}"); std::process::exit(1); }
    };
    let (songs, kars) = dbobj.rebuild_ncn(&db.parent().map(|p| p.to_path_buf()).unwrap_or_default(), &ncn, &kar);
    println!("rebuild done: {songs} NCN songs, {kars} KAR songs");
}
