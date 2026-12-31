//! CLI: import an existing HandyKaraoke Database.db3 into place.
//! Usage: import-db <source.db3> [dest]

use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let source = match args.get(1) {
        Some(s) => PathBuf::from(s),
        None => {
            eprintln!("usage: import-db <source.db3> [dest]");
            std::process::exit(2);
        }
    };
    let dest = match args.get(2) {
        Some(d) => PathBuf::from(d),
        None => {
            let cfg = rusty_core::config::Config::load(Path::new("rusty-karaoke.json"))
                .unwrap_or_else(|_| rusty_core::config::Config::defaults());
            cfg.database_path.clone()
        }
    };
    match rusty_core::import::import_database(&source, &dest) {
        Ok(count) => println!("imported {count} songs into {}", dest.display()),
        Err(e) => {
            eprintln!("import failed: {e}");
            std::process::exit(1);
        }
    }
}
