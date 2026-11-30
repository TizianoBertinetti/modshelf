//! Copia de las miniaturas en el disco del sistema (opcional).
//!
//! Con Mods en un disco mecánico, cada miniatura es un salto del cabezal; con la copia, la
//! grilla carga desde el SSD. Se guardan en un solo archivo de datos (se agrega al final) y un
//! índice aparte; si un `.package` cambia de tamaño o fecha, sus miniaturas se vuelven a copiar.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use dbpf::{Package, ResourceKey};
use s4core::Library;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Default, Clone)]
struct FileThumbs {
    size: u64,
    modified: u64,
    /// Clave → (posición en el archivo de datos, largo).
    entries: HashMap<ResourceKey, (u64, u32)>,
}

#[derive(Serialize, Deserialize, Default)]
struct StoreIndex {
    version: u32,
    files: HashMap<String, FileThumbs>,
    /// Bytes del archivo de datos que ya no usa nadie (se compacta cuando son muchos).
    wasted: u64,
}

const STORE_VERSION: u32 = 1;

pub struct ThumbStore {
    data_path: PathBuf,
    index_path: PathBuf,
    index: StoreIndex,
    data: File,
}

/// Lo que ocupa la copia y cuánto falta.
#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    /// Miniaturas que muestra la app (una por ítem).
    pub count: usize,
    pub bytes: u64,
    /// Ya copiadas y al día.
    pub stored: usize,
    pub stored_bytes: u64,
}

/// Miniaturas que usa la interfaz, por archivo: la de cada ítem.
fn wanted(lib: &Library) -> Vec<(usize, Vec<ResourceKey>)> {
    lib.packages
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            let mut keys: Vec<ResourceKey> = p.index.items.iter().filter_map(|it| it.thumbnail).collect();
            keys.sort();
            keys.dedup();
            (!keys.is_empty()).then_some((i, keys))
        })
        .collect()
}

impl ThumbStore {
    pub fn open(dir: &Path, tag: &str) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let data_path = dir.join(format!("miniaturas-{tag}.bin"));
        let index_path = dir.join(format!("miniaturas-{tag}.idx"));
        let data = OpenOptions::new().read(true).append(true).create(true).open(&data_path)?;
        let mut index: StoreIndex = std::fs::read(&index_path)
            .ok()
            .and_then(|b| bincode::deserialize(&b).ok())
            .filter(|i: &StoreIndex| i.version == STORE_VERSION)
            .unwrap_or_default();
        // Un índice que apunta más allá del archivo de datos no sirve (se cortó una escritura).
        let len = data.metadata()?.len();
        if index.files.values().flat_map(|f| f.entries.values()).any(|&(o, l)| o + l as u64 > len) {
            index = StoreIndex::default();
        }
        index.version = STORE_VERSION;
        Ok(ThumbStore { data_path, index_path, index, data })
    }

    /// Borra la copia del disco.
    pub fn remove(dir: &Path, tag: &str) -> u64 {
        let mut freed = 0;
        for ext in ["bin", "idx"] {
            let p = dir.join(format!("miniaturas-{tag}.{ext}"));
            freed += std::fs::metadata(&p).map_or(0, |m| m.len());
            let _ = std::fs::remove_file(p);
        }
        freed
    }

    fn current<'a>(&'a self, lib: &Library, p: usize) -> Option<&'a FileThumbs> {
        let pkg = lib.packages.get(p)?;
        self.index.files.get(&pkg.rel).filter(|f| f.size == pkg.index.size && f.modified == pkg.index.modified)
    }

    /// La miniatura copiada, si está al día con el archivo.
    pub fn get(&mut self, lib: &Library, p: usize, key: &ResourceKey) -> Option<Vec<u8>> {
        let &(off, len) = self.current(lib, p)?.entries.get(key)?;
        let mut buf = vec![0; len as usize];
        self.data.seek(SeekFrom::Start(off)).ok()?;
        self.data.read_exact(&mut buf).ok()?;
        Some(buf)
    }

    /// Cuánto ocuparían las miniaturas (abre el índice de cada archivo, no lee imágenes).
    pub fn estimate(&self, lib: &Library) -> Estimate {
        let mut e = Estimate::default();
        for (p, keys) in wanted(lib) {
            let stored = self.current(lib, p);
            let missing: Vec<&ResourceKey> = keys.iter().filter(|k| !stored.is_some_and(|f| f.entries.contains_key(k))).collect();
            if let Some(f) = stored {
                for k in &keys {
                    if let Some(&(_, l)) = f.entries.get(k) {
                        e.stored += 1;
                        e.stored_bytes += l as u64;
                    }
                }
            }
            e.count += keys.len();
            if missing.is_empty() {
                continue;
            }
            if let Ok(pkg) = Package::open(lib.root.join(&lib.packages[p].rel)) {
                let sizes: HashMap<ResourceKey, u32> = pkg.entries().iter().map(|x| (x.key, x.mem_size)).collect();
                e.bytes += missing.iter().filter_map(|k| sizes.get(k)).map(|&s| s as u64).sum::<u64>();
            }
        }
        e.bytes += e.stored_bytes;
        e
    }

    /// Copia lo que falta. `progress(hechos, total)`; `stop()` corta entre archivos.
    /// Devuelve cuántos archivos se leyeron.
    pub fn sync(&mut self, lib: &Library, progress: &dyn Fn(usize, usize), stop: &dyn Fn() -> bool) -> std::io::Result<usize> {
        // Lo que ya no está en Mods se descarta.
        let live: std::collections::HashSet<&str> = lib.packages.iter().map(|p| p.rel.as_str()).collect();
        let gone: Vec<String> = self.index.files.keys().filter(|r| !live.contains(r.as_str())).cloned().collect();
        for r in gone {
            if let Some(f) = self.index.files.remove(&r) {
                self.index.wasted += f.entries.values().map(|&(_, l)| l as u64).sum::<u64>();
            }
        }
        let todo: Vec<(usize, Vec<ResourceKey>)> = wanted(lib)
            .into_iter()
            .filter(|(p, keys)| !self.current(lib, *p).is_some_and(|f| keys.iter().all(|k| f.entries.contains_key(k))))
            .collect();
        let total = todo.len();
        let mut read = 0;
        let mut last_save = std::time::Instant::now();
        for (n, (p, keys)) in todo.into_iter().enumerate() {
            if stop() {
                break;
            }
            progress(n, total);
            let pkg_file = &lib.packages[p];
            let Ok(mut pkg) = Package::open(lib.root.join(&pkg_file.rel)) else { continue };
            let map: HashMap<ResourceKey, dbpf::IndexEntry> = pkg.entries().iter().map(|e| (e.key, e.clone())).collect();
            let mut entries: Vec<dbpf::IndexEntry> = keys.iter().filter_map(|k| map.get(k).cloned()).collect();
            // En orden de posición: casi secuencial en un disco mecánico.
            entries.sort_by_key(|e| e.offset);
            let mut out = FileThumbs { size: pkg_file.index.size, modified: pkg_file.index.modified, entries: HashMap::new() };
            let mut pos = self.data.seek(SeekFrom::End(0))?;
            for e in entries {
                let Ok(bytes) = pkg.read(&e) else { continue };
                self.data.write_all(&bytes)?;
                out.entries.insert(e.key, (pos, bytes.len() as u32));
                pos += bytes.len() as u64;
            }
            if let Some(old) = self.index.files.insert(pkg_file.rel.clone(), out) {
                self.index.wasted += old.entries.values().map(|&(_, l)| l as u64).sum::<u64>();
            }
            read += 1;
            if last_save.elapsed().as_secs() >= 20 {
                self.save()?;
                last_save = std::time::Instant::now();
            }
        }
        progress(total, total);
        if self.index.wasted > 64 << 20 && self.index.wasted * 3 > self.data.metadata()?.len() {
            self.compact()?;
        }
        self.save()?;
        Ok(read)
    }

    fn save(&mut self) -> std::io::Result<()> {
        self.data.flush()?;
        self.data.sync_data()?;
        let bytes = bincode::serialize(&self.index).map_err(std::io::Error::other)?;
        let tmp = self.index_path.with_extension("idx.tmp");
        std::fs::write(&tmp, bytes)?;
        if std::fs::rename(&tmp, &self.index_path).is_err() {
            std::fs::copy(&tmp, &self.index_path)?;
            std::fs::remove_file(&tmp)?;
        }
        Ok(())
    }

    /// Reescribe el archivo de datos solo con lo que se usa.
    fn compact(&mut self) -> std::io::Result<()> {
        let tmp_path = self.data_path.with_extension("bin.tmp");
        let mut out = File::create(&tmp_path)?;
        let mut pos = 0u64;
        let mut files = std::mem::take(&mut self.index.files);
        for f in files.values_mut() {
            for v in f.entries.values_mut() {
                let mut buf = vec![0; v.1 as usize];
                self.data.seek(SeekFrom::Start(v.0))?;
                self.data.read_exact(&mut buf)?;
                out.write_all(&buf)?;
                v.0 = pos;
                pos += v.1 as u64;
            }
        }
        out.sync_all()?;
        drop(out);
        self.index.files = files;
        self.index.wasted = 0;
        std::fs::rename(&tmp_path, &self.data_path).or_else(|_| {
            std::fs::copy(&tmp_path, &self.data_path)?;
            std::fs::remove_file(&tmp_path)
        })?;
        self.data = OpenOptions::new().read(true).append(true).open(&self.data_path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_serves_and_refreshes_changed_files() {
        let d = std::env::temp_dir().join("modshelf-thumbs");
        let _ = std::fs::remove_dir_all(&d);
        let mods = d.join("Mods");
        std::fs::create_dir_all(&mods).unwrap();
        // Un CASP mínimo no hace falta: se arma la biblioteca a mano con un ítem y su miniatura.
        let key = ResourceKey::new(dbpf::CAS_THUMB_TYPE, 0, 7);
        let mut w = dbpf::PackageWriter::new();
        w.add(dbpf::RawResource::uncompressed(key, b"\xFF\xD8jpeg-1".to_vec()));
        let file = mods.join("a.package");
        w.write_to_path(&file).unwrap();
        let mut lib = s4core::scan(&mods, None, &|_, _| {});
        let item = s4core::Item {
            kind: s4core::ItemKind::Cas,
            name: "x".into(),
            title: "x".into(),
            creator: None,
            body_type: 0,
            age_gender: 0,
            swatches: Vec::new(),
            thumbnail: Some(key),
            resource_count: 1,
            shared_count: 0,
            size: 0,
        };
        lib.packages[0].index.items.push(item.clone());

        let cache = d.join("cache");
        let mut s = ThumbStore::open(&cache, "t").unwrap();
        assert_eq!(s.estimate(&lib).count, 1);
        assert_eq!(s.estimate(&lib).stored, 0);
        assert_eq!(s.sync(&lib, &|_, _| {}, &|| false).unwrap(), 1);
        assert_eq!(s.get(&lib, 0, &key).unwrap(), b"\xFF\xD8jpeg-1");
        // Sin cambios no se vuelve a leer nada, también al reabrir.
        drop(s);
        let mut s = ThumbStore::open(&cache, "t").unwrap();
        assert_eq!(s.sync(&lib, &|_, _| {}, &|| false).unwrap(), 0);
        assert_eq!(s.estimate(&lib).stored, 1);

        // El archivo cambia: la copia vieja deja de servirse hasta volver a copiar.
        let mut w = dbpf::PackageWriter::new();
        w.add(dbpf::RawResource::uncompressed(key, b"\xFF\xD8jpeg-dos".to_vec()));
        w.write_to_path(&file).unwrap();
        let mut lib = s4core::scan(&mods, None, &|_, _| {});
        lib.packages[0].index.items.push(item);
        assert!(s.get(&lib, 0, &key).is_none());
        assert_eq!(s.sync(&lib, &|_, _| {}, &|| false).unwrap(), 1);
        assert_eq!(s.get(&lib, 0, &key).unwrap(), b"\xFF\xD8jpeg-dos");

        assert!(ThumbStore::remove(&cache, "t") > 0);
    }
}
