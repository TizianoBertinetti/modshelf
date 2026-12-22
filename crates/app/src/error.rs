//! Errores tipados y helpers compartidos para comandos e IPC de Modshelf.

use serde::Serialize;
use std::sync::{Mutex, MutexGuard};
use thiserror::Error;

/// Error unificado del backend de Modshelf.
///
/// Se serializa como texto legible para mantener compatibilidad con los
/// comandos Tauri consumidos por el frontend.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Message(String),
    #[error("Error interno: el bloqueo del estado quedó inconsistente")]
    LockPoisoned,
    #[error("{0}")]
    Edit(#[from] s4core::edit::EditError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
}

impl Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        // Todo error que llega a la interfaz pasa por acá: queda también en el registro local.
        let text = self.to_string();
        crate::log::error(&text);
        serializer.serialize_str(&text)
    }
}

impl From<String> for AppError {
    fn from(value: String) -> Self {
        Self::Message(value)
    }
}

impl From<&str> for AppError {
    fn from(value: &str) -> Self {
        Self::Message(value.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

/// Adquiere un `Mutex` sin hacer `unwrap()` ni propagar panics silenciosos.
pub fn lock<T>(mutex: &Mutex<T>) -> AppResult<MutexGuard<'_, T>> {
    mutex.lock().map_err(|_| AppError::LockPoisoned)
}

/// Ejecuta trabajo bloqueante de I/O o Win32 fuera del runtime async de Tauri.
pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> AppResult<T> + Send + 'static,
) -> AppResult<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| AppError::Message(format!("La tarea en segundo plano falló: {e}")))?
}
