use crate::ast::{Ifade, Komut};
use crate::builtin_files;
pub use crate::builtins::varsayilan_global_degiskenler;
use crate::builtins::{
    get_keyed_value, indeks_dogrula, insert_keyed_value, read_utf8_file_limited,
    INTERPRETER_MAX_CALL_DEPTH,
};
use crate::error::{HumaError, HumaResult, RuntimeDiagnostic, SourceSpan, StackFrame};
use crate::gc::{Gc, HeapSweepGuard};
use crate::token::Token;
use crate::value::{BuiltinRuntime, Deger};
use huma_syntax::yigin::yigini_koru;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct Yorumlayici {
    pub global_degiskenler: HashMap<String, Deger>,
    pub yerel_scopes: Vec<HashMap<String, Deger>>,
    pub donus_degeri: Option<Deger>,
    pub yuklenen_dosyalar: HashSet<String>,
    yuklenmekte_olan_dosyalar: HashSet<String>,
    module_namespaces: HashMap<String, HashMap<String, Deger>>,
    module_environments: HashMap<String, HashMap<String, Deger>>,
    active_exports: Vec<HashSet<String>>,
    active_module_bindings: Vec<HashSet<String>>,
    active_module_calls: Vec<String>,
    pub arama_yolları: Vec<String>,
    pub output_buffer: Option<Rc<RefCell<String>>>,
    pub call_depth: usize,
    runtime_errors: Vec<RuntimeDiagnostic>,
    current_location: Option<SourceSpan>,
    call_stack: Vec<StackFrame>,
    dongu_kontrolu: Option<DonguKontrolu>,
    dongu_derinligi: usize,
    limits: crate::limits::ExecutionLimits,
    executed_steps: u64,
    output_bytes: usize,
    task_awaiter: Option<fn(u64) -> Deger>,
    // En son bırakılmalı: diğer alanların tuttuğu heap kökleri düştükten
    // sonra sahipsiz döngüleri toplar.
    _heap_sweep: HeapSweepGuard,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DonguKontrolu {
    Devam,
    Kir,
}

impl Default for Yorumlayici {
    fn default() -> Self {
        Self::new()
    }
}

impl BuiltinRuntime for Yorumlayici {
    fn call_value(&mut self, function: Deger, args: Vec<Deger>) -> Deger {
        self.fonksiyon_cagrisi(function, args)
    }
}

impl Yorumlayici {
    pub fn new() -> Self {
        Self {
            global_degiskenler: varsayilan_global_degiskenler(),
            yerel_scopes: Vec::new(),
            donus_degeri: None,
            yuklenen_dosyalar: HashSet::new(),
            yuklenmekte_olan_dosyalar: HashSet::new(),
            module_namespaces: HashMap::new(),
            module_environments: HashMap::new(),
            active_exports: Vec::new(),
            active_module_bindings: Vec::new(),
            active_module_calls: Vec::new(),
            arama_yolları: vec![
                ".".to_string(),
                "./lib".to_string(),
                "./huma_modulleri".to_string(),
            ],
            output_buffer: None,
            call_depth: 0,
            runtime_errors: Vec::new(),
            current_location: None,
            _heap_sweep: HeapSweepGuard,
            call_stack: Vec::new(),
            dongu_kontrolu: None,
            dongu_derinligi: 0,
            limits: crate::limits::ExecutionLimits::default(),
            executed_steps: 0,
            output_bytes: 0,
            task_awaiter: None,
        }
    }

    pub fn with_limits(mut self, limits: crate::limits::ExecutionLimits) -> Result<Self, String> {
        self.limits = limits.validate()?;
        if self.limits.max_call_depth > INTERPRETER_MAX_CALL_DEPTH {
            return Err(format!(
                "Yorumlayıcı çağrı derinliği güvenli üst sınırı olan {}'ü aşamaz; \
                 daha derin çağrılar için VM kullanın",
                INTERPRETER_MAX_CALL_DEPTH
            ));
        }
        Ok(self)
    }

    pub fn fonksiyon_cagrisi(&mut self, f: Deger, args: Vec<Deger>) -> Deger {
        self.fonksiyon_cagrisi_detayli(f, args, None, None)
    }

    /// Uzun ömürlü ev sahibi döngülerinden (oyun döngüsü vb.) gelen tek
    /// bir geri çağrıyı bağımsız yürütme bütçesiyle çalıştırır.
    ///
    /// Normal program yürütmesinden kalan hata ve sayaçların sonraki kareyi
    /// zehirlemesini engeller; geri çağrı hatasını da sessiz bir `Boş` değer
    /// yerine yapılandırılmış hata olarak ev sahibine iletir.
    pub fn geri_cagri_kontrollu(&mut self, f: Deger, args: Vec<Deger>) -> HumaResult<Deger> {
        self.runtime_errors.clear();
        self.executed_steps = 0;
        self.output_bytes = 0;

        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.fonksiyon_cagrisi(f, args)
        }));
        let value = match result {
            Ok(value) => value,
            Err(payload) => {
                self.runtime_error_ekle(format!(
                    "Geri çağrı paniği güvenli biçimde yakalandı: {}",
                    crate::error::panik_mesaji(payload)
                ));
                Deger::Bos
            }
        };

        match self.runtime_errors.first() {
            Some(diagnostic) => Err(HumaError::RuntimeError(diagnostic.clone())),
            None => Ok(value),
        }
    }

    pub fn fonksiyon_cagrisi_detayli(
        &mut self,
        f: Deger,
        args: Vec<Deger>,
        nesne: Option<Deger>,
        call_site: Option<StackFrame>,
    ) -> Deger {
        if let Some(frame) = &call_site {
            self.call_stack.push(frame.clone());
        }
        let effective_call_limit = self.limits.max_call_depth.min(INTERPRETER_MAX_CALL_DEPTH);
        if self.call_depth >= effective_call_limit {
            let message = "Azami özyineleme derinliği aşıldı".to_string();
            self.runtime_error_ekle(message.clone());
            if call_site.is_some() {
                self.call_stack.pop();
            }
            return Deger::Hata(message);
        }
        let module_context = match &f {
            Deger::Fonksiyon { module_kimligi, .. } | Deger::Sinif { module_kimligi, .. } => {
                module_kimligi.clone()
            }
            _ => None,
        };
        self.call_depth += 1;
        if let Some(module_id) = &module_context {
            self.active_module_calls.push(module_id.clone());
        }

        let res = match f {
            Deger::Sinif {
                ad,
                alan_baslangic,
                module_kimligi,
                ..
            } => {
                if !args.is_empty() {
                    let message = format!(
                        "{} sınıfı kurucu argümanı kabul etmiyor; {} argüman geldi",
                        ad,
                        args.len()
                    );
                    self.runtime_error_ekle(message.clone());
                    if module_context.is_some() {
                        self.active_module_calls.pop();
                    }
                    if call_site.is_some() {
                        self.call_stack.pop();
                    }
                    self.call_depth -= 1;
                    return Deger::Hata(message);
                }
                let mut fields = HashMap::new();
                for (alan_ad, alan_ifade) in alan_baslangic.iter() {
                    let val = self.ifade_hesapla(alan_ifade);
                    if !self.runtime_errors.is_empty() {
                        break;
                    }
                    fields.insert(alan_ad.clone(), val);
                }
                Deger::Nesne {
                    sinif_adi: ad,
                    alanlar: Gc::from_cell(RefCell::new(fields)),
                    module_kimligi,
                }
            }
            Deger::Fonksiyon {
                parametreler,
                govde,
                yakalanan_kapsamlar,
                ..
            } => {
                if args.len() != parametreler.len() {
                    let message = format!(
                        "Fonksiyon {} argüman bekliyor; {} argüman geldi",
                        parametreler.len(),
                        args.len()
                    );
                    self.runtime_error_ekle(message.clone());
                    if module_context.is_some() {
                        self.active_module_calls.pop();
                    }
                    if call_site.is_some() {
                        self.call_stack.pop();
                    }
                    self.call_depth -= 1;
                    return Deger::Hata(message);
                }
                let mut yerel = HashMap::new();
                if let Some(ins) = nesne {
                    yerel.insert("kendisi".to_string(), ins);
                }
                for (i, p) in parametreler.iter().enumerate() {
                    yerel.insert(p.clone(), args[i].clone());
                }
                let onceki_kapsamlar =
                    std::mem::replace(&mut self.yerel_scopes, yakalanan_kapsamlar);
                self.yerel_scopes.push(yerel);
                let eski = self.donus_degeri.take();
                let eski_dongu_kontrolu = self.dongu_kontrolu.take();
                let eski_dongu_derinligi = self.dongu_derinligi;
                self.dongu_derinligi = 0;
                for k in govde.iter() {
                    self.komut_calistir(k);
                    if self.donus_degeri.is_some()
                        || self.dongu_kontrolu.is_some()
                        || !self.runtime_errors.is_empty()
                    {
                        break;
                    }
                }
                let res = self.donus_degeri.take().unwrap_or(Deger::Bos);
                if self.dongu_kontrolu.take().is_some() {
                    self.runtime_error_ekle(
                        "devam/kır komutu bir fonksiyonun döngüsü dışında kullanılamaz".to_string(),
                    );
                }
                self.dongu_derinligi = eski_dongu_derinligi;
                self.dongu_kontrolu = eski_dongu_kontrolu;
                self.yerel_scopes = onceki_kapsamlar;
                self.donus_degeri = eski;
                res
            }
            Deger::DahiliFonksiyon(df) => {
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| df(args))) {
                    Ok(value) => value,
                    Err(payload) => {
                        let message = format!(
                            "Yerleşik fonksiyon paniği güvenli biçimde yakalandı: {}",
                            crate::error::panik_mesaji(payload)
                        );
                        self.runtime_error_ekle(message.clone());
                        Deger::Hata(message)
                    }
                }
            }
            Deger::BaglamliDahiliFonksiyon(df) => {
                match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| df(self, args))) {
                    Ok(value) => value,
                    Err(payload) => {
                        let message = format!(
                            "Bağlamlı yerleşik fonksiyon paniği güvenli biçimde yakalandı: {}",
                            crate::error::panik_mesaji(payload)
                        );
                        self.runtime_error_ekle(message.clone());
                        Deger::Hata(message)
                    }
                }
            }
            _ => {
                let message = format!("Çağrılamayan değer: {}", f);
                self.runtime_error_ekle(message.clone());
                Deger::Hata(message)
            }
        };

        if module_context.is_some() {
            self.active_module_calls.pop();
        }
        if call_site.is_some() {
            self.call_stack.pop();
        }
        self.call_depth -= 1;
        res
    }

    pub fn with_output_buffer(mut self, buffer: Rc<RefCell<String>>) -> Self {
        self.output_buffer = Some(buffer);
        self
    }

    pub fn with_task_awaiter(mut self, awaiter: fn(u64) -> Deger) -> Self {
        self.task_awaiter = Some(awaiter);
        self
    }

    pub fn task_awaiter_ayarla(&mut self, awaiter: fn(u64) -> Deger) {
        self.task_awaiter = Some(awaiter);
    }

    fn satir_yazdir(&mut self, content: &str) {
        let byte_count = match content.len().checked_add(1) {
            Some(byte_count) => byte_count,
            None => {
                self.runtime_error_ekle("Çıktı boyutu hesaplanırken taştı".to_string());
                return;
            }
        };
        let next_output = match self.output_bytes.checked_add(byte_count) {
            Some(next_output) if next_output <= self.limits.max_output_bytes => next_output,
            _ => {
                self.runtime_error_ekle(format!(
                    "Çıktı sınırı aşıldı: en fazla {} bayt",
                    self.limits.max_output_bytes
                ));
                return;
            }
        };
        self.output_bytes = next_output;
        if let Some(buf) = self.output_buffer.clone() {
            match buf.try_borrow_mut() {
                Ok(mut output) => {
                    output.push_str(content);
                    output.push('\n');
                }
                Err(_) => self.runtime_error_ekle("Çıktı tamponu kullanımda".to_string()),
            }
        } else {
            println!("{}", content);
        }
    }

    pub fn yorumla(&mut self, komutlar: Vec<Komut>) {
        self.executed_steps = 0;
        self.output_bytes = 0;
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.yorumla_ic(&komutlar);
        }));
        if let Err(payload) = result {
            self.runtime_error_ekle(format!(
                "Çalışma zamanı paniği güvenli biçimde yakalandı: {}",
                crate::error::panik_mesaji(payload)
            ));
        }
    }

    fn yorumla_ic(&mut self, komutlar: &[Komut]) {
        for komut in komutlar {
            self.komut_calistir(komut);
            if self.donus_degeri.is_some() || !self.runtime_errors.is_empty() {
                break;
            }
        }
    }

    pub fn yorumla_kontrollu(&mut self, komutlar: Vec<Komut>) -> HumaResult<()> {
        self.runtime_errors.clear();
        self.yorumla(komutlar);
        match self.runtime_errors.first() {
            Some(diagnostic) => Err(HumaError::RuntimeError(diagnostic.clone())),
            None => Ok(()),
        }
    }

    pub fn ifade_calistir_kontrollu(&mut self, ifade: Ifade) -> HumaResult<Deger> {
        self.runtime_errors.clear();
        self.current_location = Some(SourceSpan { line: 1, column: 1 });
        let deger = self.ifade_hesapla(&ifade);
        let result = if let Some(diagnostic) = self.runtime_errors.first() {
            Err(HumaError::RuntimeError(diagnostic.clone()))
        } else if let Deger::Hata(message) = deger {
            Err(HumaError::RuntimeError(RuntimeDiagnostic {
                message,
                location: self.current_location,
                stack: self.call_stack.iter().rev().cloned().collect(),
            }))
        } else {
            Ok(deger)
        };
        self.current_location = None;
        result
    }

    pub fn runtime_hatalari(&self) -> &[RuntimeDiagnostic] {
        &self.runtime_errors
    }

    fn runtime_error_ekle(&mut self, message: String) {
        let diagnostic = RuntimeDiagnostic {
            message,
            location: self.current_location,
            stack: self.call_stack.iter().rev().cloned().collect(),
        };
        if !self.runtime_errors.contains(&diagnostic) {
            self.runtime_errors.push(diagnostic);
        }
    }

    fn adim_tuket(&mut self) -> bool {
        self.executed_steps = self.executed_steps.saturating_add(1);
        if self.executed_steps > self.limits.max_steps {
            self.runtime_error_ekle(format!(
                "Çalıştırma adım sınırı aşıldı: {}",
                self.limits.max_steps
            ));
            false
        } else {
            true
        }
    }

    fn get_degisken(&mut self, ad: &str) -> Deger {
        for scope in self.yerel_scopes.iter().rev() {
            if let Some(val) = scope.get(ad) {
                return val.clone();
            }
        }
        for module_id in self.active_module_calls.iter().rev() {
            if let Some(value) = self
                .module_environments
                .get(module_id)
                .and_then(|environment| environment.get(ad))
            {
                return value.clone();
            }
        }
        match self.global_degiskenler.get(ad).cloned() {
            Some(value) => value,
            None => {
                let message = match self.benzer_ad_onerisi(ad) {
                    Some(oneri) => {
                        format!("Tanımsız değişken: {ad}; bunu mu demek istediniz: '{oneri}'?")
                    }
                    None => format!("Tanımsız değişken: {ad}"),
                };
                self.runtime_error_ekle(message.clone());
                Deger::Hata(message)
            }
        }
    }

    fn benzer_ad_onerisi(&self, hedef: &str) -> Option<String> {
        let hedef_uzunluk = hedef.chars().count();
        if hedef_uzunluk < 2 {
            return None;
        }
        let mut en_iyi: Option<(usize, &str)> = None;
        let adaylar = self
            .yerel_scopes
            .iter()
            .rev()
            .flat_map(|scope| scope.keys().map(String::as_str))
            .chain(self.active_module_calls.iter().rev().flat_map(|module_id| {
                self.module_environments
                    .get(module_id)
                    .into_iter()
                    .flat_map(|env| env.keys().map(String::as_str))
            }))
            .chain(self.global_degiskenler.keys().map(String::as_str));
        for aday in adaylar {
            if aday == hedef {
                continue;
            }
            let mesafe = levenshtein_mesafesi(hedef, aday);
            if mesafe == 0 || mesafe > 2 || mesafe >= hedef_uzunluk {
                continue;
            }
            match en_iyi {
                None => en_iyi = Some((mesafe, aday)),
                Some((en_iyi_mesafe, en_iyi_ad))
                    if mesafe < en_iyi_mesafe || (mesafe == en_iyi_mesafe && aday < en_iyi_ad) =>
                {
                    en_iyi = Some((mesafe, aday));
                }
                _ => {}
            }
        }
        en_iyi.map(|(_, ad)| ad.to_string())
    }

    fn degisken_tanimla(&mut self, ad: String, deger: Deger) {
        if ad.contains('.') {
            let parts: Vec<&str> = ad.splitn(2, '.').collect();
            let nesne_adi = parts[0];
            let alan_adi = parts[1];
            let obj = self.get_degisken(nesne_adi);
            if let Deger::Nesne { alanlar, .. } = obj {
                let mut fields = match alanlar.try_borrow_mut() {
                    Ok(fields) => fields,
                    Err(_) => {
                        self.runtime_error_ekle("Nesne alanları kullanımda".to_string());
                        return;
                    }
                };
                if !fields.contains_key(alan_adi)
                    && fields.len() >= self.limits.max_collection_items
                {
                    self.runtime_error_ekle(format!(
                        "Nesne alan sınırı aşıldı: {}",
                        self.limits.max_collection_items
                    ));
                    return;
                }
                fields.insert(alan_adi.to_string(), deger);
                return;
            }
        }
        if let Some(scope) = self.yerel_scopes.last_mut() {
            scope.insert(ad, deger);
        } else {
            if let Some(bindings) = self.active_module_bindings.last_mut() {
                bindings.insert(ad.clone());
            }
            self.global_degiskenler.insert(ad, deger);
        }
    }

    fn komut_calistir(&mut self, komut: &Komut) {
        yigini_koru(|| self.komut_calistir_ic(komut))
    }

    fn komut_calistir_ic(&mut self, komut: &Komut) {
        if let Komut::Konumlu {
            komut,
            satir,
            sutun,
        } = komut
        {
            let previous = self.current_location.replace(SourceSpan {
                line: *satir,
                column: *sutun,
            });
            self.komut_calistir(komut);
            self.current_location = previous;
            return;
        }
        if self.donus_degeri.is_some()
            || self.dongu_kontrolu.is_some()
            || !self.runtime_errors.is_empty()
        {
            return;
        }
        if !self.adim_tuket() {
            return;
        }
        match komut {
            Komut::Konumlu {
                komut,
                satir,
                sutun,
            } => {
                let previous = self.current_location.replace(SourceSpan {
                    line: *satir,
                    column: *sutun,
                });
                self.komut_calistir(komut);
                self.current_location = previous;
            }
            Komut::YazdirKomutu(ifade) => {
                let d = self.ifade_hesapla(ifade);
                if self.runtime_errors.is_empty() {
                    match d.to_string_limited(self.limits.max_output_bytes) {
                        Ok(text) => self.satir_yazdir(&text),
                        Err(error) => self.runtime_error_ekle(error),
                    }
                }
            }
            Komut::DegiskenTanimla { ad, deger } => {
                let res = self.ifade_hesapla(deger);
                if self.runtime_errors.is_empty() {
                    self.degisken_tanimla(ad.clone(), res);
                }
            }
            Komut::EgerKomutu {
                kosul,
                govde,
                degilse_govde,
            } => {
                let r = self.ifade_hesapla(kosul);
                let condition = match self.dogruluk_kontrolu(r) {
                    Ok(condition) => condition,
                    Err(error) => {
                        self.runtime_error_ekle(error);
                        return;
                    }
                };
                if condition {
                    for k in govde {
                        self.komut_calistir(k);
                        if self.donus_degeri.is_some() {
                            break;
                        }
                    }
                } else if let Some(d) = degilse_govde {
                    for k in d {
                        self.komut_calistir(k);
                        if self.donus_degeri.is_some() {
                            break;
                        }
                    }
                }
            }
            Komut::DonguKomutu { kosul, govde } => {
                self.dongu_derinligi += 1;
                loop {
                    if !self.adim_tuket() {
                        break;
                    }
                    let r = self.ifade_hesapla(kosul);
                    let condition = match self.dogruluk_kontrolu(r) {
                        Ok(condition) => condition,
                        Err(error) => {
                            self.runtime_error_ekle(error);
                            break;
                        }
                    };
                    if !condition || self.donus_degeri.is_some() {
                        break;
                    }
                    for k in govde {
                        self.komut_calistir(k);
                        if self.donus_degeri.is_some()
                            || self.dongu_kontrolu.is_some()
                            || !self.runtime_errors.is_empty()
                        {
                            break;
                        }
                    }
                    match self.dongu_kontrolu.take() {
                        Some(DonguKontrolu::Kir) => break,
                        Some(DonguKontrolu::Devam) | None => {}
                    }
                    if !self.runtime_errors.is_empty() {
                        break;
                    }
                }
                self.dongu_derinligi = self.dongu_derinligi.saturating_sub(1);
            }
            Komut::FonksiyonTanimla {
                ad,
                parametreler,
                govde,
            } => {
                self.degisken_tanimla(
                    ad.clone(),
                    Deger::Fonksiyon {
                        parametreler: parametreler.clone(),
                        govde: Rc::from(govde.as_slice()),
                        yakalanan_kapsamlar: self.yerel_scopes.clone(),
                        module_kimligi: None,
                    },
                );
            }
            Komut::SinifTanimla { ad, metotlar } => {
                let mut ms = HashMap::new();
                // Sınıf içindeki değişken tanımlarını da işle
                let mut init_fields: Vec<(String, Ifade)> = Vec::new();
                for m in metotlar {
                    if let Komut::FonksiyonTanimla {
                        ad: m_ad,
                        parametreler,
                        govde,
                    } = m
                    {
                        ms.insert(
                            m_ad.clone(),
                            (parametreler.clone(), Rc::from(govde.as_slice())),
                        );
                    } else if let Komut::DegiskenTanimla { ad: f_ad, deger } = m {
                        init_fields.push((f_ad.clone(), deger.clone()));
                    }
                }
                self.degisken_tanimla(
                    ad.clone(),
                    Deger::Sinif {
                        ad: ad.clone(),
                        metotlar: ms,
                        alan_baslangic: Rc::from(init_fields),
                        module_kimligi: None,
                    },
                );
            }
            Komut::DondurKomutu(ifade) => {
                let v = self.ifade_hesapla(ifade);
                self.donus_degeri = Some(v);
            }
            Komut::YukleKomutu { yol, takma_ad } => self.modül_yükle(yol, takma_ad.as_deref()),
            Komut::DisaAktar(ad) => {
                if self.active_exports.is_empty() {
                    self.runtime_error_ekle(
                        "dışa aktar yalnızca yüklenen bir modül içinde kullanılabilir".to_string(),
                    );
                } else if !self.yerel_scopes.is_empty() {
                    self.runtime_error_ekle(
                        "dışa aktar yalnızca modülün üst düzeyinde kullanılabilir".to_string(),
                    );
                } else if !self.global_degiskenler.contains_key(ad)
                    && !self
                        .yerel_scopes
                        .iter()
                        .rev()
                        .any(|scope| scope.contains_key(ad))
                {
                    self.runtime_error_ekle(format!("Dışa aktarılacak değer tanımlı değil: {ad}"));
                } else if let Some(exports) = self.active_exports.last_mut() {
                    exports.insert(ad.clone());
                }
            }
            Komut::ListeOlustur { ad } => {
                self.degisken_tanimla(
                    ad.clone(),
                    Deger::Liste(Gc::from_cell(RefCell::new(Vec::new()))),
                );
            }
            Komut::ListeEkle { liste, deger } => {
                let deger_val = self.ifade_hesapla(deger);
                let liste_val = self.ifade_hesapla(liste);
                let Deger::Liste(list) = liste_val else {
                    if self.runtime_errors.is_empty() {
                        self.runtime_error_ekle("Liste ekleme hedefi liste olmalıdır".to_string());
                    }
                    return;
                };
                let additions = if let Deger::Liste(values) = &deger_val {
                    match values.try_borrow() {
                        Ok(values) => values.clone(),
                        Err(_) => {
                            self.runtime_error_ekle("Eklenecek liste kullanımda".to_string());
                            return;
                        }
                    }
                } else {
                    vec![deger_val]
                };
                let mut list = match list.try_borrow_mut() {
                    Ok(list) => list,
                    Err(_) => {
                        self.runtime_error_ekle("Hedef liste kullanımda".to_string());
                        return;
                    }
                };
                let Some(next_length) = list.len().checked_add(additions.len()) else {
                    self.runtime_error_ekle("Liste uzunluğu taştı".to_string());
                    return;
                };
                if next_length > self.limits.max_collection_items {
                    self.runtime_error_ekle(format!(
                        "Liste eleman sınırı aşıldı: {} > {}",
                        next_length, self.limits.max_collection_items
                    ));
                    return;
                }
                list.extend(additions);
            }
            Komut::ListeCikar { liste, indeks } => {
                let idx_val = self.ifade_hesapla(indeks);
                let liste_val = self.ifade_hesapla(liste);

                // Eğer indeks bir listeyse (özellikle [i] syntax'ında), ilk elemanı al
                let final_idx = if let Deger::Liste(index_list) = &idx_val {
                    let index_list = match index_list.try_borrow() {
                        Ok(index_list) => index_list,
                        Err(_) => {
                            self.runtime_error_ekle("İndeks listesi kullanımda".to_string());
                            return;
                        }
                    };
                    if index_list.len() != 1 {
                        self.runtime_error_ekle(
                            "Liste çıkarma indeks sarmalayıcısı tek elemanlı olmalıdır".to_string(),
                        );
                        return;
                    }
                    index_list[0].clone()
                } else {
                    idx_val
                };
                let (Deger::Liste(list), Deger::Sayi(index)) = (liste_val, final_idx) else {
                    self.runtime_error_ekle(
                        "Liste çıkarma hedefi liste, indeks ise sayı olmalıdır".to_string(),
                    );
                    return;
                };
                let mut list = match list.try_borrow_mut() {
                    Ok(list) => list,
                    Err(_) => {
                        self.runtime_error_ekle("Hedef liste kullanımda".to_string());
                        return;
                    }
                };
                let index = match indeks_dogrula(index, list.len(), "Liste çıkarma") {
                    Ok(index) => index,
                    Err(error) => {
                        self.runtime_error_ekle(error);
                        return;
                    }
                };
                list.remove(index);
            }
            Komut::DeneKomutu {
                dene_govde,
                hata_degisken,
                hata_govde,
            } => {
                let onceki_hatalar = std::mem::take(&mut self.runtime_errors);
                let onceki_donus = self.donus_degeri.take();
                let onceki_dongu_kontrolu = self.dongu_kontrolu.take();
                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    for k in dene_govde {
                        self.komut_calistir(k);
                        if !self.runtime_errors.is_empty()
                            || self.donus_degeri.is_some()
                            || self.dongu_kontrolu.is_some()
                        {
                            break;
                        }
                    }
                }));
                let yakalanan_hata = match result {
                    Ok(()) => self.runtime_errors.first().cloned(),
                    Err(error) => Some(RuntimeDiagnostic {
                        message: crate::error::panik_mesaji(error),
                        location: self.current_location,
                        stack: self.call_stack.iter().rev().cloned().collect(),
                    }),
                };

                if let Some(diagnostic) = yakalanan_hata {
                    self.runtime_errors = onceki_hatalar;
                    self.donus_degeri = onceki_donus;
                    self.dongu_kontrolu = onceki_dongu_kontrolu;
                    if let Some(var) = hata_degisken {
                        self.degisken_tanimla(var.clone(), Deger::Metin(diagnostic.to_string()));
                    }
                    for k in hata_govde {
                        self.komut_calistir(k);
                        if self.donus_degeri.is_some()
                            || self.dongu_kontrolu.is_some()
                            || !self.runtime_errors.is_empty()
                        {
                            break;
                        }
                    }
                } else {
                    self.runtime_errors = onceki_hatalar;
                    if self.donus_degeri.is_none() {
                        self.donus_degeri = onceki_donus;
                    }
                    if self.dongu_kontrolu.is_none() {
                        self.dongu_kontrolu = onceki_dongu_kontrolu;
                    }
                }
            }
            Komut::AralikDongusu {
                degisken,
                baslangic,
                bitis,
                govde,
            } => {
                let start_val = self.ifade_hesapla(baslangic);
                let end_val = self.ifade_hesapla(bitis);
                if let (Deger::Sayi(s), Deger::Sayi(e)) = (start_val, end_val) {
                    if !s.is_finite() || !e.is_finite() {
                        self.runtime_error_ekle(
                            "Aralık sınırları sonlu sayılar olmalıdır".to_string(),
                        );
                        return;
                    }
                    self.dongu_derinligi += 1;
                    let mut i = s;
                    while i <= e {
                        if !self.adim_tuket() {
                            break;
                        }
                        self.degisken_tanimla(degisken.clone(), Deger::Sayi(i));
                        for k in govde {
                            self.komut_calistir(k);
                            if self.donus_degeri.is_some()
                                || self.dongu_kontrolu.is_some()
                                || !self.runtime_errors.is_empty()
                            {
                                break;
                            }
                        }
                        if self.donus_degeri.is_some() {
                            break;
                        }
                        match self.dongu_kontrolu.take() {
                            Some(DonguKontrolu::Kir) => break,
                            Some(DonguKontrolu::Devam) | None => {}
                        }
                        if !self.runtime_errors.is_empty() {
                            break;
                        }
                        i += 1.0;
                    }
                    self.dongu_derinligi = self.dongu_derinligi.saturating_sub(1);
                } else if self.runtime_errors.is_empty() {
                    self.runtime_error_ekle(
                        "Aralık başlangıcı ve bitişi sayı olmalıdır".to_string(),
                    );
                }
            }
            Komut::Devam => {
                if self.dongu_derinligi == 0 {
                    self.runtime_error_ekle(
                        "devam komutu yalnızca döngü içinde kullanılabilir".to_string(),
                    );
                } else {
                    self.dongu_kontrolu = Some(DonguKontrolu::Devam);
                }
            }
            Komut::Kir => {
                if self.dongu_derinligi == 0 {
                    self.runtime_error_ekle(
                        "kır komutu yalnızca döngü içinde kullanılabilir".to_string(),
                    );
                } else {
                    self.dongu_kontrolu = Some(DonguKontrolu::Kir);
                }
            }
            Komut::NesneAlaniAtama {
                nesne,
                ozellik,
                deger,
            } => {
                let deger_val = self.ifade_hesapla(deger);
                let nesne_val = self.ifade_hesapla(nesne);
                if let Deger::Nesne { alanlar, .. } = nesne_val {
                    if let Err(error) = insert_keyed_value(
                        &alanlar,
                        ozellik.clone(),
                        deger_val,
                        self.limits.max_collection_items,
                        "Nesne alan ataması",
                    ) {
                        self.runtime_error_ekle(error);
                    }
                } else if self.runtime_errors.is_empty() {
                    self.runtime_error_ekle(
                        "Alan atamasının hedefi bir nesne olmalıdır".to_string(),
                    );
                }
            }
            Komut::IfadeKomutu(ifade) => {
                if let Ifade::IkiliIslem {
                    sol,
                    operator: Token::Esittir,
                    sag,
                } = ifade
                {
                    let d = self.ifade_hesapla(sag);
                    match sol.as_ref() {
                        Ifade::NesneErisim { nesne, ozellik } => {
                            if let Deger::Nesne { alanlar, .. } = self.ifade_hesapla(nesne) {
                                if let Err(error) = insert_keyed_value(
                                    &alanlar,
                                    ozellik.clone(),
                                    d,
                                    self.limits.max_collection_items,
                                    "Nesne alan ataması",
                                ) {
                                    self.runtime_error_ekle(error);
                                }
                            } else if self.runtime_errors.is_empty() {
                                self.runtime_error_ekle(
                                    "Alan atamasının hedefi nesne olmalıdır".to_string(),
                                );
                            }
                        }
                        Ifade::KendisiErisim { ozellik } => {
                            let kendisi = self.get_degisken("kendisi");
                            if let Deger::Nesne { alanlar, .. } = kendisi {
                                if let Err(error) = insert_keyed_value(
                                    &alanlar,
                                    ozellik.clone(),
                                    d,
                                    self.limits.max_collection_items,
                                    "kendisi alan ataması",
                                ) {
                                    self.runtime_error_ekle(error);
                                }
                            } else if self.runtime_errors.is_empty() {
                                self.runtime_error_ekle(
                                    "kendisi yalnızca sınıf metotlarında kullanılabilir"
                                        .to_string(),
                                );
                            }
                        }
                        Ifade::ListeErisim { liste, indeks } => {
                            let l_val = self.ifade_hesapla(liste);
                            let i_val = self.ifade_hesapla(indeks);
                            match (l_val, i_val) {
                                (Deger::Liste(l), Deger::Sayi(i))
                                    if i >= 0.0 && i.fract() == 0.0 =>
                                {
                                    let mut values = match l.try_borrow_mut() {
                                        Ok(values) => values,
                                        Err(_) => {
                                            self.runtime_error_ekle(
                                                "Liste ataması hedefi kullanımda".to_string(),
                                            );
                                            return;
                                        }
                                    };
                                    let index =
                                        match indeks_dogrula(i, values.len(), "Liste ataması") {
                                            Ok(index) => index,
                                            Err(error) => {
                                                self.runtime_error_ekle(error);
                                                return;
                                            }
                                        };
                                    values[index] = d.clone();
                                }
                                (Deger::Sozluk(m), Deger::Metin(key)) => {
                                    if let Err(error) = insert_keyed_value(
                                        &m,
                                        key,
                                        d.clone(),
                                        self.limits.max_collection_items,
                                        "Sözlük ataması",
                                    ) {
                                        self.runtime_error_ekle(error);
                                    }
                                }
                                (Deger::Nesne { alanlar, .. }, Deger::Metin(key)) => {
                                    if let Err(error) = insert_keyed_value(
                                        &alanlar,
                                        key,
                                        d.clone(),
                                        self.limits.max_collection_items,
                                        "Nesne ataması",
                                    ) {
                                        self.runtime_error_ekle(error);
                                    }
                                }
                                (container, index) if self.runtime_errors.is_empty() => {
                                    self.runtime_error_ekle(format!(
                                        "{} değerine {} indeksiyle atama yapılamaz",
                                        container, index
                                    ));
                                }
                                _ => {}
                            }
                        }
                        _ => self.runtime_error_ekle("Geçersiz atama hedefi".to_string()),
                    }
                } else {
                    self.ifade_hesapla(ifade);
                }
            }
        }
    }

    fn modül_programi_calistir(
        &mut self,
        kimlik: String,
        gorunen_ad: &str,
        program: Vec<Komut>,
        parent: Option<&Path>,
        takma_ad: Option<&str>,
    ) {
        if self.yuklenen_dosyalar.contains(&kimlik) {
            if let Some(alias) = takma_ad {
                let Some(namespace) = self.module_namespaces.get(&kimlik).cloned() else {
                    self.runtime_error_ekle(format!(
                        "{gorunen_ad} modülünün önbelleğe alınmış ad alanı bulunamadı"
                    ));
                    return;
                };
                self.degisken_tanimla(
                    alias.to_string(),
                    Deger::Sozluk(Gc::from_cell(RefCell::new(namespace))),
                );
            }
            return;
        }
        if let Some(alias) = takma_ad {
            if self.global_degiskenler.contains_key(alias)
                || self
                    .yerel_scopes
                    .iter()
                    .rev()
                    .any(|scope| scope.contains_key(alias))
            {
                self.runtime_error_ekle(format!("Modül takma adı zaten tanımlı: {alias}"));
                return;
            }
        }
        if !self.yuklenmekte_olan_dosyalar.insert(kimlik.clone()) {
            self.runtime_error_ekle(format!("Döngüsel modül yükleme algılandı: {}", gorunen_ad));
            return;
        }

        let onceki_globaller = self.global_degiskenler.clone();
        let onceki_yuklenenler = self.yuklenen_dosyalar.clone();
        let onceki_ad_alanlari = self.module_namespaces.clone();
        let onceki_modul_ortamlari = self.module_environments.clone();
        let onceki_donus = self.donus_degeri.take();
        let onceki_hata_sayisi = self.runtime_errors.len();
        let mut arama_yolu_eklendi = false;
        if takma_ad.is_some() {
            self.global_degiskenler = varsayilan_global_degiskenler();
        }
        self.active_exports.push(HashSet::new());
        self.active_module_bindings.push(HashSet::new());

        if let Some(parent) = parent {
            let parent = parent.to_string_lossy().to_string();
            if !parent.is_empty() && !self.arama_yolları.contains(&parent) {
                self.arama_yolları.insert(0, parent);
                arama_yolu_eklendi = true;
            }
        }

        self.yorumla_ic(&program);

        if arama_yolu_eklendi {
            self.arama_yolları.remove(0);
        }
        let export_names = self.active_exports.pop();
        let binding_names = self.active_module_bindings.pop();
        let (Some(export_names), Some(mut binding_names)) = (export_names, binding_names) else {
            self.runtime_error_ekle(
                "İç hata: modül bağlamı beklenmedik biçimde kayboldu".to_string(),
            );
            self.global_degiskenler = onceki_globaller;
            self.yuklenen_dosyalar = onceki_yuklenenler;
            self.module_namespaces = onceki_ad_alanlari;
            self.module_environments = onceki_modul_ortamlari;
            self.donus_degeri = onceki_donus;
            self.yuklenmekte_olan_dosyalar.remove(&kimlik);
            return;
        };
        binding_names.extend(export_names.iter().cloned());
        self.donus_degeri = onceki_donus;
        self.yuklenmekte_olan_dosyalar.remove(&kimlik);

        if self.runtime_errors.len() == onceki_hata_sayisi {
            let mut module_environment = HashMap::with_capacity(binding_names.len());
            for name in binding_names {
                let Some(value) = self.global_degiskenler.get(&name).cloned() else {
                    self.runtime_error_ekle(format!(
                        "{gorunen_ad} modülünde tanımlanan '{name}' değeri kayboldu"
                    ));
                    break;
                };
                module_environment.insert(name, Self::module_degerini_bagla(value, &kimlik));
            }
            let mut namespace = HashMap::with_capacity(export_names.len());
            if self.runtime_errors.len() == onceki_hata_sayisi {
                for name in export_names {
                    let Some(value) = module_environment.get(&name).cloned() else {
                        self.runtime_error_ekle(format!(
                            "{gorunen_ad} modülü dışa aktarılan '{name}' değerini kaybetti"
                        ));
                        break;
                    };
                    namespace.insert(name, value);
                }
            }
            if self.runtime_errors.len() == onceki_hata_sayisi {
                self.module_environments
                    .insert(kimlik.clone(), module_environment.clone());
                self.module_namespaces
                    .insert(kimlik.clone(), namespace.clone());
                self.yuklenen_dosyalar.insert(kimlik);
                if let Some(alias) = takma_ad {
                    self.global_degiskenler = onceki_globaller;
                    self.degisken_tanimla(
                        alias.to_string(),
                        Deger::Sozluk(Gc::from_cell(RefCell::new(namespace))),
                    );
                } else {
                    for (name, value) in module_environment {
                        self.global_degiskenler.insert(name, value);
                    }
                }
                return;
            }
        }

        self.global_degiskenler = onceki_globaller;
        self.yuklenen_dosyalar = onceki_yuklenenler;
        self.module_namespaces = onceki_ad_alanlari;
        self.module_environments = onceki_modul_ortamlari;
    }

    fn module_degerini_bagla(value: Deger, module_id: &str) -> Deger {
        match value {
            Deger::Fonksiyon {
                parametreler,
                govde,
                yakalanan_kapsamlar,
                ..
            } => Deger::Fonksiyon {
                parametreler,
                govde,
                yakalanan_kapsamlar,
                module_kimligi: Some(module_id.to_string()),
            },
            Deger::Sinif {
                ad,
                metotlar,
                alan_baslangic,
                ..
            } => Deger::Sinif {
                ad,
                metotlar,
                alan_baslangic,
                module_kimligi: Some(module_id.to_string()),
            },
            other => other,
        }
    }

    fn modül_yükle(&mut self, dosya_adı: &str, takma_ad: Option<&str>) {
        if dosya_adı.trim().is_empty() {
            self.runtime_error_ekle("Modül yolu boş olamaz".to_string());
            return;
        }
        if Path::new(dosya_adı).is_absolute() {
            self.runtime_error_ekle(
                "Mutlak modül yolları desteklenmez; arama yollarından göreli yol kullanın"
                    .to_string(),
            );
            return;
        }
        // Önce gömülü kütüphaneleri kontrol et
        for (ad, icerik) in builtin_files::get_lib_files() {
            if ad == dosya_adı {
                let mut parser = crate::parser::Parser::new(crate::lexer::Lexer::new(icerik));
                let (program, diagnostics) = parser.parse_program_with_diagnostics();
                if let Some(first) = diagnostics.into_iter().next() {
                    self.runtime_error_ekle(format!("{} modülü: {}", dosya_adı, first));
                    return;
                }
                self.modül_programi_calistir(
                    format!("gömülü:{ad}"),
                    dosya_adı,
                    program,
                    None,
                    takma_ad,
                );
                return;
            }
        }

        let mut bulunan_yol: Option<PathBuf> = None;
        for temel in &self.arama_yolları {
            let temel = Path::new(temel);
            let tam_yol = temel.join(dosya_adı);
            if tam_yol.is_file() {
                bulunan_yol = Some(tam_yol);
                break;
            }

            // Paket yöneticisi için destek: modul/modul.hb pattern'ini kontrol et
            let paket_yol = temel.join(dosya_adı).join(format!("{dosya_adı}.hb"));
            if paket_yol.is_file() {
                bulunan_yol = Some(paket_yol);
                break;
            }

            // Uzantı ekleyerek kontrol et
            if !dosya_adı.ends_with(".hb") {
                let hb_yol = temel.join(format!("{dosya_adı}.hb"));
                if hb_yol.is_file() {
                    bulunan_yol = Some(hb_yol);
                    break;
                }
            } else if let Some(temel_ad) = dosya_adı.strip_suffix(".hb") {
                // "yükle "paket.hb";" biçimi de modul/modul.hb paket düzenini bulabilsin
                let paket_yol_uzantili = temel.join(temel_ad).join(dosya_adı);
                if paket_yol_uzantili.is_file() {
                    bulunan_yol = Some(paket_yol_uzantili);
                    break;
                }
            }
        }

        let Some(yol) = bulunan_yol else {
            self.runtime_error_ekle(format!("Modül bulunamadı: {}", dosya_adı));
            return;
        };
        let kanonik_yol = match yol.canonicalize() {
            Ok(yol) => yol,
            Err(error) => {
                self.runtime_error_ekle(format!(
                    "Modül yolu çözülemedi ({}): {}",
                    dosya_adı, error
                ));
                return;
            }
        };
        let izinli = self.arama_yolları.iter().any(|base| {
            Path::new(base)
                .canonicalize()
                .is_ok_and(|canonical_base| kanonik_yol.starts_with(canonical_base))
        });
        if !izinli {
            self.runtime_error_ekle(format!(
                "Modül yolu izin verilen arama köklerinin dışında: {}",
                kanonik_yol.display()
            ));
            return;
        }
        let kimlik = format!("dosya:{}", kanonik_yol.to_string_lossy());
        if self.yuklenen_dosyalar.contains(&kimlik) {
            if let Some(alias) = takma_ad {
                let Some(namespace) = self.module_namespaces.get(&kimlik).cloned() else {
                    self.runtime_error_ekle(format!(
                        "{} modülünün önbelleğe alınmış ad alanı bulunamadı",
                        dosya_adı
                    ));
                    return;
                };
                self.degisken_tanimla(
                    alias.to_string(),
                    Deger::Sozluk(Gc::from_cell(RefCell::new(namespace))),
                );
            }
            return;
        }
        let icerik = match read_utf8_file_limited(&kanonik_yol, "Modül okuma") {
            Ok(icerik) => icerik,
            Err(error) => {
                self.runtime_error_ekle(format!("Modül okunamadı ({}): {}", dosya_adı, error));
                return;
            }
        };
        let mut parser = crate::parser::Parser::new(crate::lexer::Lexer::new(&icerik));
        let (program, diagnostics) = parser.parse_program_with_diagnostics();
        if let Some(first) = diagnostics.into_iter().next() {
            self.runtime_error_ekle(format!("{} modülü: {}", dosya_adı, first));
            return;
        }
        self.modül_programi_calistir(kimlik, dosya_adı, program, kanonik_yol.parent(), takma_ad);
    }

    fn ifade_hesapla(&mut self, ifade: &Ifade) -> Deger {
        let value = yigini_koru(|| self.ifade_hesapla_ic(ifade));
        if let Deger::Hata(message) = &value {
            self.runtime_error_ekle(message.clone());
        }
        value
    }

    fn ifade_hesapla_ic(&mut self, ifade: &Ifade) -> Deger {
        match ifade {
            Ifade::Bekle(inner) => {
                let v = self.ifade_hesapla(inner);
                match v {
                    Deger::GorevId(id) => match self.task_awaiter {
                        Some(awaiter) => awaiter(id),
                        None => {
                            Deger::Hata("Asenkron görev ana makinesi yapılandırılmadı".to_string())
                        }
                    },
                    other => Deger::Hata(format!("bekle: await edilemez değer: {}", other)),
                }
            }
            Ifade::Sayi(n) => Deger::Sayi(*n),
            Ifade::Metin(s) => Deger::Metin(s.clone()),
            Ifade::Bos => Deger::Bos,
            Ifade::Dogru => Deger::Sayi(1.0),
            Ifade::Yanlis => Deger::Sayi(0.0),
            Ifade::Degisken(ad) => self.get_degisken(ad),
            Ifade::Liste(el) => {
                if el.len() > self.limits.max_collection_items {
                    return Deger::Hata(format!(
                        "Liste eleman sınırı aşıldı: {} > {}",
                        el.len(),
                        self.limits.max_collection_items
                    ));
                }
                Deger::Liste(Gc::from_cell(RefCell::new(
                    el.iter().map(|e| self.ifade_hesapla(e)).collect(),
                )))
            }
            Ifade::Sozluk(el) => {
                if el.len() > self.limits.max_collection_items {
                    return Deger::Hata(format!(
                        "Sözlük eleman sınırı aşıldı: {} > {}",
                        el.len(),
                        self.limits.max_collection_items
                    ));
                }
                let mut map = HashMap::new();
                for (k, v) in el {
                    let key = match self.ifade_hesapla(k) {
                        Deger::Metin(key) => key,
                        other => {
                            return Deger::Hata(format!(
                                "Sözlük anahtarı metin olmalıdır; {} geldi",
                                other
                            ))
                        }
                    };
                    let val = self.ifade_hesapla(v);
                    map.insert(key, val);
                }
                Deger::Sozluk(Gc::from_cell(RefCell::new(map)))
            }
            Ifade::ListeErisim { liste, indeks } => {
                let koleksiyon = self.ifade_hesapla(liste);
                let indeks = self.ifade_hesapla(indeks);
                crate::semantics::koleksiyon_erisimi(koleksiyon, indeks).unwrap_or_else(Deger::Hata)
            }
            Ifade::NesneErisim { nesne, ozellik } => {
                let inst = self.ifade_hesapla(nesne);
                if let Deger::Nesne { alanlar, .. } = inst {
                    match get_keyed_value(&alanlar, ozellik, "Nesne özelliği erişimi") {
                        Ok(Some(value)) => value,
                        Ok(None) => Deger::Hata(format!("Nesne özelliği bulunamadı: {}", ozellik)),
                        Err(error) => Deger::Hata(error),
                    }
                } else if let Deger::Sozluk(m) = inst {
                    match get_keyed_value(&m, ozellik, "Sözlük özelliği erişimi") {
                        Ok(value) => value.unwrap_or(Deger::Bos),
                        Err(error) => Deger::Hata(error),
                    }
                } else {
                    Deger::Hata(format!("Nesne özelliğine erişilemez: {}", ozellik))
                }
            }
            Ifade::KendisiErisim { ozellik } => {
                let kendisi = self.get_degisken("kendisi");
                if let Deger::Nesne { alanlar, .. } = kendisi {
                    match get_keyed_value(&alanlar, ozellik, "kendisi özelliği erişimi") {
                        Ok(Some(value)) => value,
                        Ok(None) => Deger::Hata(format!("Nesne özelliği bulunamadı: {}", ozellik)),
                        Err(error) => Deger::Hata(error),
                    }
                } else {
                    Deger::Hata("kendisi yalnızca sınıf metotlarında kullanılabilir".to_string())
                }
            }
            Ifade::Uzunluk(ifade) => {
                let val = self.ifade_hesapla(ifade);
                match val {
                    Deger::Liste(l) => match l.try_borrow() {
                        Ok(values) => Deger::Sayi(values.len() as f64),
                        Err(_) => Deger::Hata("Uzunluk alınırken liste kullanımda".to_string()),
                    },
                    Deger::Metin(s) => Deger::Sayi(s.chars().count() as f64),
                    Deger::Bayt(b) => Deger::Sayi(b.len() as f64),
                    Deger::Sozluk(m) => match m.try_borrow() {
                        Ok(values) => Deger::Sayi(values.len() as f64),
                        Err(_) => Deger::Hata("Uzunluk alınırken sözlük kullanımda".to_string()),
                    },
                    other => Deger::Hata(format!("{} değerinin uzunluğu alınamaz", other)),
                }
            }
            Ifade::FonksiyonIfadesi {
                parametreler,
                govde,
            } => Deger::Fonksiyon {
                parametreler: parametreler.clone(),
                govde: Rc::from(govde.as_slice()),
                yakalanan_kapsamlar: self.yerel_scopes.clone(),
                module_kimligi: self.active_module_calls.last().cloned(),
            },
            Ifade::Cagri {
                fonksiyon,
                argumanlar,
                pos,
            } => {
                let call_name = match fonksiyon.as_ref() {
                    Ifade::Degisken(name) => name.clone(),
                    Ifade::NesneErisim { ozellik, .. } => ozellik.clone(),
                    _ => "<anonim>".to_string(),
                };
                let mut method_instance = None;
                let f = if let Ifade::NesneErisim { nesne, ozellik } = fonksiyon.as_ref() {
                    let instance = self.ifade_hesapla(nesne);
                    if let Deger::Nesne {
                        ref sinif_adi,
                        ref alanlar,
                        ref module_kimligi,
                    } = instance
                    {
                        // 1. Önce sınıf metotlarını kontrol et
                        let class_value = module_kimligi
                            .as_ref()
                            .and_then(|module_id| self.module_environments.get(module_id))
                            .and_then(|environment| environment.get(sinif_adi))
                            .or_else(|| self.global_degiskenler.get(sinif_adi))
                            .cloned();
                        if let Some(Deger::Sinif {
                            metotlar,
                            module_kimligi,
                            ..
                        }) = class_value
                        {
                            if let Some((ps, bd)) = metotlar.get(ozellik) {
                                method_instance = Some(instance.clone());
                                Deger::Fonksiyon {
                                    parametreler: ps.clone(),
                                    govde: bd.clone(),
                                    yakalanan_kapsamlar: Vec::new(),
                                    module_kimligi,
                                }
                            } else {
                                // 2. Sınıf metodu yoksa alanlara bak
                                let field =
                                    match get_keyed_value(alanlar, ozellik, "Metot/alan erişimi") {
                                        Ok(Some(field)) => field,
                                        Ok(None) => {
                                            return Deger::Hata(format!(
                                                "Nesne özelliği bulunamadı: {}",
                                                ozellik
                                            ))
                                        }
                                        Err(error) => return Deger::Hata(error),
                                    };
                                if matches!(
                                    &field,
                                    Deger::Fonksiyon { .. }
                                        | Deger::DahiliFonksiyon(_)
                                        | Deger::BaglamliDahiliFonksiyon(_)
                                ) {
                                    method_instance = Some(instance.clone());
                                }
                                field
                            }
                        } else {
                            // 3. Sınıf yoksa (düz nesne) alanlara bak
                            let field =
                                match get_keyed_value(alanlar, ozellik, "Metot/alan erişimi") {
                                    Ok(Some(field)) => field,
                                    Ok(None) => {
                                        return Deger::Hata(format!(
                                            "Nesne özelliği bulunamadı: {}",
                                            ozellik
                                        ))
                                    }
                                    Err(error) => return Deger::Hata(error),
                                };
                            if matches!(
                                &field,
                                Deger::Fonksiyon { .. }
                                    | Deger::DahiliFonksiyon(_)
                                    | Deger::BaglamliDahiliFonksiyon(_)
                            ) {
                                method_instance = Some(instance.clone());
                            }
                            field
                        }
                    } else if let Deger::Sozluk(ref m) = instance {
                        if ozellik == "getir" {
                            let args = argumanlar
                                .iter()
                                .map(|a| self.ifade_hesapla(a))
                                .collect::<Vec<_>>();
                            let [Deger::Metin(key)] = args.as_slice() else {
                                return Deger::Hata(
                                    "sözlük.getir: tam olarak 1 metin anahtarı gerekir".to_string(),
                                );
                            };
                            return match get_keyed_value(m, key, "sözlük.getir") {
                                Ok(value) => value.unwrap_or(Deger::Bos),
                                Err(error) => Deger::Hata(error),
                            };
                        } else if ozellik == "ayarla" {
                            let args = argumanlar
                                .iter()
                                .map(|a| self.ifade_hesapla(a))
                                .collect::<Vec<_>>();
                            let [Deger::Metin(key), value] = args.as_slice() else {
                                return Deger::Hata(
                                    "sözlük.ayarla: tam olarak metin anahtar ve değer gerekir"
                                        .to_string(),
                                );
                            };
                            return match insert_keyed_value(
                                m,
                                key.clone(),
                                value.clone(),
                                self.limits.max_collection_items,
                                "sözlük.ayarla",
                            ) {
                                Ok(()) => Deger::Sayi(1.0),
                                Err(error) => Deger::Hata(error),
                            };
                        } else {
                            match get_keyed_value(m, ozellik, "Sözlük özelliği erişimi") {
                                Ok(Some(value)) => value,
                                Ok(None) => {
                                    Deger::Hata(format!("Sözlük özelliği bulunamadı: {}", ozellik))
                                }
                                Err(error) => Deger::Hata(error),
                            }
                        }
                    } else {
                        self.ifade_hesapla(fonksiyon)
                    }
                } else {
                    self.ifade_hesapla(fonksiyon)
                };

                let args = argumanlar.iter().map(|a| self.ifade_hesapla(a)).collect();
                if !matches!(
                    f,
                    Deger::Fonksiyon { .. }
                        | Deger::DahiliFonksiyon(_)
                        | Deger::BaglamliDahiliFonksiyon(_)
                        | Deger::Sinif { .. }
                ) {
                    return Deger::Hata(format!(
                        "Satır {}, Sütun {}: Çağrılamayan değer: {}",
                        pos.0, pos.1, f
                    ));
                }
                let previous_location = self.current_location.replace(SourceSpan {
                    line: pos.0,
                    column: pos.1,
                });
                let result = self.fonksiyon_cagrisi_detayli(
                    f,
                    args,
                    method_instance,
                    Some(StackFrame {
                        function: call_name,
                        location: Some(SourceSpan {
                            line: pos.0,
                            column: pos.1,
                        }),
                    }),
                );
                // Yerleşiklerin döndürdüğü hata çağrı konumuyla kaydedilir
                // (VM ile aynı); kullanıcı fonksiyonu hataları zaten içeride
                // kendi konumlarıyla kaydedilmiştir.
                if let Deger::Hata(message) = &result {
                    self.runtime_error_ekle(message.clone());
                }
                self.current_location = previous_location;
                result
            }
            Ifade::IkiliIslem { sol, operator, sag } => {
                let l = self.ifade_hesapla(sol);
                if *operator == Token::Ve {
                    let left = match self.dogruluk_kontrolu(l) {
                        Ok(value) => value,
                        Err(error) => return Deger::Hata(error),
                    };
                    if !left {
                        return Deger::Sayi(0.0);
                    }
                    let r = self.ifade_hesapla(sag);
                    return match self.dogruluk_kontrolu(r) {
                        Ok(value) => Deger::Sayi(if value { 1.0 } else { 0.0 }),
                        Err(error) => Deger::Hata(error),
                    };
                }
                if *operator == Token::Veya {
                    let left = match self.dogruluk_kontrolu(l) {
                        Ok(value) => value,
                        Err(error) => return Deger::Hata(error),
                    };
                    if left {
                        return Deger::Sayi(1.0);
                    }
                    let r = self.ifade_hesapla(sag);
                    return match self.dogruluk_kontrolu(r) {
                        Ok(value) => Deger::Sayi(if value { 1.0 } else { 0.0 }),
                        Err(error) => Deger::Hata(error),
                    };
                }
                let r = self.ifade_hesapla(sag);
                crate::semantics::ikili_islem(operator, l, r).unwrap_or_else(Deger::Hata)
            }
            Ifade::MantıksalDegil(i) => {
                let v = self.ifade_hesapla(i);
                match self.dogruluk_kontrolu(v) {
                    Ok(value) => Deger::Sayi(if value { 0.0 } else { 1.0 }),
                    Err(error) => Deger::Hata(error),
                }
            }
        }
    }

    fn dogruluk_kontrolu(&self, deger: Deger) -> Result<bool, String> {
        crate::semantics::dogru_mu(&deger)
    }
}

fn levenshtein_mesafesi(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() {
        return b.len();
    }
    if b.is_empty() {
        return a.len();
    }
    let mut onceki: Vec<usize> = (0..=b.len()).collect();
    let mut simdiki = vec![0usize; b.len() + 1];
    for (i, ch_a) in a.iter().enumerate() {
        simdiki[0] = i + 1;
        for (j, ch_b) in b.iter().enumerate() {
            let maliyet = usize::from(ch_a != ch_b);
            simdiki[j + 1] = (onceki[j + 1] + 1)
                .min(simdiki[j] + 1)
                .min(onceki[j] + maliyet);
        }
        std::mem::swap(&mut onceki, &mut simdiki);
    }
    onceki[b.len()]
}
