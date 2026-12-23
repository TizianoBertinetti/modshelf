//! Lectura de `.package`: cabecera e índice al abrir, datos bajo demanda.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use crate::compression::{decompress, Compression};
use crate::error::{Error, Result};
use crate::key::ResourceKey;

pub(crate) const HEADER_LEN: usize = 96;
pub(crate) const MAGIC: &[u8; 4] = b"DBPF";

/// Bits de `flags` del índice: valores que se repiten en todas las entradas y se
/// escriben una sola vez al principio.
pub(crate) const CONST_TYPE: u32 = 0x1;
pub(crate) const CONST_GROUP: u32 = 0x2;
pub(crate) const CONST_INSTANCE_HI: u32 = 0x4;

/// En el campo de tamaño de cada entrada, este bit indica que después vienen
/// el tipo de compresión y el campo "committed".
pub(crate) const SIZE_EXTENDED_BIT: u32 = 0x8000_0000;

/// Una fila del índice: dónde está un recurso y cómo está guardado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexEntry {
    pub key: ResourceKey,
    /// Posición de los datos dentro del archivo.
    pub offset: u64,
    /// Bytes que ocupa en el archivo (comprimido).
    pub disk_size: u32,
    /// Bytes que ocupa descomprimido.
    pub mem_size: u32,
    pub compression: Compression,
}

/// Un `.package` abierto para lectura.
#[derive(Debug)]
pub struct Package {
    path: PathBuf,
    file: BufReader<File>,
    file_len: u64,
    entries: Vec<IndexEntry>,
}

fn u32_at(buf: &[u8], pos: usize) -> u32 {
    u32::from_le_bytes(buf[pos..pos + 4].try_into().expect("slice de 4 bytes"))
}

impl Package {
    /// Abre un archivo y lee su cabecera e índice (no lee los recursos).
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let file = File::open(&path)?;
        let file_len = file.metadata()?.len();
        let mut file = BufReader::new(file);

        let mut header = [0u8; HEADER_LEN];
        file.read_exact(&mut header)?;
        let magic: [u8; 4] = header[0..4].try_into().expect("4 bytes");
        if &magic != MAGIC {
            return Err(Error::BadMagic(magic));
        }
        let (major, minor) = (u32_at(&header, 4), u32_at(&header, 8));
        if major != 2 {
            return Err(Error::UnsupportedVersion { major, minor });
        }

        let count = u32_at(&header, 36) as usize;
        let index_size = u32_at(&header, 44) as u64;
        // La posición del índice va en el byte 64; los archivos viejos la ponen en el 40.
        let mut index_pos = u32_at(&header, 64) as u64;
        if index_pos == 0 {
            index_pos = u32_at(&header, 40) as u64;
        }

        let entries = if count == 0 {
            Vec::new()
        } else {
            if index_pos + index_size > file_len {
                return Err(Error::BadIndex(format!(
                    "el índice (posición {index_pos}, tamaño {index_size}) sale del archivo ({file_len} bytes)"
                )));
            }
            file.seek(SeekFrom::Start(index_pos))?;
            let mut index = vec![0u8; index_size as usize];
            file.read_exact(&mut index)?;
            parse_index(&index, count)?
        };

        Ok(Self { path, file, file_len, entries })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn file_len(&self) -> u64 {
        self.file_len
    }

    /// Todas las entradas del índice, en el orden del archivo.
    pub fn entries(&self) -> &[IndexEntry] {
        &self.entries
    }

    /// Lee los bytes del recurso tal como están en el archivo (sin descomprimir).
    pub fn read_raw(&mut self, entry: &IndexEntry) -> Result<Vec<u8>> {
        let size = entry.disk_size as u64;
        if entry.offset + size > self.file_len {
            return Err(Error::OutOfBounds {
                key: entry.key.to_string(),
                offset: entry.offset,
                size,
                file_len: self.file_len,
            });
        }
        self.file.seek(SeekFrom::Start(entry.offset))?;
        let mut buf = vec![0u8; size as usize];
        self.file.read_exact(&mut buf)?;
        Ok(buf)
    }

    /// Lee y descomprime un recurso.
    pub fn read(&mut self, entry: &IndexEntry) -> Result<Vec<u8>> {
        let raw = self.read_raw(entry)?;
        decompress(&raw, entry.compression, entry.mem_size as u64)
    }
}

/// Lee el índice. Formato:
/// `flags:u32`, después los valores constantes que indique `flags`, y por cada entrada
/// `[type] [group] [instance_hi] instance_lo offset size mem_size [compression committed]`.
fn parse_index(buf: &[u8], count: usize) -> Result<Vec<IndexEntry>> {
    let mut pos = 0usize;
    let mut next = || -> Result<u32> {
        if pos + 4 > buf.len() {
            return Err(Error::BadIndex("el índice se corta antes de tiempo".into()));
        }
        let v = u32_at(buf, pos);
        pos += 4;
        Ok(v)
    };

    let flags = next()?;
    let const_type = if flags & CONST_TYPE != 0 { Some(next()?) } else { None };
    let const_group = if flags & CONST_GROUP != 0 { Some(next()?) } else { None };
    let const_inst_hi = if flags & CONST_INSTANCE_HI != 0 { Some(next()?) } else { None };

    // La cantidad sale del archivo: antes de reservar memoria se comprueba que entre en el índice
    // (cada entrada ocupa al menos 16 bytes). Un archivo dañado no puede cerrar la app.
    if count > buf.len() / 16 {
        return Err(Error::BadIndex(format!("dice tener {count} recursos y el índice ocupa {} bytes", buf.len())));
    }
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        let type_id = match const_type {
            Some(v) => v,
            None => next()?,
        };
        let group = match const_group {
            Some(v) => v,
            None => next()?,
        };
        let inst_hi = match const_inst_hi {
            Some(v) => v,
            None => next()?,
        };
        let inst_lo = next()?;
        let offset = next()? as u64;
        let size_field = next()?;
        let mem_size = next()?;

        let disk_size = size_field & !SIZE_EXTENDED_BIT;
        let compression = if size_field & SIZE_EXTENDED_BIT != 0 {
            let packed = next()?;
            Compression::from_u16((packed & 0xFFFF) as u16)?
        } else if disk_size == mem_size {
            Compression::None
        } else {
            Compression::Zlib
        };

        entries.push(IndexEntry {
            key: ResourceKey::new(type_id, group, ((inst_hi as u64) << 32) | inst_lo as u64),
            offset,
            disk_size,
            mem_size,
            compression,
        });
    }
    Ok(entries)
}
