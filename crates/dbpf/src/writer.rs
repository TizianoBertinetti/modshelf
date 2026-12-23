//! Escritura de `.package`.
//!
//! Los recursos se escriben tal como vienen (normalmente ya comprimidos), así que
//! combinar archivos no requiere descomprimir ni recomprimir nada.

use std::fs::{self, File};
use std::io::{BufWriter, Seek, Write};
use std::path::Path;

use crate::compression::{zlib_compress, Compression};
use crate::error::{Error, Result};
use crate::key::ResourceKey;
use crate::package::{
    IndexEntry, Package, CONST_GROUP, CONST_INSTANCE_HI, CONST_TYPE, HEADER_LEN, MAGIC,
    SIZE_EXTENDED_BIT,
};

/// Un recurso listo para escribir: sus bytes en disco y cómo interpretarlos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawResource {
    pub key: ResourceKey,
    pub data: Vec<u8>,
    pub mem_size: u32,
    pub compression: Compression,
}

impl RawResource {
    /// Recurso nuevo a partir de datos sin comprimir; se guarda comprimido con zlib.
    pub fn compressed(key: ResourceKey, data: &[u8]) -> Self {
        Self {
            key,
            data: zlib_compress(data),
            mem_size: data.len() as u32,
            compression: Compression::Zlib,
        }
    }

    /// Recurso nuevo guardado sin comprimir.
    pub fn uncompressed(key: ResourceKey, data: Vec<u8>) -> Self {
        Self {
            key,
            mem_size: data.len() as u32,
            data,
            compression: Compression::None,
        }
    }

    /// Copia un recurso de un `.package` abierto, sin descomprimirlo.
    pub fn copy_from(package: &mut Package, entry: &IndexEntry) -> Result<Self> {
        Ok(Self {
            key: entry.key,
            data: package.read_raw(entry)?,
            mem_size: entry.mem_size,
            compression: entry.compression,
        })
    }
}

/// Arma un `.package` en memoria (solo el índice; los datos se vuelcan al escribir).
#[derive(Debug, Default)]
pub struct PackageWriter {
    resources: Vec<RawResource>,
}

impl PackageWriter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, resource: RawResource) {
        self.resources.push(resource);
    }

    pub fn len(&self) -> usize {
        self.resources.len()
    }

    pub fn is_empty(&self) -> bool {
        self.resources.is_empty()
    }

    /// Escribe a `path` de forma segura: primero a un archivo temporal al lado y
    /// después lo renombra, para no dejar nunca un `.package` a medio escribir.
    pub fn write_to_path(&self, path: impl AsRef<Path>) -> Result<()> {
        let path = path.as_ref();
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".tmp");
        let tmp = Path::new(&tmp).to_path_buf();
        {
            let mut out = BufWriter::new(File::create(&tmp)?);
            self.write(&mut out)?;
            out.flush()?;
            out.get_ref().sync_all()?;
        }
        fs::rename(&tmp, path)?;
        Ok(())
    }

    /// Escribe el `.package` completo: cabecera, datos e índice.
    pub fn write<W: Write + Seek>(&self, out: &mut W) -> Result<()> {
        out.write_all(&[0u8; HEADER_LEN])?;

        let mut offsets = Vec::with_capacity(self.resources.len());
        let mut pos = HEADER_LEN as u64;
        for res in &self.resources {
            offsets.push(pos);
            let end = end_of(pos, res.data.len())?;
            out.write_all(&res.data)?;
            pos = end;
        }

        let metas: Vec<EntryMeta> = self.resources.iter().map(EntryMeta::from).collect();
        let index = build_index(&metas, &offsets);
        let index_pos = pos;
        end_of(index_pos, index.len())?;
        out.write_all(&index)?;
        write_header(out, metas.len(), index.len(), index_pos)
    }
}

/// Dónde termina un bloque de `len` bytes escrito en `pos`. El formato guarda posiciones de 32 bits
/// (y tamaños de 31): si no entra es un error, porque truncarlas dejaría un archivo corrupto.
fn end_of(pos: u64, len: usize) -> Result<u64> {
    let end = pos + len as u64;
    if end > u64::from(u32::MAX) || len as u64 >= u64::from(SIZE_EXTENDED_BIT) {
        return Err(Error::TooLarge);
    }
    Ok(end)
}

/// Lo que el índice necesita de cada recurso.
struct EntryMeta {
    key: ResourceKey,
    disk_size: u32,
    mem_size: u32,
    compression: Compression,
}

impl From<&RawResource> for EntryMeta {
    fn from(r: &RawResource) -> Self {
        Self { key: r.key, disk_size: r.data.len() as u32, mem_size: r.mem_size, compression: r.compression }
    }
}

fn write_header<W: Write + Seek>(out: &mut W, count: usize, index_len: usize, index_pos: u64) -> Result<()> {
    {
        let mut header = [0u8; HEADER_LEN];
        header[0..4].copy_from_slice(MAGIC);
        header[4..8].copy_from_slice(&2u32.to_le_bytes());
        header[8..12].copy_from_slice(&1u32.to_le_bytes());
        header[36..40].copy_from_slice(&(count as u32).to_le_bytes());
        header[44..48].copy_from_slice(&(index_len as u32).to_le_bytes());
        // Versión menor del índice: 3 en todos los .package de Sims 4.
        header[60..64].copy_from_slice(&3u32.to_le_bytes());
        header[64..68].copy_from_slice(&(index_pos as u32).to_le_bytes());
        out.rewind()?;
        out.write_all(&header)?;
        out.seek(std::io::SeekFrom::End(0))?;
        Ok(())
    }
}

/// Escribe un `.package` recurso por recurso, copiando bytes de otros archivos abiertos,
/// sin tener todo en memoria. Hay que terminar con [`StreamWriter::finish`].
pub struct StreamWriter {
    out: BufWriter<File>,
    offsets: Vec<u64>,
    metas: Vec<EntryMeta>,
    pos: u64,
}

impl StreamWriter {
    pub fn create(dst: &Path) -> Result<Self> {
        let mut out = BufWriter::new(File::create(dst)?);
        out.write_all(&[0u8; HEADER_LEN])?;
        Ok(Self { out, offsets: Vec::new(), metas: Vec::new(), pos: HEADER_LEN as u64 })
    }

    /// Copia un recurso tal cual (sin descomprimir).
    pub fn copy_from(&mut self, src: &mut Package, e: &IndexEntry) -> Result<()> {
        let end = end_of(self.pos, e.disk_size as usize)?;
        let data = src.read_raw(e)?;
        self.offsets.push(self.pos);
        self.out.write_all(&data)?;
        self.pos = end;
        self.metas.push(EntryMeta { key: e.key, disk_size: data.len() as u32, mem_size: e.mem_size, compression: e.compression });
        Ok(())
    }

    /// Agrega un recurso nuevo o modificado.
    pub fn add(&mut self, r: &RawResource) -> Result<()> {
        let end = end_of(self.pos, r.data.len())?;
        self.offsets.push(self.pos);
        self.out.write_all(&r.data)?;
        self.pos = end;
        self.metas.push(EntryMeta { key: r.key, disk_size: r.data.len() as u32, mem_size: r.mem_size, compression: r.compression });
        Ok(())
    }

    pub fn len(&self) -> usize {
        self.metas.len()
    }

    pub fn is_empty(&self) -> bool {
        self.metas.is_empty()
    }

    /// Escribe el índice y la cabecera, y fuerza los datos a disco. Devuelve cuántos recursos hay.
    pub fn finish(mut self) -> Result<usize> {
        let index = build_index(&self.metas, &self.offsets);
        end_of(self.pos, index.len())?;
        self.out.write_all(&index)?;
        write_header(&mut self.out, self.metas.len(), index.len(), self.pos)?;
        self.out.flush()?;
        self.out.get_ref().sync_all()?;
        Ok(self.metas.len())
    }
}

/// Escribe en `dst` una copia de `src` solo con los recursos para los que `keep`
/// devuelve `true`. Las entradas marcadas como borradas se descartan.
/// Devuelve cuántos recursos quedaron.
pub fn copy_filtered(src: &mut Package, mut keep: impl FnMut(&IndexEntry) -> bool, dst: &Path) -> Result<usize> {
    let entries: Vec<IndexEntry> =
        src.entries().iter().filter(|e| e.compression != Compression::Deleted && keep(e)).cloned().collect();
    let mut w = StreamWriter::create(dst)?;
    for e in &entries {
        w.copy_from(src, e)?;
    }
    w.finish()
}
fn build_index(resources: &[EntryMeta], offsets: &[u64]) -> Vec<u8> {
    // Los valores que se repiten en todas las entradas se escriben una sola vez.
    let all_same = |f: &dyn Fn(&EntryMeta) -> u32| -> Option<u32> {
        let first = f(resources.first()?);
        resources.iter().all(|r| f(r) == first).then_some(first)
    };
    let const_type = all_same(&|r| r.key.type_id);
    let const_group = all_same(&|r| r.key.group);
    let const_inst_hi = all_same(&|r| (r.key.instance >> 32) as u32);

    let mut flags = 0;
    let mut buf = Vec::with_capacity(4 + resources.len() * 32);
    let mut header_values = Vec::new();
    for (value, bit) in [(const_type, CONST_TYPE), (const_group, CONST_GROUP), (const_inst_hi, CONST_INSTANCE_HI)] {
        if let Some(v) = value {
            flags |= bit;
            header_values.push(v);
        }
    }
    buf.extend_from_slice(&flags.to_le_bytes());
    for v in header_values {
        buf.extend_from_slice(&v.to_le_bytes());
    }

    for (res, &offset) in resources.iter().zip(offsets) {
        if const_type.is_none() {
            buf.extend_from_slice(&res.key.type_id.to_le_bytes());
        }
        if const_group.is_none() {
            buf.extend_from_slice(&res.key.group.to_le_bytes());
        }
        if const_inst_hi.is_none() {
            buf.extend_from_slice(&((res.key.instance >> 32) as u32).to_le_bytes());
        }
        buf.extend_from_slice(&(res.key.instance as u32).to_le_bytes());
        buf.extend_from_slice(&(offset as u32).to_le_bytes());
        buf.extend_from_slice(&(res.disk_size | SIZE_EXTENDED_BIT).to_le_bytes());
        buf.extend_from_slice(&res.mem_size.to_le_bytes());
        buf.extend_from_slice(&res.compression.to_u16().to_le_bytes());
        buf.extend_from_slice(&1u16.to_le_bytes()); // "committed"
    }
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join("dbpf-tests");
        fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn roundtrip_mixed_keys() {
        let a = ResourceKey::new(0x034A_EECB, 0x8000_0000, 0x0000_0001_0000_0002);
        let b = ResourceKey::new(0x015A_1849, 0, 0xABCD_EF01_2345_6789);
        let body = b"contenido de prueba ".repeat(50);

        let mut w = PackageWriter::new();
        w.add(RawResource::compressed(a, &body));
        w.add(RawResource::uncompressed(b, b"sin comprimir".to_vec()));
        let path = temp_path("roundtrip_mixed.package");
        w.write_to_path(&path).unwrap();

        let mut pkg = Package::open(&path).unwrap();
        let entries = pkg.entries().to_vec();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].key, a);
        assert_eq!(entries[0].compression, Compression::Zlib);
        assert_eq!(entries[1].key, b);
        assert_eq!(pkg.read(&entries[0]).unwrap(), body);
        assert_eq!(pkg.read(&entries[1]).unwrap(), b"sin comprimir");
    }

    #[test]
    fn roundtrip_constant_index_fields() {
        // Mismo tipo, grupo e instancia alta en todo: el índice usa los tres flags.
        let mut w = PackageWriter::new();
        for i in 0..5u64 {
            w.add(RawResource::uncompressed(ResourceKey::new(7, 9, i), vec![i as u8; 10]));
        }
        let path = temp_path("roundtrip_const.package");
        w.write_to_path(&path).unwrap();

        let mut pkg = Package::open(&path).unwrap();
        let entries = pkg.entries().to_vec();
        assert_eq!(entries.len(), 5);
        for (i, e) in entries.iter().enumerate() {
            assert_eq!(e.key, ResourceKey::new(7, 9, i as u64));
            assert_eq!(pkg.read(e).unwrap(), vec![i as u8; 10]);
        }
    }

    #[test]
    fn copy_between_packages_keeps_bytes() {
        let key = ResourceKey::new(1, 2, 3);
        let mut w = PackageWriter::new();
        w.add(RawResource::compressed(key, &[42u8; 1000]));
        let src = temp_path("copy_src.package");
        w.write_to_path(&src).unwrap();

        let mut pkg = Package::open(&src).unwrap();
        let entry = pkg.entries()[0].clone();
        let copied = RawResource::copy_from(&mut pkg, &entry).unwrap();
        let mut w2 = PackageWriter::new();
        w2.add(copied);
        let dst = temp_path("copy_dst.package");
        w2.write_to_path(&dst).unwrap();

        let mut pkg2 = Package::open(&dst).unwrap();
        let e2 = pkg2.entries()[0].clone();
        assert_eq!(pkg2.read_raw(&e2).unwrap(), pkg.read_raw(&entry).unwrap());
        assert_eq!(pkg2.read(&e2).unwrap(), vec![42u8; 1000]);
    }

    #[test]
    fn copy_filtered_drops_resources_and_keeps_bytes() {
        let mut w = PackageWriter::new();
        for i in 0..6u64 {
            w.add(RawResource::compressed(ResourceKey::new(1, 0, i), &vec![i as u8; 300]));
        }
        let src = temp_path("filter_src.package");
        w.write_to_path(&src).unwrap();
        let mut pkg = Package::open(&src).unwrap();
        let dst = temp_path("filter_dst.package");
        let n = copy_filtered(&mut pkg, |e| e.key.instance % 2 == 0, &dst).unwrap();
        assert_eq!(n, 3);
        let mut out = Package::open(&dst).unwrap();
        let entries = out.entries().to_vec();
        assert_eq!(entries.iter().map(|e| e.key.instance).collect::<Vec<_>>(), vec![0, 2, 4]);
        for e in &entries {
            assert_eq!(out.read(e).unwrap(), vec![e.key.instance as u8; 300]);
        }
    }

    #[test]
    fn refuses_to_pass_4_gb() {
        let key = ResourceKey::new(1, 2, 3);
        let res = RawResource::uncompressed(key, vec![7; 100]);
        let src = temp_path("limit_src.package");
        let mut p = PackageWriter::new();
        p.add(res.clone());
        p.write_to_path(&src).unwrap();
        let mut pkg = Package::open(&src).unwrap();
        let entry = pkg.entries()[0].clone();

        // Se simula lo ya escrito moviendo la posición: no hace falta escribir 4 GB.
        let mut w = StreamWriter::create(&temp_path("limit_dst.package")).unwrap();
        w.pos = u64::from(u32::MAX) - 99;
        assert!(matches!(w.add(&res), Err(Error::TooLarge)));
        assert!(matches!(w.copy_from(&mut pkg, &entry), Err(Error::TooLarge)));
        assert!(w.is_empty());
        // El recurso entra justo, pero ya no queda lugar para el índice.
        w.pos -= 1;
        w.add(&res).unwrap();
        assert!(matches!(w.finish(), Err(Error::TooLarge)));
    }

    #[test]
    fn absurd_resource_count_is_an_error() {
        let path = temp_path("absurd_count.package");
        let mut w = PackageWriter::new();
        w.add(RawResource::uncompressed(ResourceKey::new(1, 2, 3), vec![1; 10]));
        w.write_to_path(&path).unwrap();
        let mut data = fs::read(&path).unwrap();
        data[36..40].copy_from_slice(&u32::MAX.to_le_bytes());
        fs::write(&path, data).unwrap();
        assert!(matches!(Package::open(&path), Err(Error::BadIndex(m)) if m.contains("4294967295")));
    }

    #[test]
    fn empty_package_opens() {
        let path = temp_path("empty.package");
        PackageWriter::new().write_to_path(&path).unwrap();
        assert!(Package::open(&path).unwrap().entries().is_empty());
    }

    #[test]
    fn rejects_non_dbpf() {
        let path = temp_path("not_dbpf.package");
        fs::write(&path, vec![0u8; 200]).unwrap();
        assert!(matches!(Package::open(&path), Err(crate::Error::BadMagic(_))));
    }
}
