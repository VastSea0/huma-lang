use huma_bytecode::{validate_program, Constant, FunctionPrototype, OpCode, Program};
use huma_syntax::ast::{Ifade, Komut};
use huma_syntax::error::SourceSpan;
use huma_syntax::token::Token;
use huma_syntax::yigin::yigini_koru;

pub struct Derleyici {
    constants: Vec<Constant>,
    functions: Vec<FunctionPrototype>,
    instructions: Vec<OpCode>,
    instruction_spans: Vec<Option<SourceSpan>>,
    errors: Vec<String>,
    /// İçten dışa açık döngüler; `devam`/`kır` atlamaları buraya yamalanır.
    donguler: Vec<DonguBaglami>,
    /// Derlenmekte olan iç içe `dene` gövdesi sayısı.
    dene_derinligi: usize,
    /// `her ... için` döngüleri için benzersiz iç değişken sayacı.
    loop_counter: usize,
}

struct DonguBaglami {
    /// `devam` hedefi; aralık döngüsünde artırma kodu gövdeden sonra
    /// üretildiği için başta bilinmez ve `devam_yamalari` ile doldurulur.
    devam_hedefi: Option<usize>,
    devam_yamalari: Vec<usize>,
    kir_yamalari: Vec<usize>,
    /// Döngü başladığında açık olan `dene` sayısı. Döngüden çıkan bir
    /// atlama, aradaki her `dene` için hata işleyicisini kapatmalıdır.
    dene_derinligi: usize,
}

impl Default for Derleyici {
    fn default() -> Self {
        Self::new()
    }
}

impl Derleyici {
    pub fn new() -> Self {
        Self {
            constants: Vec::new(),
            functions: Vec::new(),
            instructions: Vec::new(),
            instruction_spans: Vec::new(),
            errors: Vec::new(),
            donguler: Vec::new(),
            dene_derinligi: 0,
            loop_counter: 0,
        }
    }

    fn dongu_baslat(&mut self, devam_hedefi: Option<usize>) {
        self.donguler.push(DonguBaglami {
            devam_hedefi,
            devam_yamalari: Vec::new(),
            kir_yamalari: Vec::new(),
            dene_derinligi: self.dene_derinligi,
        });
    }

    fn dongu_bitir(&mut self, devam_hedefi: usize, kir_hedefi: usize) {
        let Some(dongu) = self.donguler.pop() else {
            self.errors
                .push("İç derleyici hatası: kapatılacak döngü yok".to_string());
            return;
        };
        for index in dongu.devam_yamalari {
            self.instructions[index] = OpCode::Jump(devam_hedefi);
        }
        for index in dongu.kir_yamalari {
            self.instructions[index] = OpCode::Jump(kir_hedefi);
        }
    }

    fn dongu_atlamasi(&mut self, devam: bool) {
        let Some(dongu) = self.donguler.last() else {
            self.errors.push(format!(
                "{} komutu yalnızca döngü içinde kullanılabilir",
                if devam { "devam" } else { "kır" }
            ));
            return;
        };
        let hedef = if devam { dongu.devam_hedefi } else { None };
        for _ in dongu.dene_derinligi..self.dene_derinligi {
            self.instructions.push(OpCode::TryBlockEnd);
        }
        let index = self.instructions.len();
        self.instructions.push(OpCode::Jump(hedef.unwrap_or(0)));
        if let (None, Some(dongu)) = (hedef, self.donguler.last_mut()) {
            if devam {
                dongu.devam_yamalari.push(index);
            } else {
                dongu.kir_yamalari.push(index);
            }
        }
    }

    pub fn derle(&mut self, program: Vec<Komut>) -> Program {
        self.constants.clear();
        self.functions.clear();
        self.instructions.clear();
        self.instruction_spans.clear();
        self.errors.clear();
        self.loop_counter = 0;
        for komut in program {
            self.komut_derle(komut);
        }
        self.instruction_spans.resize(self.instructions.len(), None);
        Program {
            constants: self.constants.clone(),
            functions: self.functions.clone(),
            instructions: self.instructions.clone(),
            instruction_spans: self.instruction_spans.clone(),
        }
    }

    pub fn derle_kontrollu(&mut self, program: Vec<Komut>) -> Result<Program, String> {
        let compiled = self.derle(program);
        if !self.errors.is_empty() {
            return Err(self.errors.join("\n"));
        }
        validate_program(&compiled).map_err(|error| error.to_string())?;
        Ok(compiled)
    }

    fn constant_ekle(&mut self, c: Constant) -> usize {
        if let Some(pos) = self.constants.iter().position(|x| match (x, &c) {
            (Constant::Sayi(a), Constant::Sayi(b)) => a == b,
            (Constant::Metin(a), Constant::Metin(b)) => a == b,
            _ => false,
        }) {
            pos
        } else {
            self.constants.push(c);
            self.constants.len() - 1
        }
    }

    fn opcode_yeniden_konumlandir(
        opcode: &mut OpCode,
        constant_map: &[usize],
        function_base: usize,
    ) {
        match opcode {
            OpCode::PushConstant(index) => {
                if let Some(mapped) = constant_map.get(*index) {
                    *index = *mapped;
                }
            }
            OpCode::DefineFunction { function_index, .. } | OpCode::MakeClosure(function_index) => {
                *function_index = function_index.saturating_add(function_base);
            }
            OpCode::DefineClass {
                methods,
                initializer_index,
                ..
            } => {
                for (_, method_index) in methods {
                    *method_index = method_index.saturating_add(function_base);
                }
                if let Some(init_index) = initializer_index {
                    *init_index = init_index.saturating_add(function_base);
                }
            }
            _ => {}
        }
    }

    fn alt_derleyici_birlestir(
        &mut self,
        params: Vec<String>,
        mut child: Derleyici,
        label: &str,
    ) -> Option<usize> {
        child
            .instruction_spans
            .resize(child.instructions.len(), None);
        if !child.errors.is_empty() {
            self.errors.extend(
                child
                    .errors
                    .into_iter()
                    .map(|error| format!("{label}: {error}")),
            );
            return None;
        }

        let constant_map = child
            .constants
            .into_iter()
            .map(|constant| self.constant_ekle(constant))
            .collect::<Vec<_>>();
        let function_base = self.functions.len();
        for mut function in child.functions {
            for opcode in &mut function.instructions {
                Self::opcode_yeniden_konumlandir(opcode, &constant_map, function_base);
            }
            self.functions.push(function);
        }
        for opcode in &mut child.instructions {
            Self::opcode_yeniden_konumlandir(opcode, &constant_map, function_base);
        }

        let function_index = self.functions.len();
        self.functions.push(FunctionPrototype {
            params,
            instructions: child.instructions,
            instruction_spans: child.instruction_spans,
        });
        Some(function_index)
    }

    fn fonksiyon_ekle(&mut self, params: Vec<String>, body: Vec<Komut>) -> Option<usize> {
        let mut child = Derleyici::new();
        for command in body {
            child.komut_derle(command);
        }
        child.instructions.push(OpCode::Bos);
        child.instructions.push(OpCode::Return);
        self.alt_derleyici_birlestir(params, child, "Fonksiyon gövdesi")
    }

    fn sinif_baslatici_ekle(&mut self, fields: Vec<(String, Ifade)>) -> Option<usize> {
        let mut child = Derleyici::new();
        for (name, expr) in fields {
            child.ifade_derle(expr);
            child.instructions.push(OpCode::LoadSelf);
            child.instructions.push(OpCode::FieldStore(name.into()));
        }
        child.instructions.push(OpCode::LoadSelf);
        child.instructions.push(OpCode::Return);
        self.alt_derleyici_birlestir(Vec::new(), child, "Sınıf alanı başlatıcısı")
    }

    fn ifade_derle(&mut self, ifade: Ifade) {
        yigini_koru(|| self.ifade_derle_ic(ifade))
    }

    fn ifade_derle_ic(&mut self, ifade: Ifade) {
        match ifade {
            Ifade::Sayi(n) => {
                let idx = self.constant_ekle(Constant::Sayi(n));
                self.instructions.push(OpCode::PushConstant(idx));
            }
            Ifade::Metin(s) => {
                let idx = self.constant_ekle(Constant::Metin(s));
                self.instructions.push(OpCode::PushConstant(idx));
            }
            Ifade::Degisken(ad) => {
                self.instructions.push(OpCode::LoadVar(ad.into()));
            }
            Ifade::Dogru => {
                let idx = self.constant_ekle(Constant::Sayi(1.0));
                self.instructions.push(OpCode::PushConstant(idx));
            }
            Ifade::Yanlis => {
                let idx = self.constant_ekle(Constant::Sayi(0.0));
                self.instructions.push(OpCode::PushConstant(idx));
            }
            Ifade::IkiliIslem { sol, operator, sag } => {
                if operator == Token::Ve {
                    self.ifade_derle(*sol);
                    let false_jump = self.instructions.len();
                    self.instructions.push(OpCode::JumpIfFalse(0));
                    self.ifade_derle(*sag);
                    self.instructions.push(OpCode::Not);
                    self.instructions.push(OpCode::Not);
                    let end_jump = self.instructions.len();
                    self.instructions.push(OpCode::Jump(0));
                    let false_branch = self.instructions.len();
                    let false_idx = self.constant_ekle(Constant::Sayi(0.0));
                    self.instructions.push(OpCode::PushConstant(false_idx));
                    let end = self.instructions.len();
                    self.instructions[false_jump] = OpCode::JumpIfFalse(false_branch);
                    self.instructions[end_jump] = OpCode::Jump(end);
                    return;
                }
                if operator == Token::Veya {
                    self.ifade_derle(*sol);
                    let right_jump = self.instructions.len();
                    self.instructions.push(OpCode::JumpIfFalse(0));
                    let true_idx = self.constant_ekle(Constant::Sayi(1.0));
                    self.instructions.push(OpCode::PushConstant(true_idx));
                    let end_jump = self.instructions.len();
                    self.instructions.push(OpCode::Jump(0));
                    let right_branch = self.instructions.len();
                    self.ifade_derle(*sag);
                    self.instructions.push(OpCode::Not);
                    self.instructions.push(OpCode::Not);
                    let end = self.instructions.len();
                    self.instructions[right_jump] = OpCode::JumpIfFalse(right_branch);
                    self.instructions[end_jump] = OpCode::Jump(end);
                    return;
                }

                self.ifade_derle(*sol);
                self.ifade_derle(*sag);
                match operator {
                    Token::Arti => self.instructions.push(OpCode::Add),
                    Token::Eksi => self.instructions.push(OpCode::Sub),
                    Token::Carpi => self.instructions.push(OpCode::Mul),
                    Token::Bolnu => self.instructions.push(OpCode::Div),
                    Token::Buyuktur => self.instructions.push(OpCode::Greater),
                    Token::Kucuktur => self.instructions.push(OpCode::Less),
                    Token::BuyukEsit => self.instructions.push(OpCode::GreaterOrEqual),
                    Token::KucukEsit => self.instructions.push(OpCode::LessOrEqual),
                    Token::EsitEsittir | Token::Esittir => self.instructions.push(OpCode::Equal),
                    Token::EsitDegil => self.instructions.push(OpCode::NotEqual),
                    Token::Mod => self.instructions.push(OpCode::Mod),
                    other => {
                        self.errors
                            .push(format!("Desteklenmeyen ikili işlem operatörü: {}", other));
                    }
                }
            }
            Ifade::Liste(el) => {
                let len = el.len();
                for e in el {
                    self.ifade_derle(e);
                }
                self.instructions.push(OpCode::MakeList(len));
            }
            Ifade::Cagri {
                fonksiyon,
                argumanlar,
                pos,
            } => {
                let arg_len = argumanlar.len();
                if let Ifade::NesneErisim { nesne, ozellik } = *fonksiyon {
                    self.ifade_derle(*nesne);
                    for arg in argumanlar {
                        self.ifade_derle(arg);
                    }
                    let call_index = self.instructions.len();
                    self.instructions.push(OpCode::CallMethod {
                        name: ozellik.into(),
                        arg_len,
                    });
                    self.instruction_spans.resize(self.instructions.len(), None);
                    self.instruction_spans[call_index] = Some(SourceSpan {
                        line: pos.0,
                        column: pos.1,
                    });
                } else {
                    for arg in argumanlar {
                        self.ifade_derle(arg);
                    }
                    self.ifade_derle(*fonksiyon);
                    let call_index = self.instructions.len();
                    self.instructions.push(OpCode::Call(arg_len));
                    self.instruction_spans.resize(self.instructions.len(), None);
                    self.instruction_spans[call_index] = Some(SourceSpan {
                        line: pos.0,
                        column: pos.1,
                    });
                }
            }
            Ifade::Bekle(e) => {
                self.ifade_derle(*e);
                self.instructions.push(OpCode::Await);
            }
            Ifade::MantıksalDegil(e) => {
                self.ifade_derle(*e);
                self.instructions.push(OpCode::Not);
            }
            Ifade::Bos => self.instructions.push(OpCode::Bos),
            Ifade::Sozluk(ciftler) => {
                let len = ciftler.len();
                for (k, v) in ciftler {
                    self.ifade_derle(k);
                    self.ifade_derle(v);
                }
                self.instructions.push(OpCode::MakeMap(len));
            }
            Ifade::ListeErisim { liste, indeks } => {
                self.ifade_derle(*liste);
                self.ifade_derle(*indeks);
                self.instructions.push(OpCode::ListAccess);
            }
            Ifade::Uzunluk(deger) => {
                self.ifade_derle(*deger);
                self.instructions.push(OpCode::Length);
            }
            Ifade::NesneErisim { nesne, ozellik } => {
                self.ifade_derle(*nesne);
                self.instructions.push(OpCode::FieldGet(ozellik.into()));
            }
            Ifade::KendisiErisim { ozellik } => {
                self.instructions.push(OpCode::LoadSelf);
                self.instructions.push(OpCode::FieldGet(ozellik.into()));
            }
            Ifade::FonksiyonIfadesi {
                parametreler,
                govde,
            } => {
                if let Some(function_index) = self.fonksiyon_ekle(parametreler, govde) {
                    self.instructions.push(OpCode::MakeClosure(function_index));
                }
            }
        }
    }

    fn komut_derle(&mut self, komut: Komut) {
        yigini_koru(|| self.komut_derle_ic(komut))
    }

    fn komut_derle_ic(&mut self, komut: Komut) {
        match komut {
            Komut::Konumlu {
                komut,
                satir,
                sutun,
            } => {
                let start = self.instructions.len();
                self.komut_derle(*komut);
                self.instruction_spans.resize(self.instructions.len(), None);
                for span in &mut self.instruction_spans[start..] {
                    if span.is_none() {
                        *span = Some(SourceSpan {
                            line: satir,
                            column: sutun,
                        });
                    }
                }
            }
            Komut::YazdirKomutu(ifade) => {
                self.ifade_derle(ifade);
                self.instructions.push(OpCode::Print);
            }
            Komut::DegiskenTanimla { ad, deger } => {
                self.ifade_derle(deger);
                self.instructions.push(OpCode::DefineVar(ad.into()));
            }
            Komut::ListeOlustur { ad } => {
                self.instructions.push(OpCode::MakeList(0));
                self.instructions.push(OpCode::DefineVar(ad.into()));
            }
            Komut::ListeEkle { liste, deger } => {
                self.ifade_derle(deger);
                self.ifade_derle(liste);
                self.instructions.push(OpCode::ListAppend);
            }
            Komut::ListeCikar { liste, indeks } => {
                self.ifade_derle(indeks);
                self.ifade_derle(liste);
                self.instructions.push(OpCode::ListRemove);
            }
            Komut::NesneAlaniAtama {
                nesne,
                ozellik,
                deger,
            } => {
                self.ifade_derle(deger);
                self.ifade_derle(nesne);
                self.instructions.push(OpCode::FieldStore(ozellik.into()));
            }
            Komut::IfadeKomutu(ifade) => {
                if let Ifade::IkiliIslem {
                    sol,
                    operator: Token::Esittir,
                    sag,
                } = ifade
                {
                    match *sol {
                        Ifade::Degisken(ad) => {
                            self.ifade_derle(*sag);
                            self.instructions.push(OpCode::StoreVar(ad.into()));
                        }
                        Ifade::ListeErisim { liste, indeks } => {
                            self.ifade_derle(*liste);
                            self.ifade_derle(*indeks);
                            self.ifade_derle(*sag);
                            self.instructions.push(OpCode::IndexStore);
                        }
                        Ifade::NesneErisim { nesne, ozellik } => {
                            self.ifade_derle(*sag);
                            self.ifade_derle(*nesne);
                            self.instructions.push(OpCode::FieldStore(ozellik.into()));
                        }
                        Ifade::KendisiErisim { ozellik } => {
                            self.ifade_derle(*sag);
                            self.instructions.push(OpCode::LoadSelf);
                            self.instructions.push(OpCode::FieldStore(ozellik.into()));
                        }
                        other => self.errors.push(format!(
                            "Bytecode derleyici bu atama hedefini desteklemiyor: {:?}",
                            other
                        )),
                    }
                } else {
                    self.ifade_derle(ifade);
                    self.instructions.push(OpCode::Pop);
                }
            }
            Komut::EgerKomutu {
                kosul,
                govde,
                degilse_govde,
            } => {
                self.ifade_derle(kosul);
                let jump_if_false_idx = self.instructions.len();
                self.instructions.push(OpCode::JumpIfFalse(0));

                for k in govde {
                    self.komut_derle(k);
                }

                if let Some(else_b) = degilse_govde {
                    let jump_idx = self.instructions.len();
                    self.instructions.push(OpCode::Jump(0));

                    let else_start = self.instructions.len();
                    self.instructions[jump_if_false_idx] = OpCode::JumpIfFalse(else_start);

                    for k in else_b {
                        self.komut_derle(k);
                    }
                    let end_idx = self.instructions.len();
                    self.instructions[jump_idx] = OpCode::Jump(end_idx);
                } else {
                    let end_idx = self.instructions.len();
                    self.instructions[jump_if_false_idx] = OpCode::JumpIfFalse(end_idx);
                }
            }
            Komut::DonguKomutu { kosul, govde } => {
                let start_idx = self.instructions.len();
                self.ifade_derle(kosul);
                let jump_if_false_idx = self.instructions.len();
                self.instructions.push(OpCode::JumpIfFalse(0));

                self.dongu_baslat(Some(start_idx));
                for k in govde {
                    self.komut_derle(k);
                }

                self.instructions.push(OpCode::Jump(start_idx));
                let end_idx = self.instructions.len();
                self.instructions[jump_if_false_idx] = OpCode::JumpIfFalse(end_idx);
                self.dongu_bitir(start_idx, end_idx);
            }
            Komut::Devam => self.dongu_atlamasi(true),
            Komut::Kir => self.dongu_atlamasi(false),
            Komut::DondurKomutu(ifade) => {
                self.ifade_derle(ifade);
                self.instructions.push(OpCode::Return);
            }
            Komut::AralikDongusu {
                degisken,
                baslangic,
                bitis,
                govde,
            } => {
                // Initialize loop variable
                self.ifade_derle(baslangic);
                self.instructions
                    .push(OpCode::DefineVar(degisken.clone().into()));

                let start_idx = self.instructions.len();
                // Condition check: var <= bitis
                self.instructions
                    .push(OpCode::LoadVar(degisken.clone().into()));
                self.ifade_derle(bitis);
                self.instructions.push(OpCode::LessOrEqual);

                let jump_if_false_idx = self.instructions.len();
                self.instructions.push(OpCode::JumpIfFalse(0));

                self.dongu_baslat(None);
                for k in govde {
                    self.komut_derle(k);
                }

                // Increment var = var + 1
                let increment_idx = self.instructions.len();
                self.instructions
                    .push(OpCode::LoadVar(degisken.clone().into()));
                let one_idx = self.constant_ekle(Constant::Sayi(1.0));
                self.instructions.push(OpCode::PushConstant(one_idx));
                self.instructions.push(OpCode::Add);
                self.instructions.push(OpCode::StoreVar(degisken.into()));

                self.instructions.push(OpCode::Jump(start_idx));
                let end_idx = self.instructions.len();
                self.instructions[jump_if_false_idx] = OpCode::JumpIfFalse(end_idx);
                self.dongu_bitir(increment_idx, end_idx);
            }
            Komut::HerIcinDongusu {
                degisken,
                kaynak,
                govde,
            } => {
                let loop_id = self.loop_counter;
                self.loop_counter = self.loop_counter.saturating_add(1);
                let items_var: std::rc::Rc<str> = format!("__her_ogeler_{loop_id}").into();
                let idx_var: std::rc::Rc<str> = format!("__her_indeks_{loop_id}").into();

                self.ifade_derle(kaynak);
                self.instructions.push(OpCode::IterItems);
                self.instructions.push(OpCode::DefineVar(items_var.clone()));

                let zero_idx = self.constant_ekle(Constant::Sayi(0.0));
                self.instructions.push(OpCode::PushConstant(zero_idx));
                self.instructions.push(OpCode::DefineVar(idx_var.clone()));

                let start_idx = self.instructions.len();
                self.instructions.push(OpCode::LoadVar(idx_var.clone()));
                self.instructions.push(OpCode::LoadVar(items_var.clone()));
                self.instructions.push(OpCode::Length);
                self.instructions.push(OpCode::Less);

                let jump_if_false_idx = self.instructions.len();
                self.instructions.push(OpCode::JumpIfFalse(0));

                self.instructions.push(OpCode::LoadVar(items_var));
                self.instructions.push(OpCode::LoadVar(idx_var.clone()));
                self.instructions.push(OpCode::ListAccess);
                self.instructions.push(OpCode::DefineVar(degisken.into()));

                self.dongu_baslat(None);
                for k in govde {
                    self.komut_derle(k);
                }

                let increment_idx = self.instructions.len();
                self.instructions.push(OpCode::LoadVar(idx_var.clone()));
                let one_idx = self.constant_ekle(Constant::Sayi(1.0));
                self.instructions.push(OpCode::PushConstant(one_idx));
                self.instructions.push(OpCode::Add);
                self.instructions.push(OpCode::StoreVar(idx_var));

                self.instructions.push(OpCode::Jump(start_idx));
                let end_idx = self.instructions.len();
                self.instructions[jump_if_false_idx] = OpCode::JumpIfFalse(end_idx);
                self.dongu_bitir(increment_idx, end_idx);
            }
            Komut::FonksiyonTanimla {
                ad,
                parametreler,
                govde,
            } => {
                if let Some(function_index) = self.fonksiyon_ekle(parametreler, govde) {
                    self.instructions.push(OpCode::DefineFunction {
                        name: ad.into(),
                        function_index,
                    });
                }
            }
            Komut::SinifTanimla { ad, metotlar } => {
                let mut methods = Vec::new();
                let mut fields = Vec::new();
                for item in metotlar {
                    let inner = match item {
                        Komut::Konumlu { komut, .. } => *komut,
                        other => other,
                    };
                    match inner {
                        Komut::FonksiyonTanimla {
                            ad: method_name,
                            parametreler,
                            govde,
                        } => {
                            if let Some(method_index) = self.fonksiyon_ekle(parametreler, govde) {
                                methods.push((method_name.into(), method_index));
                            }
                        }
                        Komut::DegiskenTanimla {
                            ad: field_name,
                            deger,
                        } => {
                            fields.push((field_name, deger));
                        }
                        _ => {}
                    }
                }
                let initializer_index = if fields.is_empty() {
                    None
                } else {
                    self.sinif_baslatici_ekle(fields)
                };
                self.instructions.push(OpCode::DefineClass {
                    name: ad.into(),
                    methods,
                    initializer_index,
                });
            }
            Komut::DeneKomutu {
                dene_govde,
                hata_degisken,
                hata_govde,
            } => {
                let try_start_idx = self.instructions.len();
                self.instructions.push(OpCode::TryBlockStart(0));

                self.dene_derinligi += 1;
                for k in dene_govde {
                    self.komut_derle(k);
                }
                self.dene_derinligi -= 1;

                self.instructions.push(OpCode::TryBlockEnd);

                let jump_after_idx = self.instructions.len();
                self.instructions.push(OpCode::Jump(0));

                let catch_start = self.instructions.len();
                self.instructions[try_start_idx] = OpCode::TryBlockStart(catch_start);

                if let Some(ad) = hata_degisken {
                    self.instructions.push(OpCode::DefineVar(ad.into()));
                } else {
                    self.instructions.push(OpCode::Pop);
                }

                for k in hata_govde {
                    self.komut_derle(k);
                }

                let end_idx = self.instructions.len();
                self.instructions[jump_after_idx] = OpCode::Jump(end_idx);
            }
            unsupported => {
                self.errors.push(format!(
                    "Bytecode derleyici tarafından henüz desteklenmeyen komut: {:?}",
                    unsupported
                ));
            }
        }
    }
}
