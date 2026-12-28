use super::{json_serialize_limited, EN_FAZLA_DOSYA_BYTES};
use crate::value::Deger;
use std::collections::HashMap;

pub(crate) fn kayit_et(globals: &mut HashMap<String, Deger>) {
    globals.insert(
        "nesneden_metine".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [deger] => match deger.to_json_checked() {
                Ok(json) => match json_serialize_limited(&json, true, "nesneden_metine") {
                    Ok(text) => Deger::Metin(text),
                    Err(error) => Deger::Hata(error),
                },
                Err(error) => Deger::Hata(format!("nesneden_metine: {error}")),
            },
            _ => Deger::Hata(format!(
                "nesneden_metine: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "metinden_nesneye".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Metin(metin)] if metin.len() <= EN_FAZLA_DOSYA_BYTES => {
                match serde_json::from_str::<serde_json::Value>(metin) {
                    Ok(json) => Deger::from_json_checked(&json)
                        .unwrap_or_else(|error| Deger::Hata(format!("metinden_nesneye: {error}"))),
                    Err(error) => Deger::Hata(format!("metinden_nesneye: geçersiz JSON: {error}")),
                }
            }
            [Deger::Metin(_)] => Deger::Hata(format!(
                "metinden_nesneye: girdi {} bayt sınırını aşıyor",
                EN_FAZLA_DOSYA_BYTES
            )),
            [other] => Deger::Hata(format!(
                "metinden_nesneye: metin bekleniyordu; {} geldi",
                other
            )),
            _ => Deger::Hata(format!(
                "metinden_nesneye: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );
}
