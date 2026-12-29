use anyhow::Result;
use huma_syntax::ast::Komut;
use huma_syntax::lexer::Lexer;
use huma_syntax::parser::Parser;
use huma_syntax::token::Token;
use huma_syntax::HumaError;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tower_lsp::jsonrpc::Result as LspResult;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};
use walkdir::WalkDir;

const MAX_DOCUMENT_BYTES: usize = 64 * 1024 * 1024;
const MAX_WORKSPACE_FILES: usize = 10_000;

const KEYWORD_DOCS: &[(&str, &str)] = &[
    (
        "yazdır",
        "**yazdır** — Bir değeri ekrana yazar.\n\n```hüma\n\"Merhaba\"'yı yazdır\n```",
    ),
    (
        "olsun",
        "**olsun** — Değişken tanımlar veya değer atar.\n\n```hüma\nisim = \"Hüma\" olsun\n```",
    ),
    (
        "alsın",
        "**alsın** — Fonksiyon parametre listesini kapatır.\n\n```hüma\ntopla fonksiyon olsun a, b alsın {\n    (a + b)'yi döndür\n}\n```",
    ),
    (
        "fonksiyon",
        "**fonksiyon** — Yeni bir fonksiyon tanımlar.\n\n```hüma\nselamla fonksiyon olsun isim alsın {\n    (\"Merhaba \" + isim)'i yazdır\n}\n```",
    ),
    (
        "ise",
        "**ise** — Koşul ifadesi (if).\n\n```hüma\nx > 0 ise {\n    \"Pozitif\"'i yazdır\n}\n```",
    ),
    (
        "yoksa",
        "**yoksa** — Koşul karşılanmadığında çalışır (else).\n\n```hüma\nx > 0 ise {\n    \"Pozitif\"'i yazdır\n} yoksa {\n    \"Negatif veya sıfır\"'ı yazdır\n}\n```",
    ),
    (
        "olduğu",
        "**olduğu sürece** — Koşullu döngü başlatır.\n\n```hüma\ni = 0 olsun\ni < 3 olduğu sürece {\n    i = i + 1 olsun\n}\n```",
    ),
    (
        "sürece",
        "**olduğu sürece** — Koşullu döngü başlatır.\n\n```hüma\ni = 0 olsun\ni < 3 olduğu sürece {\n    i = i + 1 olsun\n}\n```",
    ),
    (
        "döndür",
        "**döndür** — Fonksiyondan değer döndürür.\n\n```hüma\niki_katı fonksiyon olsun sayı alsın {\n    (sayı * 2)'yi döndür\n}\n```",
    ),
    (
        "yükle",
        "**yükle** — Bir kütüphane veya modülü yükler.\n\n```hüma\n\"matematik.hb\"'yi yükle\n```",
    ),
    (
        "olarak",
        "**olarak** — Yüklenen modüle ad alanı takma adı verir.\n\n```hüma\nyükle \"matematik.hb\" olarak mat\n```",
    ),
    (
        "dışa",
        "**dışa aktar** — Modül bağını açıkça dışa aktarır.\n\n```hüma\ndeğer = 1 olsun\ndeğer'i dışa aktar\n```",
    ),
    (
        "aktar",
        "**dışa aktar** — Modül bağını açıkça dışa aktarır.\n\n```hüma\ndeğer = 1 olsun\ndeğer'i dışa aktar\n```",
    ),
    (
        "ile",
        "**ile** — Doğal çağrı biçiminde argüman bağlar.\n\n```hüma\n1 ile 2'yi topla\n```",
    ),
    (
        "çağır",
        "**çağır** — Doğal çağrıyı açıkça sonlandırır.\n\n```hüma\n1 ile 2'yi topla çağır\n```",
    ),
    (
        "bekle",
        "**bekle** — Asenkron işlem sonucunu bekler.\n\n```hüma\nsonuç = bekle görev olsun\n```",
    ),
    (
        "kadar",
        "**kadar** — Aralık döngüsü üst sınırını belirtir.\n\n```hüma\ni = 0'dan 10'a kadar {\n    i'yi yazdır\n}\n```",
    ),
    (
        "her",
        "**her ... için** — Liste, metin veya sözlük anahtarları üzerinde gezer.\n\n```hüma\nher öğe [1, 2, 3] için {\n    öğe'yi yazdır\n}\n```",
    ),
    (
        "için",
        "**her ... için** — Yineleme döngüsünün kaynağını sonlandırır.\n\n```hüma\nher öğe [1, 2, 3] için {\n    öğe'yi yazdır\n}\n```",
    ),
    (
        "devam",
        "**devam** — Döngünün bir sonraki adımına atlar.\n\n```hüma\ni = 0'dan 5'e kadar {\n    i = 2 ise { devam }\n    i'yi yazdır\n}\n```",
    ),
    (
        "kır",
        "**kır** — İçinde bulunulan döngüyü sonlandırır.\n\n```hüma\ni = 0'dan 5'e kadar {\n    i = 3 ise { kır }\n    i'yi yazdır\n}\n```",
    ),
    (
        "dene",
        "**dene** — Hata yakalama bloğu başlatır.\n\n```hüma\ndene {\n    (10 / 0)'ı yazdır\n} yakala sorun {\n    sorun'u yazdır\n}\n```",
    ),
    (
        "yakala",
        "**yakala** — `dene` bloğundaki hatayı yakalar.\n\n```hüma\ndene {\n    (10 / 0)'ı yazdır\n} yakala sorun {\n    sorun'u yazdır\n}\n```",
    ),
    (
        "sınıf",
        "**sınıf** — Yeni bir sınıf tanımlar.\n\n```hüma\nSayaç sınıf olsun {\n    değer = 0 olsun\n}\n```",
    ),
    (
        "liste",
        "**liste** — Boş bir liste oluşturur.\n\n```hüma\nsayılar liste olsun\n```",
    ),
    (
        "ekle",
        "**ekle** — Listeye eleman ekler.\n\n```hüma\nsayılar liste olsun\nsayılar'a 5'i ekle\n```",
    ),
    (
        "çıkar",
        "**çıkar** — Listeden indeksle eleman çıkarır.\n\n```hüma\nsayılar = [1, 2] olsun\nsayılar'dan 0'ı çıkar\n```",
    ),
    (
        "uzunluğu",
        "**uzunluğu** — Koleksiyon veya metin uzunluğunu verir.",
    ),
    (
        "kendisi",
        "**kendisi** — Sınıf metotları içinde mevcut örneğe erişir.",
    ),
    ("doğru", "**doğru** — Mantıksal doğru değeri (`1`)."),
    ("yanlış", "**yanlış** — Mantıksal yanlış değeri (`0`)."),
    ("ve", "**ve** — Kısa devreli mantıksal VE operatörü."),
    ("veya", "**veya** — Kısa devreli mantıksal VEYA operatörü."),
    ("değil", "**değil** — Mantıksal DEĞİL operatörü."),
];

#[derive(Debug, Default)]
struct Document {
    text: String,
}

/// Kaynakta bir adı tanımlayan komut.
#[derive(Debug, Clone, PartialEq)]
enum TanimTuru {
    Fonksiyon(Vec<String>),
    Sinif,
    Degisken,
}

#[derive(Debug, Clone, PartialEq)]
struct Tanim {
    ad: String,
    tur: TanimTuru,
    /// Kaynağın 1 tabanlı satır/sütunu (tanımlayan komutun başlangıcı).
    satir: usize,
    sutun: usize,
}

/// Ayrıştırıcının AST'sinden fonksiyon, sınıf, değişken ve döngü değişkeni
/// tanımlarını kaynak sırasıyla toplar. Sözdizimi hatalı kaynakta da
/// ayrıştırılabilen komutların tanımları döner.
fn tanimlari_topla(text: &str) -> Vec<Tanim> {
    fn gez(komutlar: &[Komut], konum: (usize, usize), out: &mut Vec<Tanim>) {
        for komut in komutlar {
            komutu_gez(komut, konum, out);
        }
    }
    fn komutu_gez(komut: &Komut, konum: (usize, usize), out: &mut Vec<Tanim>) {
        let mut ekle = |ad: &String, tur| {
            out.push(Tanim {
                ad: ad.clone(),
                tur,
                satir: konum.0,
                sutun: konum.1,
            })
        };
        match komut {
            Komut::Konumlu {
                komut,
                satir,
                sutun,
            } => komutu_gez(komut, (*satir, *sutun), out),
            Komut::FonksiyonTanimla {
                ad,
                parametreler,
                govde,
            } => {
                ekle(ad, TanimTuru::Fonksiyon(parametreler.clone()));
                gez(govde, konum, out);
            }
            // Sınıf gövdesi komutları konum taşımaz; sınıfın konumu kullanılır.
            Komut::SinifTanimla { ad, metotlar } => {
                ekle(ad, TanimTuru::Sinif);
                gez(metotlar, konum, out);
            }
            Komut::DegiskenTanimla { ad, .. } => ekle(ad, TanimTuru::Degisken),
            Komut::AralikDongusu {
                degisken, govde, ..
            }
            | Komut::HerIcinDongusu {
                degisken, govde, ..
            } => {
                ekle(degisken, TanimTuru::Degisken);
                gez(govde, konum, out);
            }
            Komut::EgerKomutu {
                govde,
                degilse_govde,
                ..
            } => {
                gez(govde, konum, out);
                if let Some(govde) = degilse_govde {
                    gez(govde, konum, out);
                }
            }
            Komut::DonguKomutu { govde, .. } => gez(govde, konum, out),
            Komut::DeneKomutu {
                dene_govde,
                hata_govde,
                ..
            } => {
                gez(dene_govde, konum, out);
                gez(hata_govde, konum, out);
            }
            _ => {}
        }
    }
    let (program, _) = Parser::new(Lexer::new(text)).parse_program_with_diagnostics();
    let mut out = Vec::new();
    gez(&program, (1, 1), &mut out);
    out
}

/// Lexer üzerinden yorum ve metin içlerini hariç tutarak tam tanımlayıcı
/// eşleşmelerini döndürür.
fn referanslari_bul(text: &str, word: &str) -> Vec<Range> {
    let mut lexer = Lexer::new(text);
    let mut ranges = Vec::new();
    let utf16_len = word.encode_utf16().count() as u32;
    loop {
        let token = lexer.next_token();
        match token {
            Token::Son => break,
            Token::Tanimlayici(name) if name == word => {
                let (line, col) = lexer.get_token_pos();
                let start = Backend::source_position_to_lsp(text, line, col);
                let end = Position::new(start.line, start.character.saturating_add(utf16_len));
                ranges.push(Range { start, end });
            }
            _ => {}
        }
    }
    ranges
}

#[derive(Debug)]
struct Backend {
    client: Client,
    root: tokio::sync::RwLock<Option<PathBuf>>,
    docs: tokio::sync::Mutex<HashMap<Url, Document>>,
    shutdown_received: Arc<AtomicBool>,
}

impl Backend {
    fn scan_hb_files(root: &Path) -> Vec<PathBuf> {
        WalkDir::new(root)
            .max_depth(32)
            .follow_links(false)
            .into_iter()
            .filter_entry(|entry| {
                !matches!(
                    entry.file_name().to_str(),
                    Some(".git" | "target" | "huma_modulleri")
                )
            })
            .filter_map(|e| e.ok())
            .filter(|e| e.file_type().is_file())
            .map(|e| e.into_path())
            .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("hb"))
            .take(MAX_WORKSPACE_FILES)
            .collect()
    }

    fn read_workspace_source(path: &Path) -> Option<String> {
        let file = std::fs::File::open(path).ok()?;
        if file
            .metadata()
            .ok()
            .is_some_and(|metadata| metadata.len() > MAX_DOCUMENT_BYTES as u64)
        {
            return None;
        }
        let mut bytes = Vec::new();
        file.take((MAX_DOCUMENT_BYTES as u64) + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() > MAX_DOCUMENT_BYTES {
            return None;
        }
        String::from_utf8(bytes).ok()
    }

    fn document_limit_diagnostic() -> Diagnostic {
        Diagnostic {
            range: Range {
                start: Position::new(0, 0),
                end: Position::new(0, 1),
            },
            severity: Some(DiagnosticSeverity::ERROR),
            code: None,
            code_description: None,
            source: Some("huma".to_string()),
            message: format!(
                "Belge {} baytlık dil sunucusu sınırını aşıyor",
                MAX_DOCUMENT_BYTES
            ),
            related_information: None,
            tags: None,
            data: None,
        }
    }

    fn source_position_to_lsp(text: &str, line: usize, column: usize) -> Position {
        let line_index = line.saturating_sub(1);
        let character_index = column.saturating_sub(1);
        let utf16_column = text
            .lines()
            .nth(line_index)
            .map(|source_line| {
                source_line
                    .chars()
                    .take(character_index)
                    .map(char::len_utf16)
                    .sum::<usize>()
            })
            .unwrap_or(0);
        Position::new(
            u32::try_from(line_index).unwrap_or(u32::MAX),
            u32::try_from(utf16_column).unwrap_or(u32::MAX),
        )
    }

    fn word_at_position(text: &str, pos: Position) -> Option<String> {
        let line = text.lines().nth(pos.line as usize)?;
        let target_utf16 = pos.character as usize;
        let mut utf16_offset = 0;
        let mut byte_offset = None;
        for (index, ch) in line.char_indices() {
            if utf16_offset == target_utf16 {
                byte_offset = Some(index);
                break;
            }
            let next_offset = utf16_offset + ch.len_utf16();
            if target_utf16 < next_offset {
                return None;
            }
            utf16_offset = next_offset;
        }
        let byte_offset =
            byte_offset.or_else(|| (utf16_offset == target_utf16).then_some(line.len()))?;

        let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';

        let mut start = byte_offset;
        while let Some((index, ch)) = line[..start].char_indices().next_back() {
            if !is_word(ch) {
                break;
            }
            start = index;
        }

        let mut end = byte_offset;
        for (relative_index, ch) in line[byte_offset..].char_indices() {
            if !is_word(ch) {
                break;
            }
            end = byte_offset + relative_index + ch.len_utf8();
        }
        if start == end {
            return None;
        }
        Some(line[start..end].to_string())
    }

    fn diagnostics_for(text: &str) -> Vec<Diagnostic> {
        if text.len() > MAX_DOCUMENT_BYTES {
            return vec![Self::document_limit_diagnostic()];
        }
        let lexer = Lexer::new(text);
        let mut parser = Parser::new(lexer);
        let (_program, errors) = parser.parse_program_with_diagnostics();

        errors
            .into_iter()
            .filter_map(|e| match e {
                HumaError::SyntaxError { line, col, message } => {
                    let start = Self::source_position_to_lsp(text, line, col);
                    Some(Diagnostic {
                        range: Range {
                            start,
                            end: Position::new(start.line, start.character.saturating_add(1)),
                        },
                        severity: Some(DiagnosticSeverity::ERROR),
                        code: None,
                        code_description: None,
                        source: Some("huma".to_string()),
                        message,
                        related_information: None,
                        tags: None,
                        data: None,
                    })
                }
                _ => None,
            })
            .collect()
    }

    fn collect_builtin_function_names() -> Vec<String> {
        let re =
            Regex::new(r#"(?m)^\s*([A-Za-z_ÇĞİÖŞÜçğıöşü][\wÇĞİÖŞÜçğıöşü]*)\s+fonksiyon\s+olsun"#)
                .ok();
        let mut out = Vec::new();
        if let Some(re) = re {
            for (_name, content) in huma_stdlib::get_lib_files() {
                for cap in re.captures_iter(content) {
                    if let Some(m) = cap.get(1) {
                        out.push(m.as_str().to_string());
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    async fn belge_ve_calisma_alani_kaynaklari(&self, uri: &Url) -> Vec<(Url, String)> {
        let mut adaylar: Vec<(Url, String)> = {
            let docs = self.docs.lock().await;
            let mut acik: Vec<(Url, String)> = docs
                .iter()
                .filter(|(u, _)| *u != uri)
                .map(|(u, d)| (u.clone(), d.text.clone()))
                .collect();
            acik.sort_by(|a, b| a.0.as_str().cmp(b.0.as_str()));
            let mut adaylar: Vec<(Url, String)> = docs
                .get(uri)
                .map(|d| (uri.clone(), d.text.clone()))
                .into_iter()
                .collect();
            adaylar.extend(acik);
            adaylar
        };
        let mut seen: HashSet<String> = adaylar
            .iter()
            .map(|(u, _)| u.as_str().to_string())
            .collect();
        if let Some(root) = self.root.read().await.clone() {
            let mut files = Self::scan_hb_files(&root);
            files.sort();
            for path in files {
                let Ok(file_uri) = Url::from_file_path(&path) else {
                    continue;
                };
                if !seen.insert(file_uri.as_str().to_string()) {
                    continue;
                }
                if let Some(text) = Self::read_workspace_source(&path) {
                    adaylar.push((file_uri, text));
                }
            }
        }
        adaylar
    }

    /// Adın ilk tanımını belirlenimli sırayla arar: önce isteğin yapıldığı
    /// belge, sonra URI sırasıyla diğer açık belgeler, sonra yol sırasıyla
    /// çalışma alanındaki açık olmayan dosyalar.
    async fn tanim_bul(&self, uri: &Url, word: &str) -> Option<(Url, Tanim, String)> {
        for (aday_uri, text) in self.belge_ve_calisma_alani_kaynaklari(uri).await {
            if let Some(tanim) = tanimlari_topla(&text).into_iter().find(|t| t.ad == word) {
                return Some((aday_uri, tanim, text));
            }
        }
        None
    }

    /// Returns a Turkish documentation string for known Hüma keywords.
    fn keyword_hover(word: &str) -> Option<String> {
        KEYWORD_DOCS
            .iter()
            .find(|(keyword, _)| *keyword == word)
            .map(|(_, doc)| (*doc).to_string())
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> LspResult<InitializeResult> {
        self.client
            .log_message(MessageType::INFO, "Hüma LSP başlatıldı.")
            .await;

        let root = params
            .root_uri
            .and_then(|u| u.to_file_path().ok())
            .or_else(|| {
                params
                    .workspace_folders
                    .and_then(|mut w| w.pop())
                    .and_then(|f| f.uri.to_file_path().ok())
            });
        if let Some(r) = root {
            *self.root.write().await = Some(r);
        }

        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(
                    TextDocumentSyncKind::FULL,
                )),
                definition_provider: Some(OneOf::Left(true)),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                document_symbol_provider: Some(OneOf::Left(true)),
                references_provider: Some(OneOf::Left(true)),
                completion_provider: Some(CompletionOptions {
                    resolve_provider: Some(false),
                    trigger_characters: Some(vec![".".to_string(), "'".to_string()]),
                    ..Default::default()
                }),
                ..Default::default()
            },
            server_info: Some(ServerInfo {
                name: "huma-lsp".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client
            .log_message(MessageType::INFO, "Hüma LSP hazır.")
            .await;
    }

    async fn shutdown(&self) -> LspResult<()> {
        self.shutdown_received.store(true, Ordering::SeqCst);
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri.clone();
        let text = params.text_document.text;
        if text.len() > MAX_DOCUMENT_BYTES {
            self.docs.lock().await.remove(&uri);
            self.client
                .publish_diagnostics(uri, vec![Self::document_limit_diagnostic()], None)
                .await;
            return;
        }
        self.docs
            .lock()
            .await
            .insert(uri.clone(), Document { text: text.clone() });

        let diags = Self::diagnostics_for(&text);
        self.client.publish_diagnostics(uri, diags, None).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri.clone();
        if let Some(change) = params.content_changes.into_iter().last() {
            let text = change.text;
            if text.len() > MAX_DOCUMENT_BYTES {
                self.docs.lock().await.remove(&uri);
                self.client
                    .publish_diagnostics(uri, vec![Self::document_limit_diagnostic()], None)
                    .await;
                return;
            }
            self.docs
                .lock()
                .await
                .insert(uri.clone(), Document { text: text.clone() });
            let diags = Self::diagnostics_for(&text);
            self.client.publish_diagnostics(uri, diags, None).await;
        }
    }

    async fn hover(&self, params: HoverParams) -> LspResult<Option<Hover>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;

        let word = {
            let docs = self.docs.lock().await;
            let Some(doc) = docs.get(&uri) else {
                return Ok(None);
            };
            let Some(word) = Self::word_at_position(&doc.text, pos) else {
                return Ok(None);
            };
            word
        };

        // 1) Anahtar sözcük belgeleri
        if let Some(doc_str) = Self::keyword_hover(&word) {
            return Ok(Some(Hover {
                contents: HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: doc_str,
                }),
                range: None,
            }));
        }

        // 2) Çekirdek yerleşikler
        if let Some((name, detail)) = huma_stdlib::CORE_BUILTINS
            .iter()
            .find(|(name, _)| *name == word)
        {
            return Ok(Some(Hover {
                contents: HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: format!("**{name}** *(yerleşik)*\n\n{detail}"),
                }),
                range: None,
            }));
        }

        // 3) Kullanıcı tanımları (geçerli belge, açık belgeler, çalışma alanı)
        let Some((_, tanim, _)) = self.tanim_bul(&uri, &word).await else {
            return Ok(None);
        };
        let value = match tanim.tur {
            TanimTuru::Fonksiyon(parametreler) if parametreler.is_empty() => {
                format!("**{}** *(fonksiyon)*", tanim.ad)
            }
            TanimTuru::Fonksiyon(parametreler) => format!(
                "**{}** *(fonksiyon)*\n\nParametreler: `{}`",
                tanim.ad,
                parametreler.join(", ")
            ),
            TanimTuru::Sinif => format!("**{}** *(sınıf)*", tanim.ad),
            TanimTuru::Degisken => format!("**{}** *(değişken)*", tanim.ad),
        };
        Ok(Some(Hover {
            contents: HoverContents::Markup(MarkupContent {
                kind: MarkupKind::Markdown,
                value,
            }),
            range: None,
        }))
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> LspResult<Option<GotoDefinitionResponse>> {
        let uri = params.text_document_position_params.text_document.uri;
        let pos = params.text_document_position_params.position;

        let word = {
            let docs = self.docs.lock().await;
            let Some(doc) = docs.get(&uri) else {
                return Ok(None);
            };
            let Some(word) = Self::word_at_position(&doc.text, pos) else {
                return Ok(None);
            };
            word
        };
        let Some((tanim_uri, tanim, text)) = self.tanim_bul(&uri, &word).await else {
            return Ok(None);
        };
        let start = Self::source_position_to_lsp(&text, tanim.satir, tanim.sutun);
        let end = Position::new(
            start.line,
            start
                .character
                .saturating_add(tanim.ad.encode_utf16().count() as u32),
        );
        Ok(Some(GotoDefinitionResponse::Scalar(Location {
            uri: tanim_uri,
            range: Range { start, end },
        })))
    }

    async fn document_symbol(
        &self,
        params: DocumentSymbolParams,
    ) -> LspResult<Option<DocumentSymbolResponse>> {
        let uri = params.text_document.uri;
        let text = {
            let docs = self.docs.lock().await;
            let Some(doc) = docs.get(&uri) else {
                return Ok(None);
            };
            doc.text.clone()
        };
        let symbols: Vec<DocumentSymbol> = tanimlari_topla(&text)
            .into_iter()
            .map(|tanim| {
                let start = Self::source_position_to_lsp(&text, tanim.satir, tanim.sutun);
                let end = Position::new(
                    start.line,
                    start
                        .character
                        .saturating_add(tanim.ad.encode_utf16().count() as u32),
                );
                let range = Range { start, end };
                let (kind, detail) = match tanim.tur {
                    TanimTuru::Fonksiyon(params) => (
                        SymbolKind::FUNCTION,
                        if params.is_empty() {
                            Some("fonksiyon".to_string())
                        } else {
                            Some(format!("({})", params.join(", ")))
                        },
                    ),
                    TanimTuru::Sinif => (SymbolKind::CLASS, Some("sınıf".to_string())),
                    TanimTuru::Degisken => (SymbolKind::VARIABLE, None),
                };
                #[allow(deprecated)]
                DocumentSymbol {
                    name: tanim.ad,
                    detail,
                    kind,
                    tags: None,
                    deprecated: None,
                    range,
                    selection_range: range,
                    children: None,
                }
            })
            .collect();
        Ok(Some(DocumentSymbolResponse::Nested(symbols)))
    }

    async fn references(&self, params: ReferenceParams) -> LspResult<Option<Vec<Location>>> {
        let uri = params.text_document_position.text_document.uri;
        let pos = params.text_document_position.position;
        let word = {
            let docs = self.docs.lock().await;
            let Some(doc) = docs.get(&uri) else {
                return Ok(None);
            };
            let Some(word) = Self::word_at_position(&doc.text, pos) else {
                return Ok(None);
            };
            word
        };
        let mut locations = Vec::new();
        for (doc_uri, text) in self.belge_ve_calisma_alani_kaynaklari(&uri).await {
            for range in referanslari_bul(&text, &word) {
                locations.push(Location {
                    uri: doc_uri.clone(),
                    range,
                });
            }
        }
        Ok(Some(locations))
    }

    async fn completion(&self, params: CompletionParams) -> LspResult<Option<CompletionResponse>> {
        let uri = params.text_document_position.text_document.uri;
        let mut items = Vec::new();
        let mut seen = HashSet::new();

        // 1) Anahtar sözcükler
        let keywords: &[(&str, &str)] = &[
            ("yazdır", "Bir değeri ekrana yazar"),
            ("olsun", "Değişken tanımlar veya değer atar"),
            ("alsın", "Fonksiyon parametrelerini tanımlar"),
            ("fonksiyon", "Yeni bir fonksiyon tanımlar"),
            ("sınıf", "Yeni bir sınıf tanımlar"),
            ("ise", "Koşul ifadesi (if)"),
            ("yoksa", "Koşul karşılanmadığında (else)"),
            ("olduğu", "'olduğu sürece' döngüsünün parçası"),
            ("sürece", "'olduğu sürece' döngüsünün parçası"),
            ("her", "'her öğe kaynak için' yineleme döngüsü"),
            ("için", "'her ... için' döngü başlığını kapatır"),
            ("kadar", "Aralık döngüsü üst sınırı"),
            ("devam", "Döngünün sonraki adımına geçer"),
            ("kır", "Döngüyü sonlandırır"),
            ("döndür", "Fonksiyondan değer döndürür"),
            ("ve", "Mantıksal VE (AND)"),
            ("veya", "Mantıksal VEYA (OR)"),
            ("değil", "Mantıksal DEĞİL (NOT)"),
            ("yükle", "Modül yükler"),
            ("olarak", "Modüle takma ad verir"),
            ("dışa", "'dışa aktar' modül dışa aktarımı"),
            ("aktar", "'dışa aktar' modül dışa aktarımı"),
            ("liste", "Boş liste oluşturur"),
            ("ekle", "Listeye eleman ekler"),
            ("çıkar", "Listeden eleman çıkarır"),
            ("uzunluğu", "Boyutu döndürür"),
            ("kendisi", "Sınıf içi öz-referans"),
            ("doğru", "Mantıksal doğru (1)"),
            ("yanlış", "Mantıksal yanlış (0)"),
            ("dene", "Hata yakalama bloğu"),
            ("yakala", "Hata yakalar"),
            ("ile", "Doğal çağrı argümanını bağlar"),
            ("bekle", "Asenkron görevi bekler"),
            ("çağır", "Doğal çağrıyı sonlandırır"),
        ];

        for (kw, desc) in keywords {
            if seen.insert((*kw).to_string()) {
                items.push(CompletionItem {
                    label: (*kw).to_string(),
                    kind: Some(CompletionItemKind::KEYWORD),
                    detail: Some((*desc).to_string()),
                    documentation: Some(Documentation::MarkupContent(MarkupContent {
                        kind: MarkupKind::Markdown,
                        value: format!("**{}** — Hüma anahtar sözcüğü\n\n{}", kw, desc),
                    })),
                    ..Default::default()
                });
            }
        }

        // 2) Geçerli belge sembolleri
        let doc_text = {
            let docs = self.docs.lock().await;
            docs.get(&uri).map(|d| d.text.clone())
        };
        if let Some(text) = doc_text {
            for tanim in tanimlari_topla(&text) {
                if seen.insert(tanim.ad.clone()) {
                    let (kind, detail) = match tanim.tur {
                        TanimTuru::Fonksiyon(params) => (
                            CompletionItemKind::FUNCTION,
                            format!("Belge fonksiyonu ({})", params.join(", ")),
                        ),
                        TanimTuru::Sinif => (CompletionItemKind::CLASS, "Belge sınıfı".to_string()),
                        TanimTuru::Degisken => {
                            (CompletionItemKind::VARIABLE, "Belge değişkeni".to_string())
                        }
                    };
                    items.push(CompletionItem {
                        label: tanim.ad,
                        kind: Some(kind),
                        detail: Some(detail),
                        ..Default::default()
                    });
                }
            }
        }

        // 3) Çekirdek yerleşikler
        for (name, detail) in huma_stdlib::CORE_BUILTINS {
            if seen.insert((*name).to_string()) {
                items.push(CompletionItem {
                    label: (*name).to_string(),
                    kind: Some(CompletionItemKind::FUNCTION),
                    detail: Some((*detail).to_string()),
                    ..Default::default()
                });
            }
        }

        // 4) Gömülü standart kütüphane fonksiyonları
        for n in Self::collect_builtin_function_names() {
            if seen.insert(n.clone()) {
                items.push(CompletionItem {
                    label: n,
                    kind: Some(CompletionItemKind::FUNCTION),
                    detail: Some("Gömülü kütüphane".to_string()),
                    ..Default::default()
                });
            }
        }

        Ok(Some(CompletionResponse::Array(items)))
    }
}

const MAX_LSP_FRAME_BYTES: usize = MAX_DOCUMENT_BYTES + 1024 * 1024;

fn parse_content_length_header(line: &str) -> Option<usize> {
    let (name, value) = line.split_once(':')?;
    if name.trim().eq_ignore_ascii_case("content-length") {
        value.trim().parse::<usize>().ok()
    } else {
        None
    }
}

fn is_exit_notification(body: &[u8]) -> bool {
    serde_json::from_slice::<serde_json::Value>(body)
        .ok()
        .is_some_and(|value| {
            value.get("method").and_then(|m| m.as_str()) == Some("exit")
                && value.get("id").is_none()
        })
}

struct ChannelReader {
    rx: tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>,
    pending: Vec<u8>,
    offset: usize,
}

impl ChannelReader {
    fn new(rx: tokio::sync::mpsc::UnboundedReceiver<Vec<u8>>) -> Self {
        Self {
            rx,
            pending: Vec::new(),
            offset: 0,
        }
    }
}

impl tokio::io::AsyncRead for ChannelReader {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        loop {
            if self.offset < self.pending.len() {
                let remaining = &self.pending[self.offset..];
                let to_copy = remaining.len().min(buf.remaining());
                buf.put_slice(&remaining[..to_copy]);
                self.offset += to_copy;
                if self.offset == self.pending.len() {
                    self.pending.clear();
                    self.offset = 0;
                }
                return std::task::Poll::Ready(Ok(()));
            }

            match self.rx.poll_recv(cx) {
                std::task::Poll::Ready(Some(chunk)) => {
                    if chunk.is_empty() {
                        continue;
                    }
                    let to_copy = chunk.len().min(buf.remaining());
                    buf.put_slice(&chunk[..to_copy]);
                    if to_copy < chunk.len() {
                        self.pending = chunk;
                        self.offset = to_copy;
                    }
                    return std::task::Poll::Ready(Ok(()));
                }
                std::task::Poll::Ready(None) => return std::task::Poll::Ready(Ok(())),
                std::task::Poll::Pending => return std::task::Poll::Pending,
            }
        }
    }
}

fn spawn_lsp_stdin_reader() -> tokio::sync::mpsc::UnboundedReceiver<Vec<u8>> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    std::thread::spawn(move || {
        use std::io::BufRead;
        let stdin = std::io::stdin();
        let mut reader = std::io::BufReader::new(stdin.lock());
        loop {
            let mut frame = Vec::new();
            let mut content_length = None;
            let mut line = String::new();
            let mut eof = false;

            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) => {
                        eof = true;
                        break;
                    }
                    Ok(_) => {
                        frame.extend_from_slice(line.as_bytes());
                        let trimmed = line.trim_end_matches(['\r', '\n']);
                        if trimmed.is_empty() {
                            break;
                        }
                        if let Some(len) = parse_content_length_header(trimmed) {
                            content_length = Some(len);
                        }
                    }
                    Err(_) => {
                        eof = true;
                        break;
                    }
                }
            }

            if eof {
                break;
            }
            let Some(length) = content_length else {
                break;
            };
            if length > MAX_LSP_FRAME_BYTES {
                break;
            }
            let mut body = vec![0u8; length];
            if reader.read_exact(&mut body).is_err() {
                break;
            }
            let exit = is_exit_notification(&body);
            frame.extend_from_slice(&body);
            if tx.send(frame).is_err() {
                break;
            }
            if exit {
                break;
            }
        }
    });
    rx
}

#[tokio::main]
async fn main() -> Result<()> {
    let stdin = ChannelReader::new(spawn_lsp_stdin_reader());
    let stdout = tokio::io::stdout();
    let shutdown_received = Arc::new(AtomicBool::new(false));
    let shutdown_flag = Arc::clone(&shutdown_received);

    let (service, socket) = LspService::new(move |client| Backend {
        client,
        root: tokio::sync::RwLock::new(None),
        docs: tokio::sync::Mutex::new(HashMap::new()),
        shutdown_received: Arc::clone(&shutdown_flag),
    });

    Server::new(stdin, stdout, socket).serve(service).await;
    let code = if shutdown_received.load(Ordering::SeqCst) {
        0
    } else {
        1
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::{
        is_exit_notification, parse_content_length_header, referanslari_bul, Backend, KEYWORD_DOCS,
    };
    use huma_syntax::lexer::Lexer;
    use huma_syntax::parser::Parser;
    use tower_lsp::lsp_types::Position;

    #[test]
    fn turkce_sozcugu_utf16_konumundan_bulur() {
        let text = "öğrenci_sayısı'nı yazdır";
        let word = Backend::word_at_position(
            text,
            Position {
                line: 0,
                character: 5,
            },
        );
        assert_eq!(word.as_deref(), Some("öğrenci_sayısı"));
    }

    #[test]
    fn emoji_sonrasindaki_utf16_konumunu_dogru_cevirir() {
        let text = "🙂 değer'i yazdır";
        let word = Backend::word_at_position(
            text,
            Position {
                line: 0,
                character: 5,
            },
        );
        assert_eq!(word.as_deref(), Some("değer"));
    }

    #[test]
    fn ayrac_uzerinde_sozcuk_dondurmez() {
        let word = Backend::word_at_position(
            "ad = 1 olsun",
            Position {
                line: 0,
                character: 3,
            },
        );
        assert!(word.is_none());
    }

    #[test]
    fn kaynak_konumunu_lsp_utf16_konumuna_cevirir() {
        let text = "🙂öğrenci = 1 olsun";
        assert_eq!(
            Backend::source_position_to_lsp(text, 1, 3),
            Position::new(0, 3)
        );
    }

    #[test]
    fn tum_keyword_hover_ornekleri_gecerli_sozdizimine_sahiptir() {
        let mut checked = 0usize;
        for (keyword, doc) in KEYWORD_DOCS {
            let mut rest = *doc;
            while let Some(start) = rest.find("```hüma\n") {
                let after = &rest[start + "```hüma\n".len()..];
                let Some(end) = after.find("\n```") else {
                    panic!("{keyword} hover örneğinde kapanmayan kod bloğu");
                };
                let snippet = &after[..end];
                let mut parser = Parser::new(Lexer::new(snippet));
                let (_program, errors) = parser.parse_program_with_diagnostics();
                assert!(
                    errors.is_empty(),
                    "{keyword} hover örneği geçersiz:\n{snippet}\nHatalar: {errors:?}"
                );
                checked += 1;
                rest = &after[end + "\n```".len()..];
            }
        }
        assert!(
            checked > 15,
            "en az 15 hover örneği doğrulanmalı: {checked}"
        );
    }

    #[test]
    fn referanslar_yorum_ve_metin_iclerini_haric_tutar() {
        let source =
            "// sayi burada yorumda\nsayi = 1 olsun\n\"sayi metinde\"'yi yazdır\nsayi'yı yazdır\n";
        let ranges = referanslari_bul(source, "sayi");
        assert_eq!(ranges.len(), 2, "{ranges:?}");
        assert_eq!(ranges[0].start, Position::new(1, 0));
        assert_eq!(ranges[1].start, Position::new(3, 0));
    }

    #[test]
    fn exit_bildirimi_ve_content_length_basligi_ayristirilir() {
        assert_eq!(parse_content_length_header("content-length: 42"), Some(42));
        assert_eq!(
            parse_content_length_header("Content-Length: 128"),
            Some(128)
        );
        assert_eq!(parse_content_length_header("Content-Type: utf-8"), None);
        assert!(is_exit_notification(
            br#"{"jsonrpc":"2.0","method":"exit"}"#
        ));
        assert!(!is_exit_notification(
            br#"{"jsonrpc":"2.0","id":1,"method":"exit"}"#
        ));
        assert!(!is_exit_notification(
            br#"{"jsonrpc":"2.0","id":1,"method":"shutdown"}"#
        ));
    }
}
