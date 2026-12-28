use crate::ast::{Ifade, Komut};
use crate::error::HumaError;
use crate::lexer::Lexer;
use crate::token::Token;
use crate::yigin::yigini_koru;

/// Ayrıştırıcının kabul ettiği en derin komut/ifade yuvalaması.
///
/// Ayrıştırıcı, yorumlayıcı, bytecode derleyicisi ve AST'nin `Drop`
/// uygulaması ağacı ev sahibi yığınında özyinelemeli dolaşır. Sınır aşan
/// kaynak, yığın taşmasıyla süreci düşürmek yerine konumlu sözdizimi
/// hatasıyla reddedilir. Sayım tutucudur: bir düğümün derinliğine, onu
/// çevreleyen blok ve alt ifade yuvalaması da eklenir.
pub const MAKS_YUVALAMA_DERINLIGI: usize = 200;

pub struct Parser {
    lexer: Lexer,
    current_token: Token,
    peek_token: Token,
    current_pos: (usize, usize),
    peek_pos: (usize, usize),
    errors: Vec<HumaError>,
    /// Şu an açık olan komut ve birincil ifade çerçevelerinin sayısı.
    yuvalama: usize,
    /// En son ayrıştırılan ifade alt ağacının derinliği.
    son_derinlik: usize,
    /// Yuvalama sınırı aşıldığında ayrıştırma kaynağın sonuna atlanır.
    durduruldu: bool,
    /// Bir önceki token'ın başladığı satır.
    onceki_satir: usize,
    /// Mevcut fonksiyon gövdesi içinde açık döngü sayısı; `devam`/`kır`
    /// yalnız sıfırdan büyükken geçerlidir.
    dongu_derinligi: usize,
}

impl Parser {
    fn atama_ifadesini_ayir(ifade: Ifade) -> Result<(Ifade, Ifade), Ifade> {
        match ifade {
            Ifade::IkiliIslem {
                sol,
                operator: Token::Esittir,
                sag,
            } => Ok((*sol, *sag)),
            Ifade::IkiliIslem { sol, operator, sag }
                if matches!(operator, Token::Ve | Token::Veya) =>
            {
                match Self::atama_ifadesini_ayir(*sol) {
                    Ok((hedef, sol_deger)) => Ok((
                        hedef,
                        Ifade::IkiliIslem {
                            sol: Box::new(sol_deger),
                            operator,
                            sag,
                        },
                    )),
                    Err(sol) => Err(Ifade::IkiliIslem {
                        sol: Box::new(sol),
                        operator,
                        sag,
                    }),
                }
            }
            other => Err(other),
        }
    }

    pub fn new(mut lexer: Lexer) -> Self {
        let current_token = lexer.next_token();
        let current_pos = lexer.get_token_pos();
        let peek_token = lexer.next_token();
        let peek_pos = lexer.get_token_pos();
        Self {
            lexer,
            current_token,
            peek_token,
            current_pos,
            peek_pos,
            errors: Vec::new(),
            yuvalama: 0,
            son_derinlik: 0,
            durduruldu: false,
            onceki_satir: 0,
            dongu_derinligi: 0,
        }
    }

    fn dongu_govdesi(&mut self) -> Vec<Komut> {
        self.dongu_derinligi += 1;
        let govde = self.parse_blok();
        self.dongu_derinligi -= 1;
        govde
    }

    /// Fonksiyon ve sınıf gövdeleri çevreleyen döngüyü görmez: içlerindeki
    /// `devam`/`kır` dıştaki döngüye ulaşamaz.
    fn dongu_disi<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let onceki = std::mem::replace(&mut self.dongu_derinligi, 0);
        let sonuc = f(self);
        self.dongu_derinligi = onceki;
        sonuc
    }

    fn dongu_kontrolu(&mut self, komut: Komut, ad: &str) -> Option<Komut> {
        if self.dongu_derinligi == 0 {
            self.error(&format!("{ad} komutu yalnızca döngü içinde kullanılabilir"));
            self.next_token();
            return None;
        }
        self.next_token();
        if self.current_token == Token::NoktaliVirgul {
            self.next_token();
        }
        Some(komut)
    }

    /// Mevcut token önceki token'la aynı satırda mı? Komut başlatabilen
    /// sözcükler (`yazdır`, `döndür`, `yükle`) ile `(` ve `[` yalnız aynı
    /// satırdaysa önceki ifadeye sonek olarak bağlanır; yeni satırda yeni bir
    /// komut başlatırlar.
    fn ayni_satirda(&self) -> bool {
        self.current_pos.0 == self.onceki_satir
    }

    /// Yuvalama sınırını aşan kaynağı tek bir tanıyla reddeder ve kalan
    /// token'ları tüketir; böylece hiçbir katman sınırdan derin ağaç görmez.
    fn yuvalama_siniri_asildi(&mut self) {
        if !self.durduruldu {
            self.error(&format!(
                "İç içe geçme derinliği {} sınırını aşıyor; kodu ara değişkenlere veya fonksiyonlara bölün",
                MAKS_YUVALAMA_DERINLIGI
            ));
            self.durduruldu = true;
        }
        while self.current_token != Token::Son {
            self.next_token();
        }
    }

    /// Çevreleyen yuvalamayla birlikte `derinlik` sınırı aşıyorsa ayrıştırmayı durdurur.
    fn derinligi_denetle(&mut self, derinlik: usize) -> bool {
        if self.yuvalama + derinlik > MAKS_YUVALAMA_DERINLIGI {
            self.yuvalama_siniri_asildi();
            false
        } else {
            true
        }
    }

    fn yuvalamaya_gir(&mut self) -> bool {
        if self.durduruldu || self.yuvalama >= MAKS_YUVALAMA_DERINLIGI {
            self.yuvalama_siniri_asildi();
            return false;
        }
        self.yuvalama += 1;
        true
    }

    fn next_token(&mut self) {
        self.onceki_satir = self.current_pos.0;
        self.current_token = self.peek_token.clone();
        self.current_pos = self.peek_pos;
        self.peek_token = self.lexer.next_token();
        self.peek_pos = self.lexer.get_token_pos();
    }

    fn error(&mut self, msg: &str) {
        // Durdurulmuş ayrıştırmadaki takip hataları yalnız gürültüdür.
        if self.durduruldu {
            return;
        }
        self.errors.push(HumaError::SyntaxError {
            line: self.current_pos.0,
            col: self.current_pos.1,
            message: msg.to_string(),
        });
    }

    fn consume(&mut self, expected: Token) -> bool {
        if self.current_token == expected {
            self.next_token();
            true
        } else {
            let msg = format!("{} bekleniyordu ama {} geldi", expected, self.current_token);
            self.error(&msg);
            // Hata durumunda ilerlemezsek sonsuz döngü olabilir.
            // Eğer mevcut token beklenen değilse, onu yutalım ki döngü kırılabilsin.
            if self.current_token != Token::Son {
                self.next_token();
            }
            false
        }
    }

    /// Tanılar `errors` içinde birikir; dışarıya yalnız
    /// `parse_program_with_diagnostics` açıktır, böylece hiçbir çağıran
    /// sözdizimi hatalarını sessizce atamaz.
    fn parse_program(&mut self) -> Vec<Komut> {
        let mut komutlar = Vec::new();
        while self.current_token != Token::Son {
            let start_pos = self.current_pos;
            if let Some(komut) = self.parse_konumlu_komut() {
                komutlar.push(komut);
            }
            // Güvenlik: parse_komut bir şey tüketmediyse zorla ilerlet
            if self.current_pos == start_pos && self.current_token != Token::Son {
                self.error("ayrıştırıcı bu komutta ilerleyemedi");
                self.next_token();
            }
        }
        komutlar
    }

    /// Programı ayrıştırır ve toplanan tüm sözdizimi tanılarını döndürür.
    /// Tanı listesi boş değilse AST yalnız araç desteği (LSP) içindir;
    /// yürütülmemelidir.
    pub fn parse_program_with_diagnostics(&mut self) -> (Vec<Komut>, Vec<HumaError>) {
        let program = self.parse_program();
        let errors = std::mem::take(&mut self.errors);
        (program, errors)
    }
}

/// Etkileşimli REPL girdisinin ayrıştırılmış biçimi.
#[derive(Debug)]
pub enum ReplInput {
    Komutlar(Vec<Komut>),
    Ifade(Ifade),
}

/// REPL girdisini geçerli tek bir ifade ise `ReplInput::Ifade`, değilse
/// komut dizisi olarak ayrıştırır.
pub fn parse_repl_input(source: &str) -> Result<ReplInput, HumaError> {
    let mut expr_parser = Parser::new(Lexer::new(source));
    if expr_parser.current_token == Token::Son {
        return match expr_parser.errors.into_iter().next() {
            Some(err) => Err(err),
            None => Ok(ReplInput::Komutlar(Vec::new())),
        };
    }
    let expr = expr_parser.parse_ifade();
    if expr_parser.errors.is_empty() && expr_parser.current_token == Token::Son {
        return Ok(ReplInput::Ifade(expr));
    }
    let mut stmt_parser = Parser::new(Lexer::new(source));
    let (komutlar, errors) = stmt_parser.parse_program_with_diagnostics();
    match errors.into_iter().next() {
        Some(err) => Err(err),
        None => Ok(ReplInput::Komutlar(komutlar)),
    }
}

impl Parser {
    /// Komut özyinelemesinin (blok, fonksiyon ve sınıf gövdesi) tek girişi.
    fn parse_komut(&mut self) -> Option<Komut> {
        if !self.yuvalamaya_gir() {
            return None;
        }
        let komut = yigini_koru(|| self.parse_komut_ic());
        self.yuvalama -= 1;
        komut
    }

    fn parse_komut_ic(&mut self) -> Option<Komut> {
        match self.current_token.clone() {
            // dene { } hata var ise { }
            Token::Dene => self.parse_dene(),

            Token::Yazdir => {
                self.next_token();
                let ifade = self.parse_ifade();
                if self.current_token == Token::NoktaliVirgul {
                    self.next_token();
                }
                Some(Komut::YazdirKomutu(ifade))
            }

            Token::Dondur => {
                self.next_token();
                let ifade = self.parse_ifade();
                if self.current_token == Token::NoktaliVirgul {
                    self.next_token();
                }
                Some(Komut::DondurKomutu(ifade))
            }

            Token::Yukle => {
                self.next_token();
                match self.current_token.clone() {
                    Token::Metin(yol) => {
                        self.next_token();
                        let takma_ad = if self.current_token == Token::Olarak {
                            self.next_token();
                            match self.current_token.clone() {
                                Token::Tanimlayici(ad) => {
                                    self.next_token();
                                    Some(ad)
                                }
                                gelen => {
                                    self.error(&format!(
                                        "'olarak' sonrasında modül adı bekleniyordu ama {} geldi",
                                        gelen
                                    ));
                                    return None;
                                }
                            }
                        } else {
                            None
                        };
                        if self.current_token == Token::NoktaliVirgul {
                            self.next_token();
                        }
                        Some(Komut::YukleKomutu { yol, takma_ad })
                    }
                    gelen => {
                        self.error(&format!(
                            "yükle komutundan sonra modül yolu bekleniyordu ama {} geldi",
                            gelen
                        ));
                        if self.current_token != Token::Son {
                            self.next_token();
                        }
                        None
                    }
                }
            }

            Token::NoktaliVirgul => {
                self.next_token();
                None
            }

            Token::Devam => self.dongu_kontrolu(Komut::Devam, "devam"),

            Token::Kir => self.dongu_kontrolu(Komut::Kir, "kır"),

            Token::Her => self.parse_her_icin(),

            // Identifier ile başlayan komutlar — özel kalıpları kontrol et
            Token::Tanimlayici(_) => {
                let ad = match &self.current_token {
                    Token::Tanimlayici(name) => name.clone(),
                    _ => {
                        self.errors.push(HumaError::SyntaxError {
                            line: self.current_pos.0,
                            col: self.current_pos.1,
                            message: "İç ayrıştırıcı hatası: tanımlayıcı bekleniyordu".to_string(),
                        });
                        return None;
                    }
                };
                // Peek ile hızlı kontrol: fonksiyon/sınıf/liste tanımı
                match self.peek_token {
                    Token::Fonksiyon => {
                        self.next_token(); // identifier yut
                        return self.parse_fonksiyon_tanimi(ad);
                    }
                    Token::Sinif => {
                        self.next_token(); // identifier yut
                        return self.parse_sinif_tanimi(ad);
                    }
                    Token::ListeAnahtar => {
                        self.next_token(); // identifier yut
                        self.next_token(); // 'liste' yut
                        self.consume(Token::Olsun);
                        if self.current_token == Token::NoktaliVirgul {
                            self.next_token();
                        }
                        return Some(Komut::ListeOlustur { ad });
                    }
                    _ => {}
                }

                // Genel durum: ifade parse et (= dahil), sonra postfix kontrol
                self.parse_genel_ifade_komutu()
            }

            // kendisi'nin alan = değer olsun
            Token::Kendisi => self.parse_kendisi_komutu(),

            // Diğer tüm token'lar (sayı, metin, parantez, köşeli, doğru, yanlış, değil, eksi vb.)
            _ => self.parse_genel_ifade_komutu(),
        }
    }

    fn parse_konumlu_komut(&mut self) -> Option<Komut> {
        let (satir, sutun) = self.current_pos;
        self.parse_komut().map(|komut| Komut::Konumlu {
            komut: Box::new(komut),
            satir,
            sutun,
        })
    }

    /// Genel ifade tabanlı komut: ifade parse et, ardından postfix kontroller
    fn parse_genel_ifade_komutu(&mut self) -> Option<Komut> {
        let konum = self.current_pos;
        let ifade = self.parse_ifade();
        self.parse_ifade_devam(ifade, konum)
    }

    /// İfade parse edildikten sonra postfix kontrolleri yap
    fn parse_ifade_devam(&mut self, ifade: Ifade, komut_konumu: (usize, usize)) -> Option<Komut> {
        // Postfix: uzunluğu
        let ifade = if self.current_token == Token::Uzunlugu {
            self.next_token();
            Ifade::Uzunluk(Box::new(ifade))
        } else {
            ifade
        };

        // Doğal liste ekleme: `liste'ye değer'i ekle`.
        // Yönelme token'ı olmadığı zaman iki ardışık satırdan ayırt edilemezdi.
        if self.current_token == Token::Yonelme {
            self.next_token();
            if Self::ifade_baslatabilir(&self.current_token) {
                let saved_lexer = self.lexer.clone();
                let saved_curr = self.current_token.clone();
                let saved_peek = self.peek_token.clone();
                let saved_pos = self.current_pos;
                let saved_peek_pos = self.peek_pos;
                let saved_errors_len = self.errors.len();
                let value = self.parse_ifade();
                if self.current_token == Token::Ekle {
                    self.next_token();
                    if self.current_token == Token::NoktaliVirgul {
                        self.next_token();
                    }
                    return Some(Komut::ListeEkle {
                        liste: ifade,
                        deger: value,
                    });
                }
                self.lexer = saved_lexer;
                self.current_token = saved_curr;
                self.peek_token = saved_peek;
                self.current_pos = saved_pos;
                self.peek_pos = saved_peek_pos;
                self.errors.truncate(saved_errors_len);
            }
        }

        // Doğal liste çıkarma: `liste'den indeks'i çıkar`.
        // Ayrılma token'ı aralık döngüsünde de kullanılır. `çıkar` gelmezse
        // token akışını ekten önceki hâline döndürürüz; böylece aşağıdaki aralık
        // ayrıştırıcısı aynı Türkçe eki yapısal olarak tüketebilir.
        if self.current_token == Token::Ayrilma {
            let saved_lexer = self.lexer.clone();
            let saved_curr = self.current_token.clone();
            let saved_peek = self.peek_token.clone();
            let saved_pos = self.current_pos;
            let saved_peek_pos = self.peek_pos;
            let saved_errors_len = self.errors.len();

            self.next_token();
            if Self::ifade_baslatabilir(&self.current_token) {
                let index = self.parse_ifade();
                if self.current_token == Token::Cikar {
                    self.next_token();
                    if self.current_token == Token::NoktaliVirgul {
                        self.next_token();
                    }
                    return Some(Komut::ListeCikar {
                        liste: ifade,
                        indeks: index,
                    });
                }
                self.lexer = saved_lexer;
                self.current_token = saved_curr;
                self.peek_token = saved_peek;
                self.current_pos = saved_pos;
                self.peek_pos = saved_peek_pos;
                self.errors.truncate(saved_errors_len);
            }
        }

        // olsun → ifadeyi assignment olarak yeniden yorumla
        // x = 5 olsun → DegiskenTanimla { ad: x, deger: 5 }
        // SınıfAdı() olsun → DegiskenTanimla ??? — hayır, o yukarıda identifier seviyesinde
        if self.current_token == Token::Olsun {
            self.next_token();
            if self.current_token == Token::NoktaliVirgul {
                self.next_token();
            }
            // İfadeyi decompose et: IkiliIslem { sol: Degisken(ad), op: Esittir, sag: deger } → DegiskenTanimla
            if let Ok((sol, sag)) = Self::atama_ifadesini_ayir(ifade.clone()) {
                match sol {
                    Ifade::Degisken(ad) => return Some(Komut::DegiskenTanimla { ad, deger: sag }),
                    Ifade::NesneErisim { nesne, ozellik } => {
                        return Some(Komut::NesneAlaniAtama {
                            nesne: *nesne,
                            ozellik,
                            deger: sag,
                        });
                    }
                    Ifade::KendisiErisim { ozellik } => {
                        return Some(Komut::NesneAlaniAtama {
                            nesne: Ifade::Degisken("kendisi".to_string()),
                            ozellik,
                            deger: sag,
                        });
                    }
                    Ifade::ListeErisim { liste, indeks } => {
                        return Some(Komut::IfadeKomutu(Ifade::IkiliIslem {
                            sol: Box::new(Ifade::ListeErisim { liste, indeks }),
                            operator: Token::Esittir,
                            sag: Box::new(sag),
                        }));
                    }
                    _ => {
                        self.error(
                            "atamanın sol tarafı bir değişken, nesne alanı veya liste öğesi olmalıdır",
                        );
                        return None;
                    }
                }
            }
            // Sadece ifade + olsun (sonucu at)
            return Some(Komut::IfadeKomutu(ifade));
        }

        // Postfix: yazdır
        if self.current_token == Token::Yazdir && self.ayni_satirda() {
            self.next_token();
            if self.current_token == Token::NoktaliVirgul {
                self.next_token();
            }
            return Some(Komut::YazdirKomutu(ifade));
        }

        // Postfix: döndür
        if self.current_token == Token::Dondur && self.ayni_satirda() {
            self.next_token();
            if self.current_token == Token::NoktaliVirgul {
                self.next_token();
            }
            return Some(Komut::DondurKomutu(ifade));
        }

        // Postfix: yükle
        if self.current_token == Token::Yukle && self.ayni_satirda() {
            self.next_token();
            if self.current_token == Token::NoktaliVirgul {
                self.next_token();
            }
            if let Ifade::Metin(yol) = ifade {
                return Some(Komut::YukleKomutu {
                    yol,
                    takma_ad: None,
                });
            }
            return None;
        }

        // Kanonik açık modül dışa aktarımı: `değer'i dışa aktar`
        if self.current_token == Token::Disa {
            self.next_token();
            if !self.consume(Token::Aktar) {
                return None;
            }
            if self.current_token == Token::NoktaliVirgul {
                self.next_token();
            }
            if let Ifade::Degisken(ad) = ifade {
                return Some(Komut::DisaAktar(ad));
            }
            self.error("yalnızca adlandırılmış bir değer dışa aktarılabilir");
            return None;
        }

        // Postfix: soru eki (mi / mı / mu / mü)
        if self.current_token == Token::Mi {
            self.next_token();
        }

        // ifade ise { gövde } [yoksa { gövde }]
        if self.current_token == Token::Ise {
            return self.parse_ise_komutu(ifade);
        }

        // i = 0'dan 10'a kadar { ... } veya i = 0'dan (n - 1)'e kadar { ... }
        //
        // Ayrılma eki lexer'da bilinçli olarak yapısal bir token'dır. Üst sınırı
        // ayrıştırmadan önce bu token tüketilmezse parser `Ayrilma` ile başlayan
        // sahte bir ifade üretir ve geçerli Türkçe aralık sözdizimini atama sanır.
        if let Ifade::IkiliIslem {
            sol,
            operator: Token::Esittir,
            sag,
        } = &ifade
        {
            if let Ifade::Degisken(ad) = sol.as_ref() {
                if self.current_token == Token::Ayrilma {
                    let saved_lexer = self.lexer.clone();
                    let saved_curr = self.current_token.clone();
                    let saved_peek = self.peek_token.clone();
                    let saved_pos = self.current_pos;
                    let saved_peek_pos = self.peek_pos;
                    let saved_errors_len = self.errors.len();

                    self.next_token();
                    let bitis_cand = self.parse_veya();
                    if self.current_token == Token::Yonelme {
                        self.next_token();
                    }
                    if self.current_token == Token::Kadar || self.current_token == Token::AcikSuskun
                    {
                        let ad = ad.clone();
                        let baslangic = (**sag).clone();
                        let bitis = bitis_cand;
                        if self.current_token == Token::Kadar {
                            self.next_token(); // 'kadar' yut
                        }
                        if self.current_token == Token::AcikSuskun {
                            self.next_token(); // '{' yut
                        }
                        let govde = self.dongu_govdesi();
                        return Some(Komut::AralikDongusu {
                            degisken: ad,
                            baslangic,
                            bitis,
                            govde,
                        });
                    } else {
                        self.lexer = saved_lexer;
                        self.current_token = saved_curr;
                        self.peek_token = saved_peek;
                        self.current_pos = saved_pos;
                        self.peek_pos = saved_peek_pos;
                        self.errors.truncate(saved_errors_len);
                    }
                }
            }
        }

        // ifade olduğu sürece { gövde }
        if self.current_token == Token::Oldugu {
            return self.parse_oldugu_surece(ifade);
        }

        // Postfix: ekle
        if self.current_token == Token::Ekle {
            self.next_token();
            if self.current_token == Token::NoktaliVirgul {
                self.next_token();
            }
            if let Ifade::ListeErisim { liste, indeks } = ifade {
                return Some(Komut::ListeEkle {
                    liste: *liste,
                    deger: *indeks,
                });
            }
            self.error("'ekle' biçimi: liste'ye değer'i ekle");
            return None;
        }

        // Postfix: çıkar
        if self.current_token == Token::Cikar {
            self.next_token();
            if self.current_token == Token::NoktaliVirgul {
                self.next_token();
            }
            if let Ifade::ListeErisim { liste, indeks } = ifade {
                return Some(Komut::ListeCikar {
                    liste: *liste,
                    indeks: *indeks,
                });
            }
            self.error("'çıkar' biçimi: liste'den indeks'i çıkar");
            return None;
        }

        if self.current_token == Token::NoktaliVirgul {
            self.next_token();
        }
        self.kullanilmayan_ifadeyi_reddet(ifade, komut_konumu)
    }

    /// `olsun`'suz ifade komutu yalnız yan etkisi için çalıştırılan bir çağrı
    /// olabilir. Diğer ifadelerin değeri sessizce atılırdı; bu da bir satırın
    /// iki komuta bölünmesini gizlerdi (`"a" + 5'i f'i yazdır` →
    /// `"a" + 5` atılır, `f` yazdırılır).
    fn kullanilmayan_ifadeyi_reddet(
        &mut self,
        ifade: Ifade,
        (satir, sutun): (usize, usize),
    ) -> Option<Komut> {
        fn cagri_mi(ifade: &Ifade) -> bool {
            match ifade {
                Ifade::Cagri { .. } => true,
                Ifade::Bekle(ic) => cagri_mi(ic),
                _ => false,
            }
        }
        if cagri_mi(&ifade) {
            return Some(Komut::IfadeKomutu(ifade));
        }
        let message = if matches!(
            ifade,
            Ifade::IkiliIslem {
                operator: Token::Esittir,
                ..
            }
        ) {
            "Atama komutu 'olsun' ile bitmelidir (ör. 'x = 5 olsun'); eşitlik karşılaştırması için değeri bir koşulda veya ifadede kullanın"
        } else {
            "İfadenin değeri kullanılmıyor; yazdırmak için '…'yı yazdır', bilerek atmak için '… olsun' kullanın"
        };
        if !self.durduruldu {
            self.errors.push(HumaError::SyntaxError {
                line: satir,
                col: sutun,
                message: message.to_string(),
            });
        }
        None
    }

    /// kendisi'nin alan = değer olsun veya kendisi'nin alan ifadesi
    fn parse_kendisi_komutu(&mut self) -> Option<Komut> {
        // 'kendisi' yi ifade olarak parse et (parse_temel handle edecek)
        let konum = self.current_pos;
        let ifade = self.parse_ifade();
        self.parse_ifade_devam(ifade, konum)
    }

    /// isim fonksiyon olsun [param, ... alsın] { gövde }
    fn parse_fonksiyon_tanimi(&mut self, ad: String) -> Option<Komut> {
        self.consume(Token::Fonksiyon);
        self.consume(Token::Olsun);

        let mut params = Vec::new();
        if self.current_token != Token::AcikSuskun {
            while let Token::Tanimlayici(s) = self.current_token.clone() {
                params.push(s);
                self.next_token();
                if self.current_token == Token::Virgul {
                    self.next_token();
                } else {
                    break;
                }
            }
            self.consume(Token::Alsin);
        }

        self.consume(Token::AcikSuskun);
        let govde = self.dongu_disi(Self::parse_blok);
        Some(Komut::FonksiyonTanimla {
            ad,
            parametreler: params,
            govde,
        })
    }

    /// isim sınıf olsun { metotlar }
    fn parse_sinif_tanimi(&mut self, ad: String) -> Option<Komut> {
        self.consume(Token::Sinif);
        self.consume(Token::Olsun);
        self.consume(Token::AcikSuskun);

        let metotlar = self.dongu_disi(|parser| {
            let mut metotlar = Vec::new();
            while parser.current_token != Token::KapaliSuskun && parser.current_token != Token::Son
            {
                if let Some(m) = parser.parse_komut() {
                    metotlar.push(m);
                }
            }
            metotlar
        });
        self.consume(Token::KapaliSuskun);
        Some(Komut::SinifTanimla { ad, metotlar })
    }

    /// ifade ise { gövde } [yoksa { gövde }]
    fn parse_ise_komutu(&mut self, kosul: Ifade) -> Option<Komut> {
        self.consume(Token::Ise);
        self.consume(Token::AcikSuskun);
        let govde = self.parse_blok();
        let mut degilse_govde = None;
        if self.current_token == Token::Yoksa {
            self.next_token();
            if self.current_token != Token::AcikSuskun {
                let else_kosul = self.parse_ifade();
                if let Some(inner_if) = self.parse_ise_komutu(else_kosul) {
                    degilse_govde = Some(vec![inner_if]);
                }
            } else {
                self.consume(Token::AcikSuskun);
                degilse_govde = Some(self.parse_blok());
            }
        }
        Some(Komut::EgerKomutu {
            kosul,
            govde,
            degilse_govde,
        })
    }

    /// ifade olduğu sürece { gövde }
    fn parse_oldugu_surece(&mut self, kosul: Ifade) -> Option<Komut> {
        self.consume(Token::Oldugu);
        self.consume(Token::Surece);
        self.consume(Token::AcikSuskun);
        let govde = self.dongu_govdesi();
        Some(Komut::DonguKomutu { kosul, govde })
    }

    /// her öğe kaynak için { gövde }
    fn parse_her_icin(&mut self) -> Option<Komut> {
        self.consume(Token::Her);
        let degisken = match self.current_token.clone() {
            Token::Tanimlayici(ad) => {
                self.next_token();
                ad
            }
            gelen => {
                self.error(&format!(
                    "'her' sonrasında döngü değişkeni adı bekleniyordu ama {} geldi",
                    gelen
                ));
                if self.current_token != Token::Son {
                    self.next_token();
                }
                return None;
            }
        };
        let kaynak = self.parse_ifade();
        if !self.consume(Token::Icin) {
            return None;
        }
        if !self.consume(Token::AcikSuskun) {
            return None;
        }
        let govde = self.dongu_govdesi();
        Some(Komut::HerIcinDongusu {
            degisken,
            kaynak,
            govde,
        })
    }

    /// dene { } yakala hata { }
    /// Veya eski: dene { } hata var ise { }
    fn parse_dene(&mut self) -> Option<Komut> {
        self.consume(Token::Dene);
        self.consume(Token::AcikSuskun);
        let dene_govde = self.parse_blok();

        let mut hata_degisken = None;
        if self.current_token == Token::Yakala {
            self.next_token();
            match &self.current_token {
                Token::Tanimlayici(s) => {
                    hata_degisken = Some(s.clone());
                    self.next_token();
                }
                Token::HataAnahtar => {
                    hata_degisken = Some("hata".to_string());
                    self.next_token();
                }
                _ => {}
            }
        } else {
            // Geriye dönük uyumluluk: hata var ise
            self.consume(Token::HataAnahtar);
            self.consume(Token::Var);
            self.consume(Token::Ise);
        }

        self.consume(Token::AcikSuskun);
        let hata_govde = self.parse_blok();
        Some(Komut::DeneKomutu {
            dene_govde,
            hata_degisken,
            hata_govde,
        })
    }

    fn parse_blok(&mut self) -> Vec<Komut> {
        let mut komutlar = Vec::new();
        while self.current_token != Token::KapaliSuskun && self.current_token != Token::Son {
            let start_pos = self.current_pos;
            if let Some(komut) = self.parse_konumlu_komut() {
                komutlar.push(komut);
            }
            // Güvenlik: parse_komut bir şey tüketmediyse zorla ilerlet
            if self.current_pos == start_pos
                && self.current_token != Token::Son
                && self.current_token != Token::KapaliSuskun
            {
                self.error("ayrıştırıcı bu blok komutunda ilerleyemedi");
                self.next_token();
            }
        }
        self.consume(Token::KapaliSuskun);
        komutlar
    }

    // ─── İfade Ayrıştırma (Expression Parsing) ─────────────────────

    pub fn parse_ifade(&mut self) -> Ifade {
        self.parse_veya()
    }

    fn ifade_baslatabilir(token: &Token) -> bool {
        matches!(
            token,
            Token::Bekle
                | Token::Degil
                | Token::Eksi
                | Token::Sayi(_)
                | Token::Metin(_)
                | Token::Tanimlayici(_)
                | Token::Dogru
                | Token::Yanlis
                | Token::Kendisi
                | Token::AcikParantez
                | Token::AcikKose
                | Token::AcikSuskun
                | Token::Fonksiyon
                | Token::HataAnahtar
        )
    }

    /// Sol birleşimli ikili işlem zinciri: `alt (op alt)*`.
    fn parse_ikili_zincir(&mut self, alt: fn(&mut Self) -> Ifade, operatorler: &[Token]) -> Ifade {
        let mut sol = alt(self);
        let mut derinlik = self.son_derinlik;
        while operatorler.contains(&self.current_token) {
            let operator = self.current_token.clone();
            self.next_token();
            let sag = alt(self);
            derinlik = derinlik.max(self.son_derinlik) + 1;
            if !self.derinligi_denetle(derinlik) {
                self.son_derinlik = 1;
                return Ifade::Bos;
            }
            sol = Ifade::IkiliIslem {
                sol: Box::new(sol),
                operator,
                sag: Box::new(sag),
            };
        }
        self.son_derinlik = derinlik;
        sol
    }

    fn parse_veya(&mut self) -> Ifade {
        self.parse_ikili_zincir(Self::parse_ve, &[Token::Veya])
    }

    fn parse_ve(&mut self) -> Ifade {
        self.parse_ikili_zincir(Self::parse_esitlik, &[Token::Ve])
    }

    /// `=` koşulda eşitlik denetimidir; atama yalnız cümle sonundaki `olsun` ile olur.
    fn parse_esitlik(&mut self) -> Ifade {
        self.parse_ikili_zincir(
            Self::parse_karsilastirma,
            &[Token::EsitEsittir, Token::EsitDegil, Token::Esittir],
        )
    }

    fn parse_karsilastirma(&mut self) -> Ifade {
        self.parse_ikili_zincir(
            Self::parse_toplama,
            &[
                Token::Buyuktur,
                Token::Kucuktur,
                Token::BuyukEsit,
                Token::KucukEsit,
            ],
        )
    }

    fn parse_toplama(&mut self) -> Ifade {
        self.parse_ikili_zincir(Self::parse_carpma, &[Token::Arti, Token::Eksi])
    }

    fn parse_carpma(&mut self) -> Ifade {
        self.parse_ikili_zincir(
            Self::parse_birincil,
            &[Token::Carpi, Token::Bolnu, Token::Mod],
        )
    }

    fn parse_birincil(&mut self) -> Ifade {
        // Her ifade özyinelemesi (parantez, argüman, tekli işlem) buradan geçer.
        if !self.yuvalamaya_gir() {
            self.son_derinlik = 1;
            return Ifade::Bos;
        }
        let ifade = yigini_koru(|| self.parse_birincil_ic());
        self.yuvalama -= 1;
        ifade
    }

    fn parse_birincil_ic(&mut self) -> Ifade {
        match self.current_token {
            Token::Bekle => {
                self.next_token();
                let ic = self.parse_birincil();
                self.son_derinlik += 1;
                Ifade::Bekle(Box::new(ic))
            }
            Token::Degil => {
                self.next_token();
                let ic = self.parse_birincil();
                self.son_derinlik += 1;
                Ifade::MantıksalDegil(Box::new(ic))
            }
            Token::Eksi => {
                self.next_token();
                let ic = self.parse_birincil();
                self.son_derinlik += 1;
                Ifade::IkiliIslem {
                    sol: Box::new(Ifade::Sayi(0.0)),
                    operator: Token::Eksi,
                    sag: Box::new(ic),
                }
            }
            _ => self.parse_temel(),
        }
    }

    /// Belirli keyword'leri değişken adı olarak döndür (context-sensitive ayrıştırma)
    fn keyword_degisken_olarak(&mut self) -> Option<Ifade> {
        let ad = match &self.current_token {
            Token::HataAnahtar => "hata".to_string(),
            _ => return None,
        };
        self.next_token();
        Some(Ifade::Degisken(ad))
    }

    fn parse_temel(&mut self) -> Ifade {
        // Yaprak düğümlerin derinliği 1'dir; parantez ve koleksiyonlar kendi
        // alt ağaçlarının derinliğini `son_derinlik` içine yazar.
        self.son_derinlik = 1;
        let mut node = match self.current_token.clone() {
            Token::Sayi(n) => {
                self.next_token();
                Ifade::Sayi(n)
            }
            Token::Metin(ref s) => {
                let v = Ifade::Metin(s.clone());
                self.next_token();
                v
            }
            Token::Tanimlayici(ref s) => {
                let v = Ifade::Degisken(s.clone());
                self.next_token();
                v
            }
            Token::Dogru => {
                self.next_token();
                Ifade::Dogru
            }
            Token::Yanlis => {
                self.next_token();
                Ifade::Yanlis
            }
            Token::Kendisi => {
                self.consume(Token::Kendisi);
                if self.current_token == Token::Nin {
                    self.next_token();
                    if let Token::Tanimlayici(ref s) = self.current_token {
                        let oz = s.clone();
                        self.next_token();
                        if self.current_token == Token::Iyelik {
                            self.next_token();
                        }
                        Ifade::KendisiErisim { ozellik: oz }
                    } else {
                        Ifade::Degisken("kendisi".to_string())
                    }
                } else {
                    Ifade::Degisken("kendisi".to_string())
                }
            }
            Token::AcikParantez => {
                self.next_token();
                let expr = self.parse_ifade();
                self.consume(Token::KapaliParantez);
                expr
            }
            Token::AcikKose => self.parse_liste(),
            Token::AcikSuskun => self.parse_sozluk(),
            Token::Fonksiyon => self.parse_anonim_fonksiyon(),
            // Bazı keyword'ler değişken adı olarak da kullanılabilir (örn: `hata`, `var`)
            _ => {
                if let Some(v) = self.keyword_degisken_olarak() {
                    v
                } else {
                    let gelen = self.current_token.clone();
                    self.error(&format!("İfade bekleniyordu ama {} geldi", gelen));
                    self.next_token();
                    Ifade::Bos
                }
            }
        };

        // Postfix operatörler
        let mut derinlik = self.son_derinlik;
        loop {
            match self.current_token {
                Token::AcikParantez => {
                    if matches!(node, Ifade::Sayi(_)) || !self.ayni_satirda() {
                        break;
                    }
                    let call_pos = self.current_pos;
                    self.next_token();
                    let (args, arg_derinligi) = self.parse_arguman_listesi();
                    derinlik = derinlik.max(arg_derinligi) + 1;
                    node = Ifade::Cagri {
                        fonksiyon: Box::new(node),
                        argumanlar: args,
                        pos: call_pos,
                    };
                }
                Token::AcikKose if self.ayni_satirda() => {
                    self.next_token();
                    let i = self.parse_ifade();
                    derinlik = derinlik.max(self.son_derinlik) + 1;
                    self.consume(Token::KapaliKose);
                    node = Ifade::ListeErisim {
                        liste: Box::new(node),
                        indeks: Box::new(i),
                    };
                }
                Token::Nokta => {
                    self.next_token();
                    if let Token::Tanimlayici(ref s) = self.current_token {
                        let oz = s.clone();
                        self.next_token();
                        derinlik += 1;
                        node = Ifade::NesneErisim {
                            nesne: Box::new(node),
                            ozellik: oz,
                        };
                    } else {
                        break;
                    }
                }
                Token::Nin => {
                    self.next_token();
                    if self.current_token == Token::Uzunlugu {
                        self.next_token();
                        derinlik += 1;
                        node = Ifade::Uzunluk(Box::new(node));
                    } else if self.current_token == Token::AcikParantez {
                        // Metot çağrısı: nesne'nin (arg1, arg2) metot'u
                        let call_pos = self.current_pos;
                        self.next_token();
                        let (args, arg_derinligi) = self.parse_arguman_listesi();
                        // Metot çağrısı NesneErisim içeren bir Cagri düğümüdür.
                        derinlik = (derinlik + 1).max(arg_derinligi) + 1;
                        if let Token::Tanimlayici(ref s) = self.current_token {
                            let oz = s.clone();
                            self.next_token();
                            if self.current_token == Token::Iyelik {
                                self.next_token();
                            }
                            // Opsiyonel "çağır"
                            if self.current_token == Token::Cagir {
                                self.next_token();
                            }
                            // Nesne erişimini bir çağrıya dönüştür
                            node = Ifade::Cagri {
                                fonksiyon: Box::new(Ifade::NesneErisim {
                                    nesne: Box::new(node),
                                    ozellik: oz,
                                }),
                                argumanlar: args,
                                pos: call_pos,
                            };
                        } else {
                            break;
                        }
                    } else if let Token::Tanimlayici(ref s) = self.current_token {
                        let oz = s.clone();
                        self.next_token();
                        if self.current_token == Token::Iyelik {
                            self.next_token();
                        }
                        derinlik += 1;
                        node = Ifade::NesneErisim {
                            nesne: Box::new(node),
                            ozellik: oz,
                        };
                    } else {
                        break;
                    }
                }
                Token::Uzunlugu => {
                    self.next_token();
                    derinlik += 1;
                    node = Ifade::Uzunluk(Box::new(node));
                }
                Token::Ile => {
                    let call_pos = self.current_pos;
                    self.next_token();
                    let mut args = vec![node.clone()];
                    let mut arg_derinligi = derinlik;
                    loop {
                        // Doğal çağrıda üst düzey `ve`, mantıksal işlem değil
                        // argüman ayıracıdır. Mantıksal bir argüman parantezle
                        // açıkça yazılabilir: `x ile (a ve b)'yi f`.
                        args.push(self.parse_esitlik());
                        arg_derinligi = arg_derinligi.max(self.son_derinlik);
                        if matches!(self.current_token, Token::Ve | Token::Ile) {
                            self.next_token();
                        } else {
                            break;
                        }
                    }
                    if let Token::Tanimlayici(ref s) = self.current_token {
                        let ad = s.clone();
                        self.next_token();
                        // Opsiyonel "çağır"
                        if self.current_token == Token::Cagir {
                            self.next_token();
                        }
                        derinlik = arg_derinligi + 1;
                        node = Ifade::Cagri {
                            fonksiyon: Box::new(Ifade::Degisken(ad)),
                            argumanlar: args,
                            pos: call_pos,
                        };
                    } else {
                        break;
                    }
                }
                _ => break,
            }
            // Yalnız bir postfix uygulandıysa buraya gelinir.
            if !self.derinligi_denetle(derinlik) {
                self.son_derinlik = 1;
                return Ifade::Bos;
            }
        }
        self.son_derinlik = derinlik;
        node
    }

    /// `(` sonrasından başlayıp `)` dahil argümanları okur; en derin argümanı da döndürür.
    fn parse_arguman_listesi(&mut self) -> (Vec<Ifade>, usize) {
        let mut args = Vec::new();
        let mut derinlik = 0;
        if self.current_token != Token::KapaliParantez {
            loop {
                args.push(self.parse_ifade());
                derinlik = derinlik.max(self.son_derinlik);
                if self.current_token == Token::Virgul {
                    self.next_token();
                } else {
                    break;
                }
            }
        }
        self.consume(Token::KapaliParantez);
        (args, derinlik)
    }

    fn parse_liste(&mut self) -> Ifade {
        self.next_token(); // '[' yut
        let mut el = Vec::new();
        let mut derinlik = 0;
        if self.current_token != Token::KapaliKose {
            loop {
                el.push(self.parse_ifade());
                derinlik = derinlik.max(self.son_derinlik);
                if self.current_token == Token::Virgul {
                    self.next_token();
                } else {
                    break;
                }
            }
        }
        self.consume(Token::KapaliKose);
        self.son_derinlik = derinlik + 1;
        Ifade::Liste(el)
    }

    fn parse_sozluk(&mut self) -> Ifade {
        self.next_token(); // '{' yut
        let mut ciftler = Vec::new();
        let mut derinlik = 0;
        if self.current_token != Token::KapaliSuskun {
            loop {
                let anahtar = self.parse_ifade();
                derinlik = derinlik.max(self.son_derinlik);
                self.consume(Token::IkiNokta);
                let deger = self.parse_ifade();
                derinlik = derinlik.max(self.son_derinlik);
                ciftler.push((anahtar, deger));
                if self.current_token == Token::Virgul {
                    self.next_token();
                } else {
                    break;
                }
            }
        }
        self.consume(Token::KapaliSuskun);
        self.son_derinlik = derinlik + 1;
        Ifade::Sozluk(ciftler)
    }

    fn parse_anonim_fonksiyon(&mut self) -> Ifade {
        self.consume(Token::Fonksiyon);
        self.consume(Token::Olsun);

        let mut params = Vec::new();
        if self.current_token != Token::AcikSuskun {
            while let Token::Tanimlayici(s) = self.current_token.clone() {
                params.push(s);
                self.next_token();
                if self.current_token == Token::Virgul {
                    self.next_token();
                } else {
                    break;
                }
            }
            if self.current_token == Token::Alsin {
                self.next_token();
            }
        }

        self.consume(Token::AcikSuskun);
        // Gövde komutları kendi yuvalama sayımıyla ayrıştırılır; ifade
        // ağacına tek düğüm olarak katılır.
        let govde = self.dongu_disi(Self::parse_blok);
        self.son_derinlik = 1;
        Ifade::FonksiyonIfadesi {
            parametreler: params,
            govde,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Parser;
    use crate::ast::{Ifade, Komut};
    use crate::lexer::Lexer;
    use crate::token::Token;

    #[test]
    fn komut_ve_cagri_konumlari_token_baslangiclarini_gosterir() {
        let mut parser = Parser::new(Lexer::new("\n  f()"));
        let (program, diagnostics) = parser.parse_program_with_diagnostics();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert_eq!(program.len(), 1);

        let Komut::Konumlu {
            komut,
            satir,
            sutun,
        } = &program[0]
        else {
            panic!("Komut kaynak konumu taşımalıdır");
        };
        assert_eq!((*satir, *sutun), (2, 3));
        let Komut::IfadeKomutu(Ifade::Cagri { pos, .. }) = komut.as_ref() else {
            panic!("İfade çağrı olmalıdır");
        };
        assert_eq!(*pos, (2, 4));
    }

    #[test]
    fn yakala_hata_kanonik_hata_degiskenini_baglar() {
        let mut parser = Parser::new(Lexer::new(
            "dene { 1 / 0 olsun } yakala hata { hata'yı yazdır }",
        ));
        let (program, diagnostics) = parser.parse_program_with_diagnostics();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Komut::Konumlu { komut, .. } = &program[0] else {
            panic!("Komut kaynak konumu taşımalıdır");
        };
        let Komut::DeneKomutu { hata_degisken, .. } = komut.as_ref() else {
            panic!("Komut dene/yakala olmalıdır");
        };
        assert_eq!(hata_degisken.as_deref(), Some("hata"));
    }

    #[test]
    fn ayrilmis_sozcukleri_genel_degisken_adi_olarak_kabul_etmez() {
        for word in ["var", "ekle", "çıkar", "mi"] {
            let source = format!("{word} = 1 olsun");
            let mut parser = Parser::new(Lexer::new(&source));
            let (_, diagnostics) = parser.parse_program_with_diagnostics();
            assert!(
                !diagnostics.is_empty(),
                "{word} ayrılmış sözcük olarak kalmalıdır"
            );
        }
    }

    fn yuvalama_tanilari(kaynak: &str) -> Vec<String> {
        let mut parser = Parser::new(Lexer::new(kaynak));
        let (_, diagnostics) = parser.parse_program_with_diagnostics();
        diagnostics.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn sinir_asan_yuvalama_tek_konumlu_taniyla_reddedilir() {
        let n = 20_000;
        let kaynaklar = [
            format!("x = {}1{} olsun", "(".repeat(n), ")".repeat(n)),
            format!("x = {}1{} olsun", "[".repeat(n), "]".repeat(n)),
            format!("x = {}1{} olsun", "{\"a\": ".repeat(n), "}".repeat(n)),
            format!("x = {}1 olsun", "- ".repeat(n)),
            format!("x = {}1 olsun", "değil ".repeat(n)),
            format!("x = 1{} olsun", " + 1".repeat(n)),
            format!("x = 1{} olsun", " * 1".repeat(n)),
            format!("x = a{} olsun", ".b".repeat(n)),
            format!("x = a{} olsun", "[0]".repeat(n)),
            format!("x = {}1 f olsun", "1 ile ".repeat(n)),
            format!("{}{}", "doğru ise {\n".repeat(n), "}".repeat(n)),
            format!("{}{}", "a sınıf olsun {\n".repeat(n), "}".repeat(n)),
        ];
        for kaynak in &kaynaklar {
            let tanilar = yuvalama_tanilari(kaynak);
            assert_eq!(tanilar.len(), 1, "{:.40}: {tanilar:?}", kaynak);
            assert!(
                tanilar[0].contains("İç içe geçme derinliği 200"),
                "{:.40}: {tanilar:?}",
                kaynak
            );
        }
    }

    #[test]
    fn sinir_altindaki_yuvalama_kabul_edilir() {
        let n = 150;
        let kaynaklar = [
            format!("x = {}1{} olsun", "(".repeat(n), ")".repeat(n)),
            format!("x = {}1{} olsun", "[".repeat(n), "]".repeat(n)),
            format!("x = {}1 olsun", "- ".repeat(n)),
            format!("x = 1{} olsun", " + 1".repeat(n)),
            format!("x = a{} olsun", ".b".repeat(n)),
            format!("{}{}", "doğru ise {\n".repeat(n), "}".repeat(n)),
        ];
        for kaynak in &kaynaklar {
            let tanilar = yuvalama_tanilari(kaynak);
            assert!(tanilar.is_empty(), "{:.40}: {tanilar:?}", kaynak);
        }
    }

    fn komutlar(kaynak: &str) -> (Vec<Komut>, Vec<String>) {
        let mut parser = Parser::new(Lexer::new(kaynak));
        let (program, diagnostics) = parser.parse_program_with_diagnostics();
        let program = program
            .into_iter()
            .map(|komut| match komut {
                Komut::Konumlu { komut, .. } => *komut,
                other => other,
            })
            .collect();
        (
            program,
            diagnostics.iter().map(ToString::to_string).collect(),
        )
    }

    #[test]
    fn degeri_atilan_cagri_disi_ifade_reddedilir() {
        // Eskiden iki komuta bölünüp "Sonuç: " + 5 sessizce atılıyor,
        // faktöriyel fonksiyonunun kendisi yazdırılıyordu.
        for kaynak in [
            "\"Sonuç: \" + 5'i faktöriyel'i yazdır",
            "1 + 2",
            "x",
            "x'i f",
            "a ekle",
            "a çıkar",
        ] {
            let (_, tanilar) = komutlar(kaynak);
            assert!(!tanilar.is_empty(), "{kaynak} reddedilmeli");
        }
        let (_, tanilar) = komutlar("1 + 2");
        assert!(tanilar[0].contains("Satır 1, Sütun 1"), "{tanilar:?}");
        assert!(tanilar[0].contains("değeri kullanılmıyor"), "{tanilar:?}");
    }

    #[test]
    fn yan_etkili_cagri_ve_bilerek_atilan_ifade_kabul_edilir() {
        for kaynak in ["f()", "a.b(1)", "1 ile 2'yi f", "bekle f()", "1 + 2 olsun"] {
            let (_, tanilar) = komutlar(kaynak);
            assert!(tanilar.is_empty(), "{kaynak}: {tanilar:?}");
        }
    }

    #[test]
    fn yeni_satirdaki_komut_sozcugu_onceki_ifadeye_baglanmaz() {
        let (program, tanilar) = komutlar("f()\nyazdır \"mesaj\"");
        assert!(tanilar.is_empty(), "{tanilar:?}");
        assert!(matches!(
            &program[0],
            Komut::IfadeKomutu(Ifade::Cagri { .. })
        ));
        assert!(matches!(&program[1], Komut::YazdirKomutu(Ifade::Metin(m)) if m == "mesaj"));

        let (program, tanilar) = komutlar("f()\ndöndür 1");
        assert!(tanilar.is_empty(), "{tanilar:?}");
        assert!(matches!(&program[1], Komut::DondurKomutu(Ifade::Sayi(_))));

        // `f()` sonrasındaki yeni satır parantezi çağrı değil yeni ifadedir.
        let (program, tanilar) = komutlar("f()\n(1)'i yazdır");
        assert!(tanilar.is_empty(), "{tanilar:?}");
        assert_eq!(program.len(), 2);
        let (program, tanilar) = komutlar("f()\n[1]'i yazdır");
        assert!(tanilar.is_empty(), "{tanilar:?}");
        assert_eq!(program.len(), 2);

        // Aynı satırdaki sonek biçimleri değişmez.
        let (program, tanilar) = komutlar("f(1)'i yazdır\na[0]'ı döndür");
        assert!(tanilar.is_empty(), "{tanilar:?}");
        assert!(matches!(
            &program[0],
            Komut::YazdirKomutu(Ifade::Cagri { .. })
        ));
        assert!(matches!(
            &program[1],
            Komut::DondurKomutu(Ifade::ListeErisim { .. })
        ));
    }

    #[test]
    fn dongu_disindaki_devam_ve_kir_reddedilir() {
        for kaynak in [
            "kır",
            "devam",
            "doğru ise { kır }",
            "f fonksiyon olsun { kır }",
            "i = 1'den 3'e kadar { f = fonksiyon olsun { devam } olsun }",
            "doğru olduğu sürece { a sınıf olsun { kır } }",
        ] {
            let (_, tanilar) = komutlar(kaynak);
            assert_eq!(tanilar.len(), 1, "{kaynak}: {tanilar:?}");
            assert!(tanilar[0].contains("yalnızca döngü içinde"), "{tanilar:?}");
        }
        for kaynak in [
            "doğru olduğu sürece { kır }",
            "i = 1'den 3'e kadar { doğru ise { devam } }",
            "doğru olduğu sürece { dene { kır } yakala { devam } }",
            "f fonksiyon olsun { doğru olduğu sürece { kır } }",
        ] {
            let (_, tanilar) = komutlar(kaynak);
            assert!(tanilar.is_empty(), "{kaynak}: {tanilar:?}");
        }
    }

    #[test]
    fn rastgele_bayt_kaynaklari_ayristiriciyi_cokertmez() {
        // Bu test gerçek libFuzzer hedefinin hızlı ve her platformda çalışan
        // regresyon karşılığıdır. UTF-8 olmayan girdi kayıplı dönüştürülür;
        // ayrıştırıcının sonucu hata olabilir ama panik veya sonsuz döngü olamaz.
        let mut state = 0x6a09_e667_f3bc_c909_u64;
        for case_index in 0..4_096_usize {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let length = (state as usize) % 257;
            let mut bytes = Vec::with_capacity(length);
            for byte_index in 0..length {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push((state as u8).wrapping_add((case_index ^ byte_index) as u8));
            }
            let source = String::from_utf8_lossy(&bytes);
            let mut parser = Parser::new(Lexer::new(&source));
            let _ = parser.parse_program_with_diagnostics();
        }
    }

    #[test]
    fn dogal_cagri_ve_sozcugunu_arguman_ayiraci_yapar() {
        let mut parser = Parser::new(Lexer::new(
            "1 ile 2 ve 3'ü topla3\nx ile (doğru ve yanlış)'ı denetle",
        ));
        let (program, diagnostics) = parser.parse_program_with_diagnostics();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");

        let Komut::Konumlu { komut, .. } = &program[0] else {
            panic!("İlk komut konumlu olmalı");
        };
        let Komut::IfadeKomutu(Ifade::Cagri { argumanlar, .. }) = komut.as_ref() else {
            panic!("İlk komut çağrı olmalı");
        };
        assert_eq!(argumanlar.len(), 3);

        let Komut::Konumlu { komut, .. } = &program[1] else {
            panic!("İkinci komut konumlu olmalı");
        };
        let Komut::IfadeKomutu(Ifade::Cagri { argumanlar, .. }) = komut.as_ref() else {
            panic!("İkinci komut çağrı olmalı");
        };
        assert_eq!(argumanlar.len(), 2);
        assert!(matches!(
            argumanlar[1],
            Ifade::IkiliIslem {
                operator: Token::Ve,
                ..
            }
        ));
    }

    #[test]
    fn turkce_ayrilma_ve_yonelme_ekli_araliklari_ayristirir() {
        let kaynak = r#"
            n = 4 olsun
            i = 0'dan (n - 1)'e kadar { i'yi yazdır }
            j = 1'den n'ye kadar { j'yi yazdır }
        "#;
        let mut parser = Parser::new(Lexer::new(kaynak));
        let (program, diagnostics) = parser.parse_program_with_diagnostics();

        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let range_count = program
            .iter()
            .filter(|command| {
                matches!(
                    command,
                    Komut::Konumlu { komut, .. }
                        if matches!(komut.as_ref(), Komut::AralikDongusu { .. })
                )
            })
            .count();
        assert_eq!(range_count, 2);
    }

    #[test]
    fn yonelme_eki_dogal_liste_eklemeyi_ayristirir() {
        let mut parser = Parser::new(Lexer::new("sayılar'a [1, 2]'yi ekle"));
        let (program, diagnostics) = parser.parse_program_with_diagnostics();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let Komut::Konumlu { komut, .. } = &program[0] else {
            panic!("Komut konumlu olmalı");
        };
        assert!(matches!(komut.as_ref(), Komut::ListeEkle { .. }));
    }

    #[test]
    fn ayrilma_eki_dogal_liste_cikarmayi_ayristirir() {
        let mut parser = Parser::new(Lexer::new("öğeler'den 0'ı çıkar"));
        let (program, diagnostics) = parser.parse_program_with_diagnostics();
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        assert!(matches!(
            program.first(),
            Some(Komut::Konumlu { komut, .. })
                if matches!(komut.as_ref(), Komut::ListeCikar { .. })
        ));
    }

    #[test]
    fn olsunsuz_atama_reddedilir() {
        let mut parser = Parser::new(Lexer::new("x = 5"));
        let (_, diagnostics) = parser.parse_program_with_diagnostics();
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            diagnostics[0]
                .to_string()
                .contains("'olsun' ile bitmelidir"),
            "{}",
            diagnostics[0]
        );
    }
}
