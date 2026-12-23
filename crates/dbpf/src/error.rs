use std::io;

/// Errores al leer o escribir un `.package`.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("error de E/S: {0}")]
    Io(#[from] io::Error),

    #[error("no es un archivo DBPF (firma {0:?})")]
    BadMagic([u8; 4]),

    #[error("versión DBPF no soportada: {major}.{minor} (se espera 2.1)")]
    UnsupportedVersion { major: u32, minor: u32 },

    #[error("índice inválido: {0}")]
    BadIndex(String),

    #[error("el recurso {key} sale del archivo (posición {offset}, tamaño {size}, archivo {file_len})")]
    OutOfBounds {
        key: String,
        offset: u64,
        size: u64,
        file_len: u64,
    },

    #[error("el archivo pasaría de 4 GB, el máximo del formato .package: combiná menos archivos por vez")]
    TooLarge,

    #[error("tipo de compresión desconocido: 0x{0:04X}")]
    UnknownCompression(u16),

    #[error("datos comprimidos inválidos: {0}")]
    BadCompressedData(String),

    #[error("tamaño descomprimido incorrecto: se esperaban {expected} bytes y salieron {actual}")]
    SizeMismatch { expected: u64, actual: u64 },
}

pub type Result<T> = std::result::Result<T, Error>;
