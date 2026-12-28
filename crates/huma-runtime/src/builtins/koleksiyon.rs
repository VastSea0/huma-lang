use super::EN_FAZLA_BUILTIN_OGE;
use crate::gc::Gc;
use crate::value::Deger;
use std::cell::RefCell;
use std::collections::HashMap;

pub(crate) fn kayit_et(globals: &mut HashMap<String, Deger>) {
    globals.insert(
        "listeye_ekle".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Liste(list), value] => {
                let borrowed = match list.try_borrow() {
                    Ok(values) => values,
                    Err(_) => return Deger::Hata("listeye_ekle: liste kullanımda".to_string()),
                };
                if borrowed.len() >= EN_FAZLA_BUILTIN_OGE {
                    return Deger::Hata(format!(
                        "listeye_ekle: liste {} öğelik güvenlik sınırına ulaştı",
                        EN_FAZLA_BUILTIN_OGE
                    ));
                }
                let mut yeni = borrowed.clone();
                yeni.push(value.clone());
                Deger::Liste(Gc::from_cell(RefCell::new(yeni)))
            }
            [other, _] => Deger::Hata(format!(
                "listeye_ekle: ilk argüman liste olmalıdır; {} geldi",
                other
            )),
            _ => Deger::Hata(format!(
                "listeye_ekle: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "içeriyor".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(text), Deger::Metin(pattern)] => {
                Deger::Sayi(if text.contains(pattern.as_str()) {
                    1.0
                } else {
                    0.0
                })
            }
            [Deger::Liste(list), target] => {
                let values = match list.try_borrow() {
                    Ok(values) => values,
                    Err(_) => return Deger::Hata("içeriyor: liste kullanımda".to_string()),
                };
                for item in values.iter() {
                    match crate::semantics::esit_mi(item, target) {
                        Ok(true) => return Deger::Sayi(1.0),
                        Ok(false) => {}
                        Err(error) => return Deger::Hata(format!("içeriyor: {error}")),
                    }
                }
                Deger::Sayi(0.0)
            }
            [Deger::Nesne { alanlar, .. }, Deger::Metin(key)] => match alanlar.try_borrow() {
                Ok(fields) => Deger::Sayi(if fields.contains_key(key) { 1.0 } else { 0.0 }),
                Err(_) => Deger::Hata("içeriyor: nesne kullanımda".to_string()),
            },
            [Deger::Sozluk(map), Deger::Metin(key)] => match map.try_borrow() {
                Ok(values) => Deger::Sayi(if values.contains_key(key) { 1.0 } else { 0.0 }),
                Err(_) => Deger::Hata("içeriyor: sözlük kullanımda".to_string()),
            },
            [container, _] => Deger::Hata(format!(
                "içeriyor: metin, liste, nesne veya sözlük bekleniyordu; {} geldi",
                container
            )),
            _ => Deger::Hata(format!(
                "içeriyor: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "değer_al".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Nesne { alanlar, .. }, Deger::Metin(key)] => match alanlar.try_borrow() {
                Ok(fields) => fields.get(key).cloned().unwrap_or(Deger::Bos),
                Err(_) => Deger::Hata("değer_al: nesne kullanımda".to_string()),
            },
            [Deger::Sozluk(map), Deger::Metin(key)] => match map.try_borrow() {
                Ok(values) => values.get(key).cloned().unwrap_or(Deger::Bos),
                Err(_) => Deger::Hata("değer_al: sözlük kullanımda".to_string()),
            },
            [container, Deger::Metin(_)] => Deger::Hata(format!(
                "değer_al: ilk argüman nesne veya sözlük olmalıdır; {} geldi",
                container
            )),
            [_, other] => Deger::Hata(format!(
                "değer_al: anahtar metin olmalıdır; {} geldi",
                other
            )),
            _ => Deger::Hata(format!(
                "değer_al: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "değer_ata".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Nesne { alanlar, .. }, Deger::Metin(key), value] => {
                match alanlar.try_borrow_mut() {
                    Ok(mut fields) => {
                        if !fields.contains_key(key) && fields.len() >= EN_FAZLA_BUILTIN_OGE {
                            return Deger::Hata(
                                "değer_ata: nesne alan güvenlik sınırına ulaştı".to_string(),
                            );
                        }
                        fields.insert(key.clone(), value.clone());
                        Deger::Sayi(1.0)
                    }
                    Err(_) => Deger::Hata("değer_ata: nesne kullanımda".to_string()),
                }
            }
            [Deger::Sozluk(map), Deger::Metin(key), value] => match map.try_borrow_mut() {
                Ok(mut values) => {
                    if !values.contains_key(key) && values.len() >= EN_FAZLA_BUILTIN_OGE {
                        return Deger::Hata(
                            "değer_ata: sözlük öğe güvenlik sınırına ulaştı".to_string(),
                        );
                    }
                    values.insert(key.clone(), value.clone());
                    Deger::Sayi(1.0)
                }
                Err(_) => Deger::Hata("değer_ata: sözlük kullanımda".to_string()),
            },
            [container, Deger::Metin(_), _] => Deger::Hata(format!(
                "değer_ata: ilk argüman nesne veya sözlük olmalıdır; {} geldi",
                container
            )),
            [_, other, _] => Deger::Hata(format!(
                "değer_ata: anahtar metin olmalıdır; {} geldi",
                other
            )),
            _ => Deger::Hata(format!(
                "değer_ata: tam olarak 3 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "hızlı_içeriyor".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Liste(list), target] => {
                let values = match list.try_borrow() {
                    Ok(values) => values,
                    Err(_) => return Deger::Hata("hızlı_içeriyor: liste kullanımda".to_string()),
                };
                for value in values.iter() {
                    match crate::semantics::esit_mi(value, target) {
                        Ok(true) => return Deger::Sayi(1.0),
                        Ok(false) => {}
                        Err(error) => return Deger::Hata(format!("hızlı_içeriyor: {error}")),
                    }
                }
                Deger::Sayi(0.0)
            }
            [other, _] => Deger::Hata(format!(
                "hızlı_içeriyor: ilk argüman liste olmalıdır; {} geldi",
                other
            )),
            _ => Deger::Hata(format!(
                "hızlı_içeriyor: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "dizi_dilim".to_string(),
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
                let characters = text.chars().collect::<Vec<_>>();
                let start = *start as usize;
                let end = *end as usize;
                if start > end || end > characters.len() {
                    Deger::Hata(format!(
                        "dizi_dilim: geçerli aralık 0..{} iken {}..{} istendi",
                        characters.len(),
                        start,
                        end
                    ))
                } else {
                    Deger::Metin(characters[start..end].iter().collect())
                }
            }
            [Deger::Metin(_), Deger::Sayi(_), Deger::Sayi(_)] => Deger::Hata(
                "dizi_dilim: başlangıç ve bitiş negatif olmayan sonlu tamsayılar olmalıdır"
                    .to_string(),
            ),
            [_, _, _] => {
                Deger::Hata("dizi_dilim: metin, başlangıç ve bitiş sayıları gerekir".to_string())
            }
            _ => Deger::Hata(format!(
                "dizi_dilim: tam olarak 3 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "anahtarlar".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let [Deger::Sozluk(map)] = args.as_slice() else {
                return Deger::Hata("anahtarlar: tam olarak 1 sözlük gerekir".to_string());
            };
            let Ok(map) = map.try_borrow() else {
                return Deger::Hata("anahtarlar: sözlük kullanımda".to_string());
            };
            let mut keys: Vec<String> = map.keys().cloned().collect();
            keys.sort();
            Deger::Liste(Gc::from_cell(RefCell::new(
                keys.into_iter().map(Deger::Metin).collect(),
            )))
        }),
    );

    globals.insert(
        "değerler".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let [Deger::Sozluk(map)] = args.as_slice() else {
                return Deger::Hata("değerler: tam olarak 1 sözlük gerekir".to_string());
            };
            let Ok(map) = map.try_borrow() else {
                return Deger::Hata("değerler: sözlük kullanımda".to_string());
            };
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let values = keys.into_iter().map(|key| map[key].clone()).collect();
            Deger::Liste(Gc::from_cell(RefCell::new(values)))
        }),
    );

    globals.insert(
        "anahtar_sil".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let [Deger::Sozluk(map), Deger::Metin(key)] = args.as_slice() else {
                return Deger::Hata("anahtar_sil: sözlük ve metin anahtarı gerekir".to_string());
            };
            let Ok(mut map) = map.try_borrow_mut() else {
                return Deger::Hata("anahtar_sil: sözlük kullanımda".to_string());
            };
            Deger::Sayi(if map.remove(key).is_some() { 1.0 } else { 0.0 })
        }),
    );

    globals.insert(
        "anahtar_var_mı".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let [Deger::Sozluk(map), Deger::Metin(key)] = args.as_slice() else {
                return Deger::Hata("anahtar_var_mı: sözlük ve metin anahtarı gerekir".to_string());
            };
            let Ok(map) = map.try_borrow() else {
                return Deger::Hata("anahtar_var_mı: sözlük kullanımda".to_string());
            };
            Deger::Sayi(if map.contains_key(key) { 1.0 } else { 0.0 })
        }),
    );

    globals.insert(
        "sırala".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let [Deger::Liste(list)] = args.as_slice() else {
                return Deger::Hata("sırala: tam olarak 1 liste gerekir".to_string());
            };
            let Ok(items) = list.try_borrow() else {
                return Deger::Hata("sırala: liste kullanımda".to_string());
            };
            if items.is_empty() {
                return Deger::Liste(Gc::from_cell(RefCell::new(Vec::new())));
            }
            if items
                .iter()
                .all(|v| matches!(v, Deger::Sayi(n) if n.is_finite()))
            {
                let mut numbers: Vec<f64> = items
                    .iter()
                    .map(|v| match v {
                        Deger::Sayi(n) => *n,
                        _ => unreachable!(),
                    })
                    .collect();
                numbers.sort_by(|a, b| a.total_cmp(b));
                return Deger::Liste(Gc::from_cell(RefCell::new(
                    numbers.into_iter().map(Deger::Sayi).collect(),
                )));
            }
            if items.iter().all(|v| matches!(v, Deger::Metin(_))) {
                let mut texts: Vec<String> = items
                    .iter()
                    .map(|v| match v {
                        Deger::Metin(s) => s.clone(),
                        _ => unreachable!(),
                    })
                    .collect();
                texts.sort();
                return Deger::Liste(Gc::from_cell(RefCell::new(
                    texts.into_iter().map(Deger::Metin).collect(),
                )));
            }
            Deger::Hata(
                "sırala: liste ya yalnız sonlu sayılardan ya da yalnız metinlerden oluşmalıdır"
                    .to_string(),
            )
        }),
    );

    globals.insert(
        "ters_çevir".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Liste(list)] => match list.try_borrow() {
                Ok(items) => {
                    let mut reversed = items.clone();
                    reversed.reverse();
                    Deger::Liste(Gc::from_cell(RefCell::new(reversed)))
                }
                Err(_) => Deger::Hata("ters_çevir: liste kullanımda".to_string()),
            },
            [Deger::Metin(text)] => Deger::Metin(text.chars().rev().collect()),
            _ => Deger::Hata("ters_çevir: tam olarak 1 liste veya metin gerekir".to_string()),
        }),
    );
}
