use super::{LimitedText, EN_FAZLA_BUILTIN_OGE, EN_FAZLA_DESEN_BYTES, EN_FAZLA_DOSYA_BYTES};
use crate::gc::Gc;
use crate::value::Deger;
use regex::Regex;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as FmtWrite;
fn compile_regex(pattern: &str, operation_name: &str) -> Result<Regex, String> {
    if pattern.len() > EN_FAZLA_DESEN_BYTES {
        return Err(format!(
            "{operation_name}: desen {} bayt sınırını aşıyor",
            EN_FAZLA_DESEN_BYTES
        ));
    }
    Regex::new(pattern).map_err(|error| format!("{operation_name}: geçersiz desen — {error}"))
}

fn validate_regex_text(text: &str, operation_name: &str) -> Result<(), String> {
    if text.len() > EN_FAZLA_DOSYA_BYTES {
        Err(format!(
            "{operation_name}: metin {} bayt sınırını aşıyor",
            EN_FAZLA_DOSYA_BYTES
        ))
    } else {
        Ok(())
    }
}

pub(crate) fn kayit_et(globals: &mut HashMap<String, Deger>) {
    globals.insert(
        "regex_eslestir".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(metin), Deger::Metin(desen)] => {
                if let Err(error) = validate_regex_text(metin, "regex_eslestir") {
                    return Deger::Hata(error);
                }
                match compile_regex(desen, "regex_eslestir") {
                    Ok(regex) => Deger::Sayi(if regex.is_match(metin) { 1.0 } else { 0.0 }),
                    Err(error) => Deger::Hata(error),
                }
            }
            [_, _] => Deger::Hata("regex_eslestir: metin ve desen gerekir".to_string()),
            _ => Deger::Hata(format!(
                "regex_eslestir: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "regex_bul".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(metin), Deger::Metin(desen)] => {
                if let Err(error) = validate_regex_text(metin, "regex_bul") {
                    return Deger::Hata(error);
                }
                match compile_regex(desen, "regex_bul") {
                    Ok(regex) => regex
                        .find(metin)
                        .map(|found| Deger::Metin(found.as_str().to_string()))
                        .unwrap_or(Deger::Bos),
                    Err(error) => Deger::Hata(error),
                }
            }
            [_, _] => Deger::Hata("regex_bul: metin ve desen gerekir".to_string()),
            _ => Deger::Hata(format!(
                "regex_bul: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "regex_bul_tum".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(metin), Deger::Metin(desen)] => {
                if let Err(error) = validate_regex_text(metin, "regex_bul_tum") {
                    return Deger::Hata(error);
                }
                let regex = match compile_regex(desen, "regex_bul_tum") {
                    Ok(regex) => regex,
                    Err(error) => return Deger::Hata(error),
                };
                let mut results = Vec::new();
                for found in regex.find_iter(metin) {
                    if results.len() >= EN_FAZLA_BUILTIN_OGE {
                        return Deger::Hata(format!(
                            "regex_bul_tum: eşleşme sayısı {} öğelik güvenlik sınırını aşıyor",
                            EN_FAZLA_BUILTIN_OGE
                        ));
                    }
                    results.push(Deger::Metin(found.as_str().to_string()));
                }
                Deger::Liste(Gc::from_cell(RefCell::new(results)))
            }
            [_, _] => Deger::Hata("regex_bul_tum: metin ve desen gerekir".to_string()),
            _ => Deger::Hata(format!(
                "regex_bul_tum: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "regex_degistir".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(metin), Deger::Metin(desen), Deger::Metin(yeni)] => {
                if let Err(error) = validate_regex_text(metin, "regex_degistir") {
                    return Deger::Hata(error);
                }
                if let Err(error) = validate_regex_text(yeni, "regex_degistir yeni metin") {
                    return Deger::Hata(error);
                }
                let regex = match compile_regex(desen, "regex_degistir") {
                    Ok(regex) => regex,
                    Err(error) => return Deger::Hata(error),
                };
                let mut output = LimitedText::new(EN_FAZLA_DOSYA_BYTES);
                let mut last_end = 0usize;
                for found in regex.find_iter(metin) {
                    if output.write_str(&metin[last_end..found.start()]).is_err()
                        || output.write_str(yeni).is_err()
                    {
                        return Deger::Hata(format!(
                            "regex_degistir: çıktı {} bayt sınırını aşıyor",
                            EN_FAZLA_DOSYA_BYTES
                        ));
                    }
                    last_end = found.end();
                }
                if output.write_str(&metin[last_end..]).is_err() {
                    return Deger::Hata(format!(
                        "regex_degistir: çıktı {} bayt sınırını aşıyor",
                        EN_FAZLA_DOSYA_BYTES
                    ));
                }
                Deger::Metin(output.text)
            }
            [_, _, _] => {
                Deger::Hata("regex_degistir: metin, desen ve yeni metin gerekir".to_string())
            }
            _ => Deger::Hata(format!(
                "regex_degistir: tam olarak 3 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "regex_bol".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(metin), Deger::Metin(desen)] => {
                if let Err(error) = validate_regex_text(metin, "regex_bol") {
                    return Deger::Hata(error);
                }
                let regex = match compile_regex(desen, "regex_bol") {
                    Ok(regex) => regex,
                    Err(error) => return Deger::Hata(error),
                };
                let mut parts = Vec::new();
                for part in regex.split(metin) {
                    if parts.len() >= EN_FAZLA_BUILTIN_OGE {
                        return Deger::Hata(format!(
                            "regex_bol: parça sayısı {} öğelik güvenlik sınırını aşıyor",
                            EN_FAZLA_BUILTIN_OGE
                        ));
                    }
                    parts.push(Deger::Metin(part.to_string()));
                }
                Deger::Liste(Gc::from_cell(RefCell::new(parts)))
            }
            [_, _] => Deger::Hata("regex_bol: metin ve desen gerekir".to_string()),
            _ => Deger::Hata(format!(
                "regex_bol: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );
}
