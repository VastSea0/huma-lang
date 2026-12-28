//! Normative runtime semantics shared by every Hüma execution backend.
//!
//! Keeping value rules here prevents the interpreter, bytecode VM and future
//! backends from independently inventing coercion, truthiness and comparison
//! behaviour.

use crate::gc::Gc;
use crate::token::Token;
use crate::value::Deger;
use std::collections::HashSet;

const MAX_RUNTIME_TEXT_BYTES: usize = 64 * 1024 * 1024;

/// Return the single normative truthiness result for a Hüma value.
pub fn dogru_mu(deger: &Deger) -> Result<bool, String> {
    let result = match deger {
        Deger::Sayi(n) => *n != 0.0,
        Deger::Metin(s) => !s.is_empty(),
        Deger::Bayt(b) => !b.is_empty(),
        Deger::Liste(l) => !l
            .try_borrow()
            .map_err(|_| "Doğruluk denetiminde liste kullanımda".to_string())?
            .is_empty(),
        Deger::Sozluk(m) => !m
            .try_borrow()
            .map_err(|_| "Doğruluk denetiminde sözlük kullanımda".to_string())?
            .is_empty(),
        Deger::Bos => false,
        Deger::Hata(_) => false,
        _ => true,
    };
    Ok(result)
}

fn tur_adi(deger: &Deger) -> &'static str {
    match deger {
        Deger::Sayi(_) => "sayı",
        Deger::Metin(_) => "metin",
        Deger::Bayt(_) => "bayt",
        Deger::Liste(_) => "liste",
        Deger::GorevId(_) => "görev",
        Deger::Bos => "boş",
        Deger::Fonksiyon { .. }
        | Deger::BytecodeFonksiyon { .. }
        | Deger::DahiliFonksiyon(_)
        | Deger::BaglamliDahiliFonksiyon(_) => "fonksiyon",
        Deger::Sinif { .. } | Deger::BytecodeSinif { .. } => "sınıf",
        Deger::Nesne { .. } => "nesne",
        Deger::Sozluk(_) => "sözlük",
        Deger::Hata(_) => "hata",
        Deger::Harici(_) => "haricî",
    }
}

fn sonlu_sayi(islem: &str, sonuc: f64) -> Result<Deger, String> {
    if sonuc.is_finite() {
        Ok(Deger::Sayi(sonuc))
    } else {
        Err(format!("{islem} işleminin sonucu sonlu sayı sınırını aştı"))
    }
}

fn sayisal_cift<'a>(islem: &str, sol: &'a Deger, sag: &'a Deger) -> Result<(f64, f64), String> {
    match (sol, sag) {
        (Deger::Sayi(a), Deger::Sayi(b)) if a.is_finite() && b.is_finite() => Ok((*a, *b)),
        (Deger::Sayi(_), Deger::Sayi(_)) => Err(format!("{islem} işlemi sonlu sayılar gerektirir")),
        _ => Err(format!(
            "{islem} işlemi iki sayı gerektirir; {} ve {} geldi",
            tur_adi(sol),
            tur_adi(sag)
        )),
    }
}

fn hata_degerini_yay(sol: &Deger, sag: &Deger) -> Result<(), String> {
    if let Deger::Hata(message) = sol {
        return Err(message.clone());
    }
    if let Deger::Hata(message) = sag {
        return Err(message.clone());
    }
    Ok(())
}

/// Döngüsel kapsayıcıları da güvenle karşılaştıran normatif eşitlik.
pub fn esit_mi(left: &Deger, right: &Deger) -> Result<bool, String> {
    fn compare(
        left: &Deger,
        right: &Deger,
        active: &mut HashSet<(usize, usize, u8)>,
        depth: usize,
    ) -> Result<bool, String> {
        if depth > 128 {
            return Err("Eşitlik denetiminde azami iç içe değer derinliği aşıldı".to_string());
        }
        match (left, right) {
            (Deger::Sayi(a), Deger::Sayi(b)) => Ok(a == b),
            (Deger::Metin(a), Deger::Metin(b)) => Ok(a == b),
            (Deger::Bayt(a), Deger::Bayt(b)) => Ok(a == b),
            (Deger::GorevId(a), Deger::GorevId(b)) => Ok(a == b),
            (Deger::Bos, Deger::Bos) => Ok(true),
            (Deger::Hata(a), Deger::Hata(b)) => Ok(a == b),
            (Deger::Liste(a), Deger::Liste(b)) => {
                if Gc::ptr_eq(a, b) {
                    return Ok(true);
                }
                let pair = (Gc::as_ptr(a) as usize, Gc::as_ptr(b) as usize, 1);
                if !active.insert(pair) {
                    return Ok(true);
                }
                let a = a
                    .try_borrow()
                    .map_err(|_| "Eşitlik denetiminde sol liste kullanımda".to_string())?;
                let b = b
                    .try_borrow()
                    .map_err(|_| "Eşitlik denetiminde sağ liste kullanımda".to_string())?;
                let result = if a.len() != b.len() {
                    false
                } else {
                    let mut equal = true;
                    for (left, right) in a.iter().zip(b.iter()) {
                        if !compare(left, right, active, depth + 1)? {
                            equal = false;
                            break;
                        }
                    }
                    equal
                };
                active.remove(&pair);
                Ok(result)
            }
            (Deger::Sozluk(a), Deger::Sozluk(b)) => compare_maps(a, b, active, depth, 2),
            (
                Deger::Nesne {
                    sinif_adi: a_class,
                    alanlar: a,
                    module_kimligi: a_module,
                },
                Deger::Nesne {
                    sinif_adi: b_class,
                    alanlar: b,
                    module_kimligi: b_module,
                },
            ) => {
                if a_class != b_class || a_module != b_module {
                    Ok(false)
                } else {
                    compare_maps(a, b, active, depth, 3)
                }
            }
            (Deger::Harici(a), Deger::Harici(b)) => Ok(a == b),
            (
                Deger::Fonksiyon { .. }
                | Deger::BytecodeFonksiyon { .. }
                | Deger::DahiliFonksiyon(_)
                | Deger::BaglamliDahiliFonksiyon(_)
                | Deger::Sinif { .. }
                | Deger::BytecodeSinif { .. },
                _,
            )
            | (
                _,
                Deger::Fonksiyon { .. }
                | Deger::BytecodeFonksiyon { .. }
                | Deger::DahiliFonksiyon(_)
                | Deger::BaglamliDahiliFonksiyon(_)
                | Deger::Sinif { .. }
                | Deger::BytecodeSinif { .. },
            ) => Err("Fonksiyon ve sınıf değerleri eşitlikle karşılaştırılamaz".to_string()),
            _ => Ok(false),
        }
    }

    fn compare_maps(
        left: &Gc<std::collections::HashMap<String, Deger>>,
        right: &Gc<std::collections::HashMap<String, Deger>>,
        active: &mut HashSet<(usize, usize, u8)>,
        depth: usize,
        kind: u8,
    ) -> Result<bool, String> {
        if Gc::ptr_eq(left, right) {
            return Ok(true);
        }
        let pair = (Gc::as_ptr(left) as usize, Gc::as_ptr(right) as usize, kind);
        if !active.insert(pair) {
            return Ok(true);
        }
        let left = left
            .try_borrow()
            .map_err(|_| "Eşitlik denetiminde sol anahtarlı değer kullanımda".to_string())?;
        let right = right
            .try_borrow()
            .map_err(|_| "Eşitlik denetiminde sağ anahtarlı değer kullanımda".to_string())?;
        let result = if left.len() != right.len() {
            false
        } else {
            let mut equal = true;
            for (key, left_value) in left.iter() {
                let Some(right_value) = right.get(key) else {
                    equal = false;
                    break;
                };
                if !compare(left_value, right_value, active, depth + 1)? {
                    equal = false;
                    break;
                }
            }
            equal
        };
        active.remove(&pair);
        Ok(result)
    }

    compare(left, right, &mut HashSet::new(), 0)
}

fn metinleri_birlestir(left: &str, right: &str) -> Result<Deger, String> {
    let length = left
        .len()
        .checked_add(right.len())
        .ok_or_else(|| "Metin birleştirme boyutu taştı".to_string())?;
    if length > MAX_RUNTIME_TEXT_BYTES {
        return Err(format!(
            "Metin birleştirme {} bayt sınırını aşıyor",
            MAX_RUNTIME_TEXT_BYTES
        ));
    }
    let mut output = String::with_capacity(length);
    output.push_str(left);
    output.push_str(right);
    Ok(Deger::Metin(output))
}

/// Evaluate one binary operation according to the normative Hüma value model.
///
/// Numeric operators never coerce text to a number. `+` concatenates only when
/// at least one operand is text. Ordering is defined for number-number and
/// text-text pairs; all other mixed pairs are type errors.
pub fn ikili_islem(operator: &Token, sol: Deger, sag: Deger) -> Result<Deger, String> {
    hata_degerini_yay(&sol, &sag)?;

    match operator {
        Token::Esittir | Token::EsitEsittir => {
            Ok(Deger::Sayi(if esit_mi(&sol, &sag)? { 1.0 } else { 0.0 }))
        }
        Token::EsitDegil => Ok(Deger::Sayi(if esit_mi(&sol, &sag)? { 0.0 } else { 1.0 })),
        Token::Arti => match (sol, sag) {
            (Deger::Sayi(a), Deger::Sayi(b)) if a.is_finite() && b.is_finite() => {
                sonlu_sayi("Toplama", a + b)
            }
            (Deger::Sayi(_), Deger::Sayi(_)) => {
                Err("Toplama işlemi sonlu sayılar gerektirir".to_string())
            }
            (Deger::Metin(a), Deger::Metin(b)) => metinleri_birlestir(&a, &b),
            (Deger::Metin(a), b) => {
                let remaining = MAX_RUNTIME_TEXT_BYTES.saturating_sub(a.len());
                let rendered = b
                    .to_string_limited(remaining)
                    .map_err(|_| "Metin birleştirme sınırı aşıldı".to_string())?;
                metinleri_birlestir(&a, &rendered)
            }
            (a, Deger::Metin(b)) => {
                let remaining = MAX_RUNTIME_TEXT_BYTES.saturating_sub(b.len());
                let rendered = a
                    .to_string_limited(remaining)
                    .map_err(|_| "Metin birleştirme sınırı aşıldı".to_string())?;
                metinleri_birlestir(&rendered, &b)
            }
            (a, b) => Err(format!(
                "Toplama işlemi iki sayı veya en az bir metin gerektirir; {} ve {} geldi",
                tur_adi(&a),
                tur_adi(&b)
            )),
        },
        Token::Eksi => {
            let (a, b) = sayisal_cift("Çıkarma", &sol, &sag)?;
            sonlu_sayi("Çıkarma", a - b)
        }
        Token::Carpi => {
            let (a, b) = sayisal_cift("Çarpma", &sol, &sag)?;
            sonlu_sayi("Çarpma", a * b)
        }
        Token::Bolnu => {
            let (a, b) = sayisal_cift("Bölme", &sol, &sag)?;
            if b == 0.0 {
                Err("Sıfıra bölme hatası".to_string())
            } else {
                sonlu_sayi("Bölme", a / b)
            }
        }
        Token::Mod => {
            let (a, b) = sayisal_cift("Kalan", &sol, &sag)?;
            if b == 0.0 {
                Err("Sıfıra göre kalan hesaplanamaz".to_string())
            } else {
                sonlu_sayi("Kalan", a % b)
            }
        }
        Token::Kucuktur | Token::Buyuktur | Token::KucukEsit | Token::BuyukEsit => {
            let sonuc = match (&sol, &sag) {
                (Deger::Sayi(a), Deger::Sayi(b)) if a.is_finite() && b.is_finite() => {
                    match operator {
                        Token::Kucuktur => a < b,
                        Token::Buyuktur => a > b,
                        Token::KucukEsit => a <= b,
                        Token::BuyukEsit => a >= b,
                        _ => return Err("İç hata: geçersiz karşılaştırma operatörü".to_string()),
                    }
                }
                (Deger::Metin(a), Deger::Metin(b)) => match operator {
                    Token::Kucuktur => a < b,
                    Token::Buyuktur => a > b,
                    Token::KucukEsit => a <= b,
                    Token::BuyukEsit => a >= b,
                    _ => return Err("İç hata: geçersiz karşılaştırma operatörü".to_string()),
                },
                (Deger::Sayi(_), Deger::Sayi(_)) => {
                    return Err("Karşılaştırma sonlu sayılar gerektirir".to_string())
                }
                _ => {
                    return Err(format!(
                        "Karşılaştırma iki sayı veya iki metin gerektirir; {} ve {} geldi",
                        tur_adi(&sol),
                        tur_adi(&sag)
                    ))
                }
            };
            Ok(Deger::Sayi(if sonuc { 1.0 } else { 0.0 }))
        }
        _ => Err(format!("Desteklenmeyen ikili operatör: {operator}")),
    }
}

/// `koleksiyon[indeks]` okumasının normatif sonucu. Liste ve metin sıfır
/// tabanlı tamsayı indeks, sözlük ve nesne metin anahtar alır; bulunmayan
/// anahtar `boş` döner.
pub fn koleksiyon_erisimi(koleksiyon: Deger, indeks: Deger) -> Result<Deger, String> {
    fn sayisal_indeks(deger: f64, uzunluk: usize, islem: &str) -> Result<usize, String> {
        if !deger.is_finite() || deger < 0.0 || deger.fract() != 0.0 {
            return Err(format!(
                "{islem}: indeks negatif olmayan tamsayı olmalı; {deger} geldi"
            ));
        }
        if deger >= uzunluk as f64 {
            return Err(format!(
                "{islem}: indeks sınır dışında: {deger} (uzunluk {uzunluk})"
            ));
        }
        Ok(deger as usize)
    }
    match (koleksiyon, indeks) {
        (Deger::Liste(ogeler), Deger::Sayi(sayi)) => {
            let ogeler = ogeler
                .try_borrow()
                .map_err(|_| "Liste erişimi: hedef kullanımda".to_string())?;
            let indeks = sayisal_indeks(sayi, ogeler.len(), "Liste erişimi")?;
            Ok(ogeler[indeks].clone())
        }
        (Deger::Metin(metin), Deger::Sayi(sayi)) => {
            let indeks = sayisal_indeks(sayi, metin.chars().count(), "Metin erişimi")?;
            metin
                .chars()
                .nth(indeks)
                .map(|karakter| Deger::Metin(karakter.to_string()))
                .ok_or_else(|| "Metin erişimi: indeks çözülemedi".to_string())
        }
        (Deger::Sozluk(alanlar), Deger::Metin(anahtar)) => alanlar
            .try_borrow()
            .map_err(|_| "Sözlük erişimi: hedef kullanımda".to_string())
            .map(|alanlar| alanlar.get(&anahtar).cloned().unwrap_or(Deger::Bos)),
        (Deger::Nesne { alanlar, .. }, Deger::Metin(anahtar)) => alanlar
            .try_borrow()
            .map_err(|_| "Nesne erişimi: hedef kullanımda".to_string())
            .map(|alanlar| alanlar.get(&anahtar).cloned().unwrap_or(Deger::Bos)),
        (koleksiyon, indeks) => Err(format!(
            "{koleksiyon} değerine {indeks} indeksiyle erişilemez"
        )),
    }
}

/// `her <ad> <kaynak> için` döngüsünün yinelediği anlık öğe listesi.
pub fn yinelenebilir_ogeler(kaynak: Deger) -> Result<Vec<Deger>, String> {
    match kaynak {
        Deger::Liste(items) => items
            .try_borrow()
            .map(|items| items.clone())
            .map_err(|_| "Yineleme sırasında liste kullanımda".to_string()),
        Deger::Metin(text) => Ok(text
            .chars()
            .map(|ch| Deger::Metin(ch.to_string()))
            .collect()),
        Deger::Sozluk(map) => {
            let map = map
                .try_borrow()
                .map_err(|_| "Yineleme sırasında sözlük kullanımda".to_string())?;
            let mut keys: Vec<String> = map.keys().cloned().collect();
            keys.sort();
            Ok(keys.into_iter().map(Deger::Metin).collect())
        }
        _ => Err("Yineleme yalnızca liste, metin veya sözlük üzerinde yapılabilir".to_string()),
    }
}

/// `koleksiyon[indeks] = değer olsun` atamasının normatif uygulaması.
pub fn koleksiyon_atama(
    koleksiyon: Deger,
    indeks: Deger,
    deger: Deger,
    max_items: usize,
) -> Result<(), String> {
    match (koleksiyon, indeks) {
        (Deger::Liste(l), Deger::Sayi(i)) => {
            let mut values = l
                .try_borrow_mut()
                .map_err(|_| "Liste ataması hedefi kullanımda".to_string())?;
            let index = crate::builtins::indeks_dogrula(i, values.len(), "Liste ataması")?;
            values[index] = deger;
            Ok(())
        }
        (Deger::Sozluk(m), Deger::Metin(key)) => {
            crate::builtins::insert_keyed_value(&m, key, deger, max_items, "Sözlük ataması")
        }
        (Deger::Nesne { alanlar, .. }, Deger::Metin(key)) => {
            crate::builtins::insert_keyed_value(&alanlar, key, deger, max_items, "Nesne ataması")
        }
        (container, index) => Err(format!(
            "{} değerine {} indeksiyle atama yapılamaz",
            container, index
        )),
    }
}

/// `liste'ye değer'i ekle` komutunun normatif uygulaması.
pub fn liste_ekle(liste: Deger, deger: Deger, max_items: usize) -> Result<(), String> {
    let Deger::Liste(list) = liste else {
        return Err("Liste ekleme hedefi liste olmalıdır".to_string());
    };
    let additions = if let Deger::Liste(values) = &deger {
        values
            .try_borrow()
            .map(|values| values.clone())
            .map_err(|_| "Eklenecek liste kullanımda".to_string())?
    } else {
        vec![deger]
    };
    let mut list = list
        .try_borrow_mut()
        .map_err(|_| "Hedef liste kullanımda".to_string())?;
    let next_length = list
        .len()
        .checked_add(additions.len())
        .ok_or_else(|| "Liste uzunluğu taştı".to_string())?;
    if next_length > max_items {
        return Err(format!(
            "Liste eleman sınırı aşıldı: {} > {}",
            next_length, max_items
        ));
    }
    list.extend(additions);
    Ok(())
}

/// `liste'den indeks'i çıkar` komutunun normatif uygulaması.
pub fn liste_cikar(liste: Deger, indeks: Deger) -> Result<(), String> {
    let final_idx = if let Deger::Liste(index_list) = &indeks {
        let index_list = index_list
            .try_borrow()
            .map_err(|_| "İndeks listesi kullanımda".to_string())?;
        if index_list.len() != 1 {
            return Err("Liste çıkarma indeks sarmalayıcısı tek elemanlı olmalıdır".to_string());
        }
        index_list[0].clone()
    } else {
        indeks
    };
    let (Deger::Liste(list), Deger::Sayi(index)) = (liste, final_idx) else {
        return Err("Liste çıkarma hedefi liste, indeks ise sayı olmalıdır".to_string());
    };
    let mut list = list
        .try_borrow_mut()
        .map_err(|_| "Hedef liste kullanımda".to_string())?;
    let index = crate::builtins::indeks_dogrula(index, list.len(), "Liste çıkarma")?;
    list.remove(index);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{dogru_mu, esit_mi, ikili_islem};
    use crate::gc::Gc;
    use crate::token::Token;
    use crate::value::Deger;
    use std::collections::HashMap;

    #[test]
    fn bos_sozluk_ve_liste_yanlistir() {
        assert!(!dogru_mu(&Deger::Liste(Gc::new(Vec::new()))).unwrap());
        assert!(!dogru_mu(&Deger::Sozluk(Gc::new(HashMap::new()))).unwrap());
    }

    #[test]
    fn sayisal_operator_metni_sayiya_cevirmez() {
        let error = ikili_islem(
            &Token::Carpi,
            Deger::Metin("2".to_string()),
            Deger::Sayi(3.0),
        )
        .expect_err("metin örtük olarak sayıya çevrilmemeli");
        assert!(error.contains("iki sayı"));
    }

    #[test]
    fn sonlu_olmayan_aritmetik_sonucu_reddedilir() {
        let error = ikili_islem(&Token::Carpi, Deger::Sayi(f64::MAX), Deger::Sayi(f64::MAX))
            .expect_err("taşan sonuç reddedilmeli");
        assert!(error.contains("sonlu sayı"));
    }

    #[test]
    fn dongusel_listeler_esitlikte_yigin_tasirmadan_karsilastirilir() {
        let left = Gc::new(Vec::new());
        let right = Gc::new(Vec::new());
        left.borrow_mut().push(Deger::Liste(Gc::clone(&left)));
        right.borrow_mut().push(Deger::Liste(Gc::clone(&right)));
        assert!(esit_mi(
            &Deger::Liste(Gc::clone(&left)),
            &Deger::Liste(Gc::clone(&right))
        )
        .expect("Eş yapılı döngüler karşılaştırılabilmeli"));

        left.borrow_mut().push(Deger::Sayi(1.0));
        right.borrow_mut().push(Deger::Sayi(2.0));
        assert!(!esit_mi(&Deger::Liste(left), &Deger::Liste(right))
            .expect("Farklı döngüler karşılaştırılabilmeli"));
    }

    #[test]
    fn aktif_borclu_koleksiyon_sessiz_sonuca_donusmez() {
        let list = Gc::new(vec![Deger::Sayi(1.0)]);
        let other = Gc::new(vec![Deger::Sayi(1.0)]);
        let _borrow = list.borrow_mut();
        assert!(dogru_mu(&Deger::Liste(Gc::clone(&list)))
            .expect_err("Doğruluk borrow çakışmasını bildirmeli")
            .contains("kullanımda"));
        assert!(
            esit_mi(&Deger::Liste(Gc::clone(&list)), &Deger::Liste(other))
                .expect_err("Eşitlik borrow çakışmasını bildirmeli")
                .contains("kullanımda")
        );
    }
}
