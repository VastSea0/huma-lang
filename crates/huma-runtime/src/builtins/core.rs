use super::{
    yetenek_hatasi, EN_BUYUK_GUVENLI_SAYISAL_KIMLIK, EN_FAZLA_BUILTIN_OGE, EN_FAZLA_GIRDI_BYTES,
};
use crate::gc::Gc;
use crate::value::Deger;
use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{self, BufRead, Read, Write};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub(crate) fn kayit_et(globals: &mut HashMap<String, Deger>) {
    globals.insert("boş".to_string(), Deger::Bos);

    globals.insert("Boş".to_string(), Deger::Bos);

    globals.insert(
        "uzunluk".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(value)] => Deger::Sayi(value.chars().count() as f64),
            [Deger::Bayt(value)] => Deger::Sayi(value.len() as f64),
            [Deger::Liste(value)] => match value.try_borrow() {
                Ok(value) => Deger::Sayi(value.len() as f64),
                Err(_) => Deger::Hata("uzunluk: liste kullanımda".to_string()),
            },
            [Deger::Sozluk(value)] => match value.try_borrow() {
                Ok(value) => Deger::Sayi(value.len() as f64),
                Err(_) => Deger::Hata("uzunluk: sözlük kullanımda".to_string()),
            },
            [other] => Deger::Hata(format!(
                "uzunluk: metin, bayt, liste veya sözlük bekleniyordu; {} geldi",
                other
            )),
            _ => Deger::Hata(format!(
                "uzunluk: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "oku".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let prompt = match args.as_slice() {
                [] => None,
                [Deger::Metin(prompt)] if prompt.len() <= 4096 => Some(prompt),
                [Deger::Metin(_)] => {
                    return Deger::Hata("oku: istem 4096 baytı aşamaz".to_string())
                }
                [other] => {
                    return Deger::Hata(format!("oku: istem metin olmalıdır; {} geldi", other))
                }
                _ => {
                    return Deger::Hata(format!(
                        "oku: 0 veya 1 argüman bekleniyordu; {} geldi",
                        args.len()
                    ))
                }
            };
            if let Some(prompt) = prompt {
                print!("{}", prompt);
                if let Err(error) = io::stdout().flush() {
                    return Deger::Hata(format!("oku: istem yazılamadı: {error}"));
                }
            }
            let mut input = String::new();
            let stdin = io::stdin();
            let mut limited = stdin.lock().take((EN_FAZLA_GIRDI_BYTES as u64) + 1);
            match limited.read_line(&mut input) {
                Ok(_) if input.len() <= EN_FAZLA_GIRDI_BYTES => {
                    Deger::Metin(input.trim_end_matches(['\r', '\n']).to_string())
                }
                Ok(_) => Deger::Hata(format!(
                    "oku: girdi {} bayt sınırını aşıyor",
                    EN_FAZLA_GIRDI_BYTES
                )),
                Err(error) => Deger::Hata(format!("oku: girdi okunamadı: {error}")),
            }
        }),
    );

    globals.insert(
        "uyut".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Sayi(ms)]
                if ms.is_finite() && *ms >= 0.0 && ms.fract() == 0.0 && *ms <= 60_000.0 =>
            {
                if *ms != 0.0 {
                    thread::sleep(Duration::from_millis(*ms as u64));
                }
                Deger::Bos
            }
            [Deger::Sayi(_)] => Deger::Hata(
                "uyut: milisaniye 0..60000 aralığında negatif olmayan bir tamsayı olmalıdır"
                    .to_string(),
            ),
            [other] => Deger::Hata(format!("uyut: sayı bekleniyordu; {} geldi", other)),
            _ => Deger::Hata(format!(
                "uyut: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "zaman".to_string(),
        Deger::DahiliFonksiyon(|args| {
            if !args.is_empty() {
                return Deger::Hata(format!(
                    "zaman: argüman beklenmiyordu; {} geldi",
                    args.len()
                ));
            }
            match SystemTime::now().duration_since(UNIX_EPOCH) {
                Ok(duration) => Deger::Sayi(duration.as_secs_f64()),
                Err(error) => Deger::Hata(format!("zaman: sistem saati hatası: {}", error)),
            }
        }),
    );

    globals.insert(
        "ortam_değişkeni".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(anahtar)] => {
                if let Some(error) =
                    yetenek_hatasi(crate::capability::Capability::Process, "ortam_değişkeni")
                {
                    return error;
                }
                match std::env::var(anahtar) {
                    Ok(value) => Deger::Metin(value),
                    Err(std::env::VarError::NotPresent) => Deger::Bos,
                    Err(error) => Deger::Hata(format!(
                        "ortam_değişkeni: '{}' okunamadı: {}",
                        anahtar, error
                    )),
                }
            }
            [other] => Deger::Hata(format!(
                "ortam_değişkeni: metin anahtar bekleniyordu; {} geldi",
                other
            )),
            _ => Deger::Hata(format!(
                "ortam_değişkeni: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "tipi".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [value] => match value {
                Deger::Sayi(_) => Deger::Metin("sayı".to_string()),
                Deger::Metin(_) => Deger::Metin("metin".to_string()),
                Deger::Liste(_) => Deger::Metin("liste".to_string()),
                Deger::Sozluk(_) => Deger::Metin("sözlük".to_string()),
                Deger::Fonksiyon { .. }
                | Deger::BytecodeFonksiyon { .. }
                | Deger::DahiliFonksiyon(_)
                | Deger::BaglamliDahiliFonksiyon(_) => Deger::Metin("fonksiyon".to_string()),
                Deger::Nesne { sinif_adi, .. } => Deger::Metin(sinif_adi.clone()),
                Deger::Sinif { ad, .. } | Deger::BytecodeSinif { ad, .. } => {
                    Deger::Metin(format!("sınıf_{}", ad))
                }
                Deger::Bayt(_) => Deger::Metin("bayt".to_string()),
                Deger::GorevId(_) => Deger::Metin("görev".to_string()),
                Deger::Bos => Deger::Metin("boş".to_string()),
                Deger::Hata(_) => Deger::Metin("hata".to_string()),
                Deger::Harici(value) => Deger::Metin(value.type_label()),
            },
            _ => Deger::Hata(format!(
                "tipi: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    let cli_args: Vec<Deger> = std::env::args().map(Deger::Metin).collect();
    globals.insert(
        "argümanlar".to_string(),
        Deger::Liste(Gc::from_cell(RefCell::new(cli_args))),
    );

    globals.insert(
        "metin_hash".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text)] => {
                let mut hash: u64 = 0xcbf29ce484222325u64;
                for byte in text.bytes() {
                    hash ^= byte as u64;
                    hash = hash.wrapping_mul(0x100000001b3u64);
                }
                // Hüma'nın tek sayı türünde tam temsil edilebilen 53 bit.
                Deger::Sayi((hash & EN_BUYUK_GUVENLI_SAYISAL_KIMLIK) as f64)
            }
            [other] => Deger::Hata(format!("metin_hash: metin bekleniyordu; {} geldi", other)),
            _ => Deger::Hata(format!(
                "metin_hash: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "bayt_metin".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text)] if text.len() <= EN_FAZLA_BUILTIN_OGE => {
                Deger::Liste(Gc::from_cell(RefCell::new(
                    text.bytes().map(|byte| Deger::Sayi(byte as f64)).collect(),
                )))
            }
            [Deger::Metin(_)] => Deger::Hata(format!(
                "bayt_metin: çıktı {} öğelik güvenlik sınırını aşıyor",
                EN_FAZLA_BUILTIN_OGE
            )),
            [other] => Deger::Hata(format!("bayt_metin: metin bekleniyordu; {} geldi", other)),
            _ => Deger::Hata(format!(
                "bayt_metin: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "metin_bayt".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let [Deger::Liste(list)] = args.as_slice() else {
                return if args.len() == 1 {
                    Deger::Hata(format!("metin_bayt: liste bekleniyordu; {} geldi", args[0]))
                } else {
                    Deger::Hata(format!(
                        "metin_bayt: tam olarak 1 argüman bekleniyordu; {} geldi",
                        args.len()
                    ))
                };
            };
            let values = match list.try_borrow() {
                Ok(values) => values,
                Err(_) => return Deger::Hata("metin_bayt: liste kullanımda".to_string()),
            };
            if values.len() > EN_FAZLA_BUILTIN_OGE {
                return Deger::Hata(format!(
                    "metin_bayt: liste {} öğelik güvenlik sınırını aşıyor",
                    EN_FAZLA_BUILTIN_OGE
                ));
            }
            let mut bytes = Vec::with_capacity(values.len());
            for (index, value) in values.iter().enumerate() {
                match value {
                    Deger::Sayi(number)
                        if number.is_finite()
                            && *number >= 0.0
                            && *number <= u8::MAX as f64
                            && number.fract() == 0.0 =>
                    {
                        bytes.push(*number as u8)
                    }
                    _ => {
                        return Deger::Hata(format!(
                            "metin_bayt: {index}. eleman 0..255 aralığında tamsayı olmalıdır"
                        ))
                    }
                }
            }
            match String::from_utf8(bytes) {
                Ok(text) => Deger::Metin(text),
                Err(error) => {
                    Deger::Hata(format!("metin_bayt: geçersiz UTF-8 bayt dizisi: {}", error))
                }
            }
        }),
    );

    globals.insert(
        "hata_fırlat".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [value] => Deger::Hata(value.to_string()),
            _ => Deger::Hata("hata_fırlat: tam olarak 1 hata mesajı argümanı gerekir".to_string()),
        }),
    );
}
