//! Split a WIM into a `.swm` set for FAT32 targets.
//!
//! Usage: `cargo run -p avvio-core --example split_wim -- <install.wim> [part_size_bytes]`
//!
//! Writes `install.swm`, `install2.swm`, … next to the input and removes the
//! oversized original (it cannot live on FAT32 anyway). Default part size is
//! 4094 MiB — just under the FAT32 4 GiB file limit.

use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: {} <install.wim> [part_size_bytes]", args[0]);
        std::process::exit(2);
    }
    let wim = Path::new(&args[1]);
    let part_size = args
        .get(2)
        .map(|s| s.parse::<u64>().expect("part_size_bytes must be a number"))
        .unwrap_or(avvio_core::WIM_SPLIT_SIZE);

    match avvio_core::split_wim_with_part_size(wim, part_size) {
        Ok(parts) => {
            for p in &parts {
                println!("{p}");
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
