use super::{
    display_value_limited, LimitedText, EN_FAZLA_BUILTIN_OGE, EN_FAZLA_DOSYA_BYTES,
    EN_FAZLA_SAYISAL_ISLEM,
};
use crate::gc::Gc;
use crate::value::Deger;
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt::Write as FmtWrite;
use unicode_normalization::UnicodeNormalization;
pub(crate) fn replacement_output_size(
    text: &str,
    pattern: &str,
    replacement: &str,
    match_count: usize,
    operation_name: &str,
) -> Result<usize, String> {
    let removed = pattern
        .len()
        .checked_mul(match_count)
        .ok_or_else(|| format!("{operation_name}: çıktı boyutu hesabı taştı"))?;
    let added = replacement
        .len()
        .checked_mul(match_count)
        .ok_or_else(|| format!("{operation_name}: çıktı boyutu hesabı taştı"))?;
    let result = text
        .len()
        .checked_sub(removed)
        .and_then(|size| size.checked_add(added))
        .ok_or_else(|| format!("{operation_name}: çıktı boyutu hesabı taştı"))?;
    if result > EN_FAZLA_DOSYA_BYTES {
        return Err(format!(
            "{operation_name}: çıktı {} bayt sınırını aşıyor",
            EN_FAZLA_DOSYA_BYTES
        ));
    }
    Ok(result)
}

pub(crate) fn kayit_et(globals: &mut HashMap<String, Deger>) {
    globals.insert(
        "küçük_harf".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(s)] => {
                let mut output = LimitedText::new(EN_FAZLA_DOSYA_BYTES);
                for character in s.chars() {
                    let result = match character {
                        'I' => output.write_str("ı"),
                        'İ' => output.write_str("i"),
                        _ => character
                            .to_lowercase()
                            .try_for_each(|lower| output.write_char(lower)),
                    };
                    if result.is_err() {
                        return Deger::Hata(format!(
                            "küçük_harf: çıktı {} bayt sınırını aşıyor",
                            EN_FAZLA_DOSYA_BYTES
                        ));
                    }
                }
                Deger::Metin(output.text)
            }
            [other] => Deger::Hata(format!("küçük_harf: metin bekleniyordu; {} geldi", other)),
            _ => Deger::Hata(format!(
                "küçük_harf: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "büyük_harf".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(s)] => {
                let mut output = LimitedText::new(EN_FAZLA_DOSYA_BYTES);
                for character in s.chars() {
                    let result = match character {
                        'ı' => output.write_str("I"),
                        'i' => output.write_str("İ"),
                        _ => character
                            .to_uppercase()
                            .try_for_each(|upper| output.write_char(upper)),
                    };
                    if result.is_err() {
                        return Deger::Hata(format!(
                            "büyük_harf: çıktı {} bayt sınırını aşıyor",
                            EN_FAZLA_DOSYA_BYTES
                        ));
                    }
                }
                Deger::Metin(output.text)
            }
            [other] => Deger::Hata(format!("büyük_harf: metin bekleniyordu; {} geldi", other)),
            _ => Deger::Hata(format!(
                "büyük_harf: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "böl".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(metin), Deger::Metin(ayrac)] => {
                let parcalar: Vec<Deger> = if ayrac.is_empty() {
                    metin
                        .chars()
                        .map(|character| Deger::Metin(character.to_string()))
                        .collect()
                } else {
                    metin
                        .split(ayrac.as_str())
                        .map(|part| Deger::Metin(part.to_string()))
                        .collect()
                };
                if parcalar.len() > EN_FAZLA_BUILTIN_OGE {
                    return Deger::Hata(format!(
                        "böl: parça sayısı {} öğelik güvenlik sınırını aşıyor",
                        EN_FAZLA_BUILTIN_OGE
                    ));
                }
                Deger::Liste(Gc::from_cell(RefCell::new(parcalar)))
            }
            [_, _] => Deger::Hata("böl: iki argüman da metin olmalıdır".to_string()),
            _ => Deger::Hata(format!(
                "böl: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "birleştir".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let (list, separator) = match args.as_slice() {
                [Deger::Liste(list)] => (list, ""),
                [Deger::Liste(list), Deger::Metin(separator)] => (list, separator.as_str()),
                [_, _] => {
                    return Deger::Hata(
                        "birleştir: liste ve isteğe bağlı metin ayıracı gerekir".to_string(),
                    )
                }
                _ => {
                    return Deger::Hata(format!(
                        "birleştir: 1 veya 2 argüman bekleniyordu; {} geldi",
                        args.len()
                    ))
                }
            };
            let borrowed = match list.try_borrow() {
                Ok(values) => values,
                Err(_) => return Deger::Hata("birleştir: liste kullanımda".to_string()),
            };
            if borrowed.len() > EN_FAZLA_BUILTIN_OGE {
                return Deger::Hata(format!(
                    "birleştir: liste {} öğelik güvenlik sınırını aşıyor",
                    EN_FAZLA_BUILTIN_OGE
                ));
            }
            let mut output = LimitedText::new(EN_FAZLA_DOSYA_BYTES);
            for (index, value) in borrowed.iter().enumerate() {
                if index > 0 && output.write_str(separator).is_err() {
                    return Deger::Hata(format!(
                        "birleştir: çıktı {} bayt sınırını aşıyor",
                        EN_FAZLA_DOSYA_BYTES
                    ));
                }
                match value {
                    Deger::Metin(text) => {
                        if output.write_str(text).is_err() {
                            return Deger::Hata(format!(
                                "birleştir: çıktı {} bayt sınırını aşıyor",
                                EN_FAZLA_DOSYA_BYTES
                            ));
                        }
                    }
                    other => {
                        return Deger::Hata(format!(
                            "birleştir: liste yalnızca metin içermelidir; {} geldi",
                            other
                        ))
                    }
                }
            }
            Deger::Metin(output.text)
        }),
    );

    globals.insert(
        "değiştir".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text), Deger::Metin(pattern), Deger::Metin(replacement)] => {
                let match_count = if pattern.is_empty() {
                    text.chars().count().saturating_add(1)
                } else {
                    text.matches(pattern.as_str()).count()
                };
                if let Err(error) =
                    replacement_output_size(text, pattern, replacement, match_count, "değiştir")
                {
                    return Deger::Hata(error);
                }
                Deger::Metin(text.replace(pattern.as_str(), replacement.as_str()))
            }
            [_, _, _] => Deger::Hata("değiştir: üç argüman da metin olmalıdır".to_string()),
            _ => Deger::Hata(format!(
                "değiştir: tam olarak 3 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "kırp".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text)] => Deger::Metin(text.trim().to_string()),
            [other] => Deger::Hata(format!("kırp: metin bekleniyordu; {} geldi", other)),
            _ => Deger::Hata(format!(
                "kırp: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "tekrar_sayısı".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text), Deger::Metin(pattern)] => {
                if pattern.is_empty() {
                    Deger::Sayi(0.0)
                } else {
                    Deger::Sayi(text.matches(pattern.as_str()).count() as f64)
                }
            }
            [_, _] => Deger::Hata("tekrar_sayısı: iki metin argümanı gerekir".to_string()),
            _ => Deger::Hata(format!(
                "tekrar_sayısı: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "sayıya_çevir".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text)] => match text.trim().parse::<f64>() {
                Ok(number) if number.is_finite() => Deger::Sayi(number),
                Ok(_) => Deger::Hata("sayıya_çevir: sonuç sonlu olmalıdır".to_string()),
                Err(error) => Deger::Hata(format!(
                    "sayıya_çevir: '{}' geçerli bir sayı değil: {}",
                    text, error
                )),
            },
            [Deger::Sayi(number)] if number.is_finite() => Deger::Sayi(*number),
            [Deger::Sayi(_)] => Deger::Hata("sayıya_çevir: sayı sonlu olmalıdır".to_string()),
            [other] => Deger::Hata(format!(
                "sayıya_çevir: metin veya sayı bekleniyordu; {} geldi",
                other
            )),
            _ => Deger::Hata(format!(
                "sayıya_çevir: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "metne_çevir".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [value] => match display_value_limited(value, "metne_çevir") {
                Ok(text) => Deger::Metin(text),
                Err(error) => Deger::Hata(error),
            },
            _ => Deger::Hata(format!(
                "metne_çevir: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "ascii_kodu".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text)] => {
                let mut characters = text.chars();
                let Some(character) = characters.next() else {
                    return Deger::Hata("ascii_kodu: metin boş olamaz".to_string());
                };
                if characters.next().is_some() {
                    return Deger::Hata(
                        "ascii_kodu: tam olarak bir Unicode karakteri gerekir".to_string(),
                    );
                }
                Deger::Sayi(character as u32 as f64)
            }
            [other] => Deger::Hata(format!("ascii_kodu: metin bekleniyordu; {} geldi", other)),
            _ => Deger::Hata(format!(
                "ascii_kodu: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "karakterden".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Sayi(number)]
                if number.is_finite()
                    && *number >= 0.0
                    && number.fract() == 0.0
                    && *number <= char::MAX as u32 as f64 =>
            {
                match char::from_u32(*number as u32) {
                    Some(character) => Deger::Metin(character.to_string()),
                    None => Deger::Hata(format!(
                        "karakterden: {} geçerli bir Unicode kod noktası değil",
                        number
                    )),
                }
            }
            [Deger::Sayi(_)] => Deger::Hata(
                "karakterden: 0 ile 1114111 arasında sonlu bir tamsayı gerekir".to_string(),
            ),
            [other] => Deger::Hata(format!("karakterden: sayı bekleniyordu; {} geldi", other)),
            _ => Deger::Hata(format!(
                "karakterden: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "başlıyor_mu".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text), Deger::Metin(prefix)] => {
                Deger::Sayi(if text.starts_with(prefix.as_str()) {
                    1.0
                } else {
                    0.0
                })
            }
            [_, _] => Deger::Hata("başlıyor_mu: iki metin argümanı gerekir".to_string()),
            _ => Deger::Hata(format!(
                "başlıyor_mu: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "bitiyor_mu".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text), Deger::Metin(suffix)] => {
                Deger::Sayi(if text.ends_with(suffix.as_str()) {
                    1.0
                } else {
                    0.0
                })
            }
            [_, _] => Deger::Hata("bitiyor_mu: iki metin argümanı gerekir".to_string()),
            _ => Deger::Hata(format!(
                "bitiyor_mu: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "unicode_normalize".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text)] => {
                let mut output = LimitedText::new(EN_FAZLA_DOSYA_BYTES);
                for character in text.nfc() {
                    if output.write_char(character).is_err() {
                        return Deger::Hata(format!(
                            "unicode_normalize: çıktı {} bayt sınırını aşıyor",
                            EN_FAZLA_DOSYA_BYTES
                        ));
                    }
                }
                Deger::Metin(output.text)
            }
            [other] => Deger::Hata(format!(
                "unicode_normalize: metin bekleniyordu; {} geldi",
                other
            )),
            _ => Deger::Hata(format!(
                "unicode_normalize: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "metin_sablon".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let [Deger::Metin(template), values] = args.as_slice() else {
                return if args.len() == 2 {
                    Deger::Hata(
                        "metin_sablon: ilk argüman metin, ikinci argüman sözlük veya nesne olmalıdır"
                            .to_string(),
                    )
                } else {
                    Deger::Hata(format!(
                        "metin_sablon: tam olarak 2 argüman bekleniyordu; {} geldi",
                        args.len()
                    ))
                };
            };
            let mut result = template.clone();
            if result.len() > EN_FAZLA_DOSYA_BYTES {
                return Deger::Hata(format!(
                    "metin_sablon: şablon {} bayt sınırını aşıyor",
                    EN_FAZLA_DOSYA_BYTES
                ));
            }
            let mut work = 0usize;
            match values {
                Deger::Sozluk(map) => {
                    let values = match map.try_borrow() {
                        Ok(values) => values,
                        Err(_) => return Deger::Hata("metin_sablon: sözlük kullanımda".to_string()),
                    };
                    if values.len() > EN_FAZLA_BUILTIN_OGE {
                        return Deger::Hata("metin_sablon: sözlük çok büyük".to_string());
                    }
                    for (key, value) in values.iter() {
                        work = match work.checked_add(result.len()) {
                            Some(work) if work <= EN_FAZLA_SAYISAL_ISLEM => work,
                            _ => {
                                return Deger::Hata(format!(
                                    "metin_sablon: iş yükü {} sınırını aşıyor",
                                    EN_FAZLA_SAYISAL_ISLEM
                                ))
                            }
                        };
                        let placeholder = format!("{{{key}}}");
                        let replacement = match display_value_limited(value, "metin_sablon") {
                            Ok(replacement) => replacement,
                            Err(error) => return Deger::Hata(error),
                        };
                        let count = result.matches(&placeholder).count();
                        if let Err(error) = replacement_output_size(
                            &result,
                            &placeholder,
                            &replacement,
                            count,
                            "metin_sablon",
                        ) {
                            return Deger::Hata(error);
                        }
                        result = result.replace(&placeholder, &replacement);
                    }
                }
                Deger::Nesne { alanlar, .. } => {
                    let fields = match alanlar.try_borrow() {
                        Ok(fields) => fields,
                        Err(_) => return Deger::Hata("metin_sablon: nesne kullanımda".to_string()),
                    };
                    if fields.len() > EN_FAZLA_BUILTIN_OGE {
                        return Deger::Hata("metin_sablon: nesne çok büyük".to_string());
                    }
                    for (key, value) in fields.iter() {
                        work = match work.checked_add(result.len()) {
                            Some(work) if work <= EN_FAZLA_SAYISAL_ISLEM => work,
                            _ => {
                                return Deger::Hata(format!(
                                    "metin_sablon: iş yükü {} sınırını aşıyor",
                                    EN_FAZLA_SAYISAL_ISLEM
                                ))
                            }
                        };
                        let placeholder = format!("{{{key}}}");
                        let replacement = match display_value_limited(value, "metin_sablon") {
                            Ok(replacement) => replacement,
                            Err(error) => return Deger::Hata(error),
                        };
                        let count = result.matches(&placeholder).count();
                        if let Err(error) = replacement_output_size(
                            &result,
                            &placeholder,
                            &replacement,
                            count,
                            "metin_sablon",
                        ) {
                            return Deger::Hata(error);
                        }
                        result = result.replace(&placeholder, &replacement);
                    }
                }
                other => {
                    return Deger::Hata(format!(
                        "metin_sablon: sözlük veya nesne bekleniyordu; {} geldi",
                        other
                    ))
                }
            }
            Deger::Metin(result)
        }),
    );

    globals.insert(
        "konum".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let [Deger::Metin(haystack), Deger::Metin(needle)] = args.as_slice() else {
                return Deger::Hata("konum: iki metin argümanı gerekir".to_string());
            };
            match haystack.find(needle.as_str()) {
                Some(byte_idx) => Deger::Sayi(haystack[..byte_idx].chars().count() as f64),
                None => Deger::Sayi(-1.0),
            }
        }),
    );

    globals.insert(
        "alt_metin".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text), Deger::Sayi(start), Deger::Sayi(end)]
                if start.is_finite()
                    && end.is_finite()
                    && *start >= 0.0
                    && *end >= 0.0
                    && start.fract() == 0.0
                    && end.fract() == 0.0
                    && *start <= usize::MAX as f64
                    && *end <= usize::MAX as f64 =>
            {
                let chars: Vec<char> = text.chars().collect();
                let start = *start as usize;
                let end = *end as usize;
                if start > end || end > chars.len() {
                    Deger::Hata(format!(
                        "alt_metin: geçerli aralık 0..{} iken {}..{} istendi",
                        chars.len(),
                        start,
                        end
                    ))
                } else {
                    Deger::Metin(chars[start..end].iter().collect())
                }
            }
            [Deger::Metin(_), Deger::Sayi(_), Deger::Sayi(_)] => Deger::Hata(
                "alt_metin: başlangıç ve bitiş negatif olmayan sonlu tamsayılar olmalıdır"
                    .to_string(),
            ),
            _ => Deger::Hata("alt_metin: metin, başlangıç ve bitiş sayıları gerekir".to_string()),
        }),
    );

    globals.insert(
        "soldan_kırp".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text)] => Deger::Metin(text.trim_start().to_string()),
            _ => Deger::Hata("soldan_kırp: tam olarak 1 metin gerekir".to_string()),
        }),
    );

    globals.insert(
        "sağdan_kırp".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text)] => Deger::Metin(text.trim_end().to_string()),
            _ => Deger::Hata("sağdan_kırp: tam olarak 1 metin gerekir".to_string()),
        }),
    );
}
