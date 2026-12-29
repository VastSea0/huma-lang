//! Hüma kaynak kodu için tutucu, yorum koruyan ve AST eşdeğerliğini doğrulayan
//! biçimlendirici.

use crate::ast::{Ifade, Komut};
use crate::error::HumaError;
use crate::lexer::Lexer;
use crate::parser::Parser;
use crate::yigin::yigini_koru;

const INDENT: &str = "    ";

/// Geçerli Hüma kaynak kodunu 4 boşluklu blok girintisi, LF satır sonları ve
/// yorum koruma kurallarıyla biçimlendirir.
///
/// Giriş sözdizimi hatası içerirse veya biçimlenmiş çıktının AST yapısı
/// girişten saparsa hata döndürülür.
pub fn bicimle(source: &str) -> Result<String, HumaError> {
    let source = source.strip_prefix('\u{FEFF}').unwrap_or(source);
    let normalized = source.replace("\r\n", "\n").replace('\r', "\n");

    let (before_ast, before_errors) =
        Parser::new(Lexer::new(&normalized)).parse_program_with_diagnostics();
    if let Some(first) = before_errors.into_iter().next() {
        return Err(first);
    }

    let formatted = format_lines(&normalized);

    let (after_ast, after_errors) =
        Parser::new(Lexer::new(&formatted)).parse_program_with_diagnostics();
    if let Some(first) = after_errors.into_iter().next() {
        return Err(HumaError::SyntaxError {
            line: 1,
            col: 1,
            message: format!("biçimlendirme çıktısı yeniden ayrıştırılamadı: {first}"),
        });
    }

    if normalize_komutlar(before_ast) != normalize_komutlar(after_ast) {
        return Err(HumaError::SyntaxError {
            line: 1,
            col: 1,
            message: "biçimlendirme AST eşdeğerliğini koruyamadı; dosya değiştirilmedi".to_string(),
        });
    }

    Ok(formatted)
}

fn format_lines(source: &str) -> String {
    let mut out_lines: Vec<String> = Vec::new();
    let mut indent: usize = 0;
    let mut pending_blank = false;
    let mut in_string = false;

    for raw_line in source.split('\n') {
        if in_string {
            out_lines.push(raw_line.to_string());
            in_string = update_string_state(raw_line, &mut indent);
            continue;
        }

        let trimmed_end = raw_line.trim_end_matches([' ', '\t']);
        let trimmed = trimmed_end.trim_start_matches([' ', '\t']);

        if trimmed.is_empty() {
            if !out_lines.is_empty() {
                pending_blank = true;
            }
            continue;
        }

        if pending_blank {
            out_lines.push(String::new());
            pending_blank = false;
        }

        let leading_close = if trimmed.starts_with("//") {
            0
        } else {
            trimmed.chars().take_while(|&ch| ch == '}').count()
        };
        let line_indent = indent.saturating_sub(leading_close);

        let mut formatted = String::with_capacity(line_indent * INDENT.len() + trimmed.len());
        for _ in 0..line_indent {
            formatted.push_str(INDENT);
        }
        formatted.push_str(trimmed);
        out_lines.push(formatted);

        indent = line_indent;
        let rest: String = trimmed.chars().skip(leading_close).collect();
        in_string = scan_code_line(&rest, &mut indent);
    }

    while out_lines.last().is_some_and(String::is_empty) {
        out_lines.pop();
    }
    if out_lines.is_empty() {
        String::new()
    } else {
        let mut result = out_lines.join("\n");
        result.push('\n');
        result
    }
}

fn update_string_state(line: &str, indent: &mut usize) -> bool {
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            chars.next();
        } else if ch == '"' {
            let rest: String = chars.collect();
            return scan_code_line(&rest, indent);
        }
    }
    true
}

fn scan_code_line(line: &str, indent: &mut usize) -> bool {
    let mut in_string = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        if in_string {
            if ch == '\\' {
                chars.next();
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '/' if chars.peek() == Some(&'/') => break,
            '{' => *indent = indent.saturating_add(1),
            '}' => *indent = indent.saturating_sub(1),
            _ => {}
        }
    }
    in_string
}

fn normalize_komutlar(komutlar: Vec<Komut>) -> Vec<Komut> {
    komutlar
        .into_iter()
        .map(|komut| yigini_koru(|| normalize_komut(komut)))
        .collect()
}

fn normalize_komut(komut: Komut) -> Komut {
    match komut {
        Komut::Konumlu { komut, .. } => normalize_komut(*komut),
        Komut::DegiskenTanimla { ad, deger } => Komut::DegiskenTanimla {
            ad,
            deger: normalize_ifade(deger),
        },
        Komut::EgerKomutu {
            kosul,
            govde,
            degilse_govde,
        } => Komut::EgerKomutu {
            kosul: normalize_ifade(kosul),
            govde: normalize_komutlar(govde),
            degilse_govde: degilse_govde.map(normalize_komutlar),
        },
        Komut::DonguKomutu { kosul, govde } => Komut::DonguKomutu {
            kosul: normalize_ifade(kosul),
            govde: normalize_komutlar(govde),
        },
        Komut::FonksiyonTanimla {
            ad,
            parametreler,
            govde,
        } => Komut::FonksiyonTanimla {
            ad,
            parametreler,
            govde: normalize_komutlar(govde),
        },
        Komut::DondurKomutu(ifade) => Komut::DondurKomutu(normalize_ifade(ifade)),
        Komut::SinifTanimla { ad, metotlar } => Komut::SinifTanimla {
            ad,
            metotlar: normalize_komutlar(metotlar),
        },
        Komut::YazdirKomutu(ifade) => Komut::YazdirKomutu(normalize_ifade(ifade)),
        Komut::IfadeKomutu(ifade) => Komut::IfadeKomutu(normalize_ifade(ifade)),
        Komut::ListeEkle { liste, deger } => Komut::ListeEkle {
            liste: normalize_ifade(liste),
            deger: normalize_ifade(deger),
        },
        Komut::ListeCikar { liste, indeks } => Komut::ListeCikar {
            liste: normalize_ifade(liste),
            indeks: normalize_ifade(indeks),
        },
        Komut::DeneKomutu {
            dene_govde,
            hata_degisken,
            hata_govde,
        } => Komut::DeneKomutu {
            dene_govde: normalize_komutlar(dene_govde),
            hata_degisken,
            hata_govde: normalize_komutlar(hata_govde),
        },
        Komut::NesneAlaniAtama {
            nesne,
            ozellik,
            deger,
        } => Komut::NesneAlaniAtama {
            nesne: normalize_ifade(nesne),
            ozellik,
            deger: normalize_ifade(deger),
        },
        Komut::AralikDongusu {
            degisken,
            baslangic,
            bitis,
            govde,
        } => Komut::AralikDongusu {
            degisken,
            baslangic: normalize_ifade(baslangic),
            bitis: normalize_ifade(bitis),
            govde: normalize_komutlar(govde),
        },
        Komut::HerIcinDongusu {
            degisken,
            kaynak,
            govde,
        } => Komut::HerIcinDongusu {
            degisken,
            kaynak: normalize_ifade(kaynak),
            govde: normalize_komutlar(govde),
        },
        other => other,
    }
}

fn normalize_ifade(ifade: Ifade) -> Ifade {
    yigini_koru(|| match ifade {
        Ifade::Bekle(ic) => Ifade::Bekle(Box::new(normalize_ifade(*ic))),
        Ifade::IkiliIslem { sol, operator, sag } => Ifade::IkiliIslem {
            sol: Box::new(normalize_ifade(*sol)),
            operator,
            sag: Box::new(normalize_ifade(*sag)),
        },
        Ifade::MantıksalDegil(ic) => Ifade::MantıksalDegil(Box::new(normalize_ifade(*ic))),
        Ifade::Liste(ogeler) => Ifade::Liste(ogeler.into_iter().map(normalize_ifade).collect()),
        Ifade::ListeErisim { liste, indeks } => Ifade::ListeErisim {
            liste: Box::new(normalize_ifade(*liste)),
            indeks: Box::new(normalize_ifade(*indeks)),
        },
        Ifade::NesneErisim { nesne, ozellik } => Ifade::NesneErisim {
            nesne: Box::new(normalize_ifade(*nesne)),
            ozellik,
        },
        Ifade::Cagri {
            fonksiyon,
            argumanlar,
            ..
        } => Ifade::Cagri {
            fonksiyon: Box::new(normalize_ifade(*fonksiyon)),
            argumanlar: argumanlar.into_iter().map(normalize_ifade).collect(),
            pos: (0, 0),
        },
        Ifade::Uzunluk(ic) => Ifade::Uzunluk(Box::new(normalize_ifade(*ic))),
        Ifade::FonksiyonIfadesi {
            parametreler,
            govde,
        } => Ifade::FonksiyonIfadesi {
            parametreler,
            govde: normalize_komutlar(govde),
        },
        Ifade::Sozluk(ciftler) => Ifade::Sozluk(
            ciftler
                .into_iter()
                .map(|(k, v)| (normalize_ifade(k), normalize_ifade(v)))
                .collect(),
        ),
        other => other,
    })
}

#[cfg(test)]
mod tests {
    use super::bicimle;

    #[test]
    fn bloklari_yorumlari_ve_bos_satirlari_koruyarak_bicimler() {
        let kaynak = "  // başlık  \r\n\r\n\r\nx = 1 olsun   \n\n\nx > 0 ise {\n  \"evet\"'i yazdır  \n} yoksa {\n\"hayır\"'ı yazdır\n}\n\n";
        let beklenen = "// başlık\n\nx = 1 olsun\n\nx > 0 ise {\n    \"evet\"'i yazdır\n} yoksa {\n    \"hayır\"'ı yazdır\n}\n";
        let cikti = bicimle(kaynak).expect("geçerli kaynak biçimlenmeli");
        assert_eq!(cikti, beklenen);
        assert_eq!(
            bicimle(&cikti).expect("biçimlendirme idempotent olmalı"),
            beklenen
        );
    }

    #[test]
    fn metin_icindeki_suslu_parantez_ve_yorumlar_girintiyi_bozmaz() {
        let kaynak = "dene {\nmetin = \"{\" + \"} // değil\" olsun\nmetin'i yazdır\n} yakala sorun {\nsorun'u yazdır\n}";
        let beklenen = "dene {\n    metin = \"{\" + \"} // değil\" olsun\n    metin'i yazdır\n} yakala sorun {\n    sorun'u yazdır\n}\n";
        assert_eq!(bicimle(kaynak).unwrap(), beklenen);
    }

    #[test]
    fn gecersiz_sozdizimini_reddeder() {
        assert!(bicimle("x = (").is_err());
    }

    #[test]
    fn bos_girdi_bos_doner() {
        assert_eq!(bicimle("   \n\t\n").unwrap(), "");
    }
}
