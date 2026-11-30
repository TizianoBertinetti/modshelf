//! Diagnóstico: muestra los recursos de un .package que no se pueden descomprimir.
use dbpf::{Compression, Package};

fn main() {
    let path = std::env::args().nth(1).expect("ruta");
    let mut pkg = Package::open(&path).unwrap();
    let entries = pkg.entries().to_vec();
    for e in &entries {
        if let Err(err) = pkg.read(e) {
            let raw = pkg.read_raw(e).unwrap();
            println!("{} {:?} disk={} mem={} off={} err={err}", e.key, e.compression, e.disk_size, e.mem_size, e.offset);
            println!("  head: {:02X?}", &raw[..raw.len().min(16)]);
            println!("  tail: {:02X?}", &raw[raw.len().saturating_sub(16)..]);
            if e.compression == Compression::Zlib {
                let mut d = flate2::Decompress::new(true);
                let mut out = vec![0u8; e.mem_size as usize + 1024];
                let st = d.decompress(&raw, &mut out, flate2::FlushDecompress::Finish);
                println!("  manual: {:?} in={} out={}", st, d.total_in(), d.total_out());
            }
            // ¿Hay otras entradas que se solapen con esta?
            for o in &entries {
                if o.key != e.key && o.offset < e.offset + e.disk_size as u64 && e.offset < o.offset + o.disk_size as u64 {
                    println!("  solapa con {} off={} disk={}", o.key, o.offset, o.disk_size);
                }
            }
            let dups = entries.iter().filter(|o| o.key == e.key).count();
            println!("  entradas con la misma clave: {dups}");
        }
    }
}
