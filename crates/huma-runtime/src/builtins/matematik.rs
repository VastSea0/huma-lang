use super::EN_BUYUK_GUVENLI_SAYISAL_KIMLIK;
use crate::value::Deger;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use std::cell::RefCell;
use std::collections::HashMap;
thread_local! {
    static RNG: RefCell<SmallRng> = RefCell::new(SmallRng::from_entropy());
}

fn unary_numeric_builtin(
    args: Vec<Deger>,
    operation_name: &str,
    operation: fn(f64) -> f64,
) -> Deger {
    match args.as_slice() {
        [Deger::Sayi(value)] if value.is_finite() => {
            let result = operation(*value);
            if result.is_finite() {
                Deger::Sayi(result)
            } else {
                Deger::Hata(format!(
                    "{operation_name}: işlem sonlu olmayan sonuç üretti"
                ))
            }
        }
        [Deger::Sayi(_)] => Deger::Hata(format!("{operation_name}: sayı sonlu olmalıdır")),
        [other] => Deger::Hata(format!(
            "{operation_name}: sayı bekleniyordu; {} geldi",
            other
        )),
        _ => Deger::Hata(format!(
            "{operation_name}: tam olarak 1 argüman bekleniyordu; {} geldi",
            args.len()
        )),
    }
}

fn positive_unary_numeric_builtin(
    args: Vec<Deger>,
    operation_name: &str,
    operation: fn(f64) -> f64,
) -> Deger {
    match args.as_slice() {
        [Deger::Sayi(value)] if value.is_finite() && *value > 0.0 => {
            let result = operation(*value);
            if result.is_finite() {
                Deger::Sayi(result)
            } else {
                Deger::Hata(format!(
                    "{operation_name}: işlem sonlu olmayan sonuç üretti"
                ))
            }
        }
        [Deger::Sayi(_)] => Deger::Hata(format!("{operation_name}: pozitif ve sonlu sayı gerekir")),
        [other] => Deger::Hata(format!(
            "{operation_name}: sayı bekleniyordu; {} geldi",
            other
        )),
        _ => Deger::Hata(format!(
            "{operation_name}: tam olarak 1 argüman bekleniyordu; {} geldi",
            args.len()
        )),
    }
}

pub(crate) fn kayit_et(globals: &mut HashMap<String, Deger>) {
    globals.insert(
        "karekök".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Sayi(value)] if value.is_finite() && *value >= 0.0 => Deger::Sayi(value.sqrt()),
            [Deger::Sayi(_)] => {
                Deger::Hata("karekök: sonlu ve negatif olmayan sayı gerekir".to_string())
            }
            [other] => Deger::Hata(format!("karekök: sayı bekleniyordu; {} geldi", other)),
            _ => Deger::Hata(format!(
                "karekök: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "rastgele".to_string(),
        Deger::DahiliFonksiyon(|args| {
            if !args.is_empty() {
                return Deger::Hata(format!(
                    "rastgele: argüman beklenmiyordu; {} geldi",
                    args.len()
                ));
            }
            Deger::Sayi(rand::thread_rng().gen::<f64>())
        }),
    );

    globals.insert(
        "üs".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Sayi(base), Deger::Sayi(exponent)]
                if base.is_finite() && exponent.is_finite() =>
            {
                let result = base.powf(*exponent);
                if result.is_finite() {
                    Deger::Sayi(result)
                } else {
                    Deger::Hata("üs: işlem sonlu olmayan sonuç üretti".to_string())
                }
            }
            [Deger::Sayi(_), Deger::Sayi(_)] => {
                Deger::Hata("üs: iki sayı da sonlu olmalıdır".to_string())
            }
            [_, _] => Deger::Hata("üs: iki sayı argümanı gerekir".to_string()),
            _ => Deger::Hata(format!(
                "üs: tam olarak 2 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "ln".to_string(),
        Deger::DahiliFonksiyon(|args| positive_unary_numeric_builtin(args, "ln", f64::ln)),
    );

    globals.insert(
        "log2".to_string(),
        Deger::DahiliFonksiyon(|args| positive_unary_numeric_builtin(args, "log2", f64::log2)),
    );

    globals.insert(
        "log10".to_string(),
        Deger::DahiliFonksiyon(|args| positive_unary_numeric_builtin(args, "log10", f64::log10)),
    );

    globals.insert(
        "sin".to_string(),
        Deger::DahiliFonksiyon(|args| unary_numeric_builtin(args, "sin", f64::sin)),
    );

    globals.insert(
        "cos".to_string(),
        Deger::DahiliFonksiyon(|args| unary_numeric_builtin(args, "cos", f64::cos)),
    );

    globals.insert(
        "tan".to_string(),
        Deger::DahiliFonksiyon(|args| unary_numeric_builtin(args, "tan", f64::tan)),
    );

    globals.insert(
        "exp".to_string(),
        Deger::DahiliFonksiyon(|args| unary_numeric_builtin(args, "exp", f64::exp)),
    );

    globals.insert(
        "tavan".to_string(),
        Deger::DahiliFonksiyon(|args| unary_numeric_builtin(args, "tavan", f64::ceil)),
    );

    globals.insert(
        "taban_sayı".to_string(),
        Deger::DahiliFonksiyon(|args| unary_numeric_builtin(args, "taban_sayı", f64::floor)),
    );

    globals.insert(
        "mutlak_sayı".to_string(),
        Deger::DahiliFonksiyon(|args| unary_numeric_builtin(args, "mutlak_sayı", f64::abs)),
    );

    globals.insert(
        "işaret".to_string(),
        Deger::DahiliFonksiyon(|args| unary_numeric_builtin(args, "işaret", f64::signum)),
    );

    globals.insert(
        "sonlu_mu".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Sayi(value)] => Deger::Sayi(if value.is_finite() { 1.0 } else { 0.0 }),
            [other] => Deger::Hata(format!("sonlu_mu: sayı bekleniyordu; {} geldi", other)),
            _ => Deger::Hata(format!(
                "sonlu_mu: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "klamp".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Sayi(value), Deger::Sayi(minimum), Deger::Sayi(maximum)]
                if value.is_finite()
                    && minimum.is_finite()
                    && maximum.is_finite()
                    && minimum <= maximum =>
            {
                Deger::Sayi(value.clamp(*minimum, *maximum))
            }
            [Deger::Sayi(_), Deger::Sayi(_), Deger::Sayi(_)] => Deger::Hata(
                "klamp: sayılar sonlu ve alt sınır üst sınırdan küçük/eşit olmalıdır".to_string(),
            ),
            [_, _, _] => Deger::Hata("klamp: üç sayı argümanı gerekir".to_string()),
            _ => Deger::Hata(format!(
                "klamp: tam olarak 3 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "rastgele_tohum_ata".to_string(),
        Deger::DahiliFonksiyon(|args| match args.as_slice() {
            [Deger::Sayi(seed)]
                if seed.is_finite()
                    && *seed >= 0.0
                    && seed.fract() == 0.0
                    && *seed <= EN_BUYUK_GUVENLI_SAYISAL_KIMLIK as f64 =>
            {
                match RNG.with(|rng| {
                    rng.try_borrow_mut()
                        .map(|mut rng| *rng = SmallRng::seed_from_u64(*seed as u64))
                }) {
                    Ok(()) => Deger::Sayi(1.0),
                    Err(_) => Deger::Hata(
                        "rastgele_tohum_ata: rastgele sayı üreteci kullanımda".to_string(),
                    ),
                }
            }
            [Deger::Sayi(_)] => Deger::Hata(
                "rastgele_tohum_ata: tohum güvenli aralıkta negatif olmayan tamsayı olmalıdır"
                    .to_string(),
            ),
            [other] => Deger::Hata(format!(
                "rastgele_tohum_ata: sayı bekleniyordu; {} geldi",
                other
            )),
            _ => Deger::Hata(format!(
                "rastgele_tohum_ata: tam olarak 1 argüman bekleniyordu; {} geldi",
                args.len()
            )),
        }),
    );

    globals.insert(
        "rastgele_tamsayi".to_string(),
        Deger::DahiliFonksiyon(|args| {
            let [Deger::Sayi(minimum), Deger::Sayi(maximum)] = args.as_slice() else {
                return if args.len() == 2 {
                    Deger::Hata("rastgele_tamsayi: alt ve üst sınır sayı olmalıdır".to_string())
                } else {
                    Deger::Hata(format!(
                        "rastgele_tamsayi: tam olarak 2 argüman bekleniyordu; {} geldi",
                        args.len()
                    ))
                };
            };
            if !minimum.is_finite()
                || !maximum.is_finite()
                || minimum.fract() != 0.0
                || maximum.fract() != 0.0
                || minimum > maximum
                || minimum.abs() > EN_BUYUK_GUVENLI_SAYISAL_KIMLIK as f64
                || maximum.abs() > EN_BUYUK_GUVENLI_SAYISAL_KIMLIK as f64
            {
                return Deger::Hata(
                    "rastgele_tamsayi: güvenli aralıkta sonlu tamsayı sınırlar ve alt <= üst gerekir"
                        .to_string(),
                );
            }
            match RNG.with(|rng| {
                rng.try_borrow_mut()
                    .map(|mut rng| rng.gen_range((*minimum as i64)..=(*maximum as i64)))
            }) {
                Ok(value) => Deger::Sayi(value as f64),
                Err(_) => Deger::Hata(
                    "rastgele_tamsayi: rastgele sayı üreteci kullanımda".to_string(),
                ),
            }
        }),
    );
}
