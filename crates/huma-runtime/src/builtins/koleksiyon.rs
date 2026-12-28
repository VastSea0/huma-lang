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
}
