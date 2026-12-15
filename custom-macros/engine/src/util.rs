//! Pequenos utilitários para a API do Windows.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

/// String UTF-16 terminada em zero.
pub fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// Copia `s` para um buffer UTF-16 de tamanho fixo, truncando e terminando em zero.
pub fn copy_wide(dst: &mut [u16], s: &str) {
    let max = dst.len().saturating_sub(1);
    let mut n = 0;
    for (slot, c) in dst.iter_mut().zip(s.encode_utf16().take(max)) {
        *slot = c;
        n += 1;
    }
    if let Some(end) = dst.get_mut(n) {
        *end = 0;
    }
}
