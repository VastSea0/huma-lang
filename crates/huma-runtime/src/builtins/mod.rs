pub mod core;
pub mod json;
pub mod koleksiyon;
pub mod matematik;
pub mod metin;
pub mod regex;

use crate::gc::Gc;
use crate::value::Deger;
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::Path;

pub(crate) const EN_BUYUK_GUVENLI_SAYISAL_KIMLIK: u64 = (1_u64 << 53) - 1;
pub(crate) const EN_FAZLA_DOSYA_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const EN_FAZLA_BUILTIN_OGE: usize = 1_000_000;
pub(crate) const EN_FAZLA_DESEN_BYTES: usize = 1024 * 1024;
pub(crate) const EN_FAZLA_GIRDI_BYTES: usize = 1024 * 1024;
pub(crate) const EN_FAZLA_SAYISAL_ISLEM: usize = 100_000_000;
// AST yorumlayıcısı çağrıları Rust yığını üzerinde yürütür. Bu sınır, hata
// denetimi devreye girmeden önce ev sahibi sürecin yığın taşmasıyla kapanmasını
// önler. Daha derin çağrılar yığın tabanlı VM'de çalıştırılmalıdır.
pub(crate) const INTERPRETER_MAX_CALL_DEPTH: usize = 32;

pub(crate) fn indeks_dogrula(deger: f64, uzunluk: usize, islem: &str) -> Result<usize, String> {
    if !deger.is_finite() || deger < 0.0 || deger.fract() != 0.0 {
        return Err(format!("{islem}: indeks negatif olmayan tamsayı olmalı"));
    }
    if deger >= uzunluk as f64 {
        return Err(format!(
            "{islem}: indeks sınır dışında: {deger} (uzunluk {uzunluk})"
        ));
    }
    Ok(deger as usize)
}

pub(crate) fn yetenek_hatasi(
    capability: crate::capability::Capability,
    operation: &str,
) -> Option<Deger> {
    crate::capability::require(capability, operation)
        .err()
        .map(Deger::Hata)
}

pub(crate) fn read_file_limited(
    path: impl AsRef<Path>,
    operation_name: &str,
) -> Result<Vec<u8>, String> {
    let path = path.as_ref();
    let file = std::fs::File::open(path)
        .map_err(|error| format!("{operation_name}: '{}': {}", path.display(), error))?;
    if let Ok(metadata) = file.metadata() {
        if metadata.len() > EN_FAZLA_DOSYA_BYTES as u64 {
            return Err(format!(
                "{operation_name}: dosya {} baytlık güvenlik sınırını aşıyor",
                EN_FAZLA_DOSYA_BYTES
            ));
        }
    }
    let mut bytes = Vec::new();
    file.take((EN_FAZLA_DOSYA_BYTES as u64) + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("{operation_name}: '{}': {}", path.display(), error))?;
    if bytes.len() > EN_FAZLA_DOSYA_BYTES {
        return Err(format!(
            "{operation_name}: dosya {} baytlık güvenlik sınırını aşıyor",
            EN_FAZLA_DOSYA_BYTES
        ));
    }
    Ok(bytes)
}

pub(crate) fn read_utf8_file_limited(
    path: impl AsRef<Path>,
    operation_name: &str,
) -> Result<String, String> {
    String::from_utf8(read_file_limited(path, operation_name)?)
        .map_err(|error| format!("{operation_name}: dosya geçerli UTF-8 değil: {error}"))
}

pub(crate) struct LimitedBuffer {
    bytes: Vec<u8>,
    limit: usize,
}

pub(crate) struct LimitedText {
    text: String,
    limit: usize,
}

impl LimitedText {
    fn new(limit: usize) -> Self {
        Self {
            text: String::new(),
            limit,
        }
    }
}

impl std::fmt::Write for LimitedText {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let next_size = self
            .text
            .len()
            .checked_add(text.len())
            .ok_or(std::fmt::Error)?;
        if next_size > self.limit {
            return Err(std::fmt::Error);
        }
        self.text.push_str(text);
        Ok(())
    }
}

impl LimitedBuffer {
    fn new(limit: usize) -> Self {
        Self {
            bytes: Vec::new(),
            limit,
        }
    }
}

impl Write for LimitedBuffer {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let next_size = self
            .bytes
            .len()
            .checked_add(buffer.len())
            .ok_or_else(|| io::Error::new(io::ErrorKind::FileTooLarge, "çıktı boyutu taştı"))?;
        if next_size > self.limit {
            return Err(io::Error::new(
                io::ErrorKind::FileTooLarge,
                "çıktı güvenlik sınırını aşıyor",
            ));
        }
        self.bytes.extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(crate) fn json_serialize_limited(
    value: &serde_json::Value,
    pretty: bool,
    operation_name: &str,
) -> Result<String, String> {
    let mut output = LimitedBuffer::new(EN_FAZLA_DOSYA_BYTES);
    let result = if pretty {
        serde_json::to_writer_pretty(&mut output, value)
    } else {
        serde_json::to_writer(&mut output, value)
    };
    result.map_err(|error| format!("{operation_name}: JSON yazılamadı: {error}"))?;
    String::from_utf8(output.bytes)
        .map_err(|error| format!("{operation_name}: JSON çıktısı UTF-8 değil: {error}"))
}

pub(crate) fn display_value_limited(value: &Deger, operation_name: &str) -> Result<String, String> {
    value
        .to_string_limited(EN_FAZLA_DOSYA_BYTES)
        .map_err(|error| format!("{operation_name}: {error}"))
}

pub(crate) fn insert_keyed_value(
    values: &Gc<HashMap<String, Deger>>,
    key: String,
    value: Deger,
    maximum_items: usize,
    operation_name: &str,
) -> Result<(), String> {
    let mut values = values
        .try_borrow_mut()
        .map_err(|_| format!("{operation_name}: hedef kullanımda"))?;
    if !values.contains_key(&key) && values.len() >= maximum_items {
        return Err(format!(
            "{operation_name}: öğe sınırı aşıldı: {}",
            maximum_items
        ));
    }
    values.insert(key, value);
    Ok(())
}

pub(crate) fn get_keyed_value(
    values: &Gc<HashMap<String, Deger>>,
    key: &str,
    operation_name: &str,
) -> Result<Option<Deger>, String> {
    values
        .try_borrow()
        .map_err(|_| format!("{operation_name}: hedef kullanımda"))
        .map(|values| values.get(key).cloned())
}

pub fn varsayilan_global_degiskenler() -> HashMap<String, Deger> {
    let mut globals = HashMap::new();
    core::kayit_et(&mut globals);
    metin::kayit_et(&mut globals);
    matematik::kayit_et(&mut globals);
    koleksiyon::kayit_et(&mut globals);
    json::kayit_et(&mut globals);
    regex::kayit_et(&mut globals);
    globals
}

#[cfg(test)]
mod tests {
    use super::varsayilan_global_degiskenler;

    #[test]
    fn core_builtins_tablosu_calisma_zamaniyla_uyumludur() {
        let globals = varsayilan_global_degiskenler();
        for (name, _) in huma_stdlib::CORE_BUILTINS {
            assert!(
                globals.contains_key(*name),
                "CORE_BUILTINS içindeki '{name}' varsayilan_global_degiskenler içinde yok"
            );
        }
    }
}
