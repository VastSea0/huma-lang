//! # Hüma CLI — Unified Entry Point
//!
//! ```text
//! huma <dosya.hb>                   # Doğrudan .hb dosyasını çalıştır
//! huma -e '<kod>'                   # Satır içi Hüma kodunu çalıştır
//! huma run   <dosya.hb|betik> [--vm]# Dosya veya huma.json betiği çalıştır
//! huma build <dosya.hb> [-o çıktı]  # Bytecode'a derle (varsayılan: <ad>.hbc)
//! huma exec  <dosya.hbc>            # Bytecode çalıştır
//! huma repl                         # Etkileşimli REPL
//! huma test  [yol]                  # Testleri çalıştır (tests/ veya *_test.hb)
//! huma paket run <betik>            # huma.json betiğini yönetilen ortamda çalıştır
//! huma version                      # Sürüm bilgisi
//! ```

mod commands;
mod package_manager;

use anyhow::anyhow;
use clap::{Parser, Subcommand, ValueEnum};
use colored::Colorize;
use std::io::IsTerminal;

/// Standardised exit codes for CI/CD compatibility.
pub mod exit_codes {
    pub const SUCCESS: i32 = 0;
    pub const GENERAL_ERROR: i32 = 1;
    pub const FILE_NOT_FOUND: i32 = 2;
    pub const COMPILATION_ERROR: i32 = 3;
    pub const RUNTIME_ERROR: i32 = 4;
}

// ─── CLI Definition ────────────────────────────────────────────────────────

#[derive(Parser)]
#[command(
    name = "huma",
    version,
    about = "Hüma Programlama Dili — Birleşik Araç Takımı (Bilingual CLI)",
    long_about = "Hüma diline ait tüm araçları tek bir komut altında birleştirir.\n\
                  Tüm komutlar hem Türkçe hem İngilizce olarak kullanılabilir.\n\
                  Örn: 'huma run' veya 'huma çalıştır', 'huma build' veya 'huma derle'.",
    after_help = "Çıkış kodları: 0 başarı, 1 genel hata, 2 dosya bulunamadı, \
                  3 sözdizimi/derleme hatası, 4 çalışma zamanı hatası."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    /// Directly run a .hb source file (shortcut for `huma run <dosya>`)
    #[arg(value_name = "DOSYA")]
    file: Option<String>,

    /// Execute inline Hüma code directly
    #[arg(short = 'e', long = "eval", alias = "ifade", value_name = "KOD")]
    eval: Option<String>,

    /// Output diagnostics in JSON (machine-readable) format
    #[arg(long, global = true)]
    json: bool,

    /// Dış dünya yeteneği ver (tekrarlanabilir; ör. --izin dosya-okuma)
    #[arg(long = "izin", global = true, value_enum)]
    capabilities: Vec<CapabilityArg>,

    /// Tüm dış dünya yeteneklerini ver (yalnızca güvenilen kod için)
    #[arg(long = "tüm-izinler", alias = "allow-all", global = true)]
    allow_all: bool,

    /// Süreç içi FFI'yi ayrıca etkinleştir (yalnız güvenilen native kod)
    #[arg(
        long = "güvenilir-süreç-içi-ffi",
        alias = "trusted-in-process-ffi",
        global = true
    )]
    trusted_in_process_ffi: bool,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CapabilityArg {
    #[value(name = "dosya-okuma", alias = "file-read")]
    FileRead,
    #[value(name = "dosya-yazma", alias = "file-write")]
    FileWrite,
    #[value(name = "ağ-istemci", alias = "network-client")]
    NetworkClient,
    #[value(name = "ağ-sunucu", alias = "network-server")]
    NetworkServer,
    #[value(name = "süreç", alias = "process")]
    Process,
    #[value(name = "ffi")]
    Ffi,
    #[value(name = "veritabanı", alias = "database")]
    Database,
}

impl CapabilityArg {
    fn as_cli_flag(self) -> &'static str {
        match self {
            Self::FileRead => "dosya-okuma",
            Self::FileWrite => "dosya-yazma",
            Self::NetworkClient => "ağ-istemci",
            Self::NetworkServer => "ağ-sunucu",
            Self::Process => "süreç",
            Self::Ffi => "ffi",
            Self::Database => "veritabanı",
        }
    }
}

impl From<CapabilityArg> for huma_core::capability::Capability {
    fn from(value: CapabilityArg) -> Self {
        match value {
            CapabilityArg::FileRead => Self::FileRead,
            CapabilityArg::FileWrite => Self::FileWrite,
            CapabilityArg::NetworkClient => Self::NetworkClient,
            CapabilityArg::NetworkServer => Self::NetworkServer,
            CapabilityArg::Process => Self::Process,
            CapabilityArg::Ffi => Self::Ffi,
            CapabilityArg::Database => Self::Database,
        }
    }
}

#[derive(Subcommand)]
enum Commands {
    /// Bir .hb dosyasını, satır içi kodu veya huma.json içindeki betiği çalıştır
    #[command(alias = "çalıştır")]
    Run {
        /// .hb dosyası veya huma.json içindeki betik adı
        target: Option<String>,

        /// Satır içi Hüma kodunu doğrudan çalıştır
        #[arg(short = 'e', long = "eval", alias = "ifade", value_name = "KOD")]
        eval: Option<String>,

        /// Bytecode Sanal Makinesi (VM) kullanarak çalıştır
        #[arg(long = "vm")]
        vm: bool,
    },

    /// Bir Hüma kaynak dosyasını bytecode'a derle
    #[command(alias = "derle")]
    Build {
        /// Derlenecek .hb dosyası
        file: String,

        /// Çıktı bytecode dosyası (varsayılan: kaynakla aynı adda .hbc)
        #[arg(short, long)]
        output: Option<String>,

        /// Derleme sonucunu JSON olarak yazdır
        #[arg(long)]
        json: bool,
    },

    /// Derlenmiş bytecode (.hbc) dosyasını VM'de çalıştır
    #[command(alias = "yürüt")]
    Exec {
        /// Çalıştırılacak .hbc dosyası
        file: String,
    },

    /// Cranelift AOT kullanarak doğrudan native makine koduna (binary) derle
    #[command(alias = "native", alias = "makine")]
    Aot {
        /// Girdi .hb dosyası
        file: String,

        /// Çıktı binary adı (varsayılan: program)
        #[arg(short, long, default_value = "program")]
        output: String,

        /// Optimizasyon seviyesi (0=yok, 1=hız, 2=hız ve boyut)
        #[arg(short = 'O', long, default_value = "2")]
        opt_level: u8,
    },

    /// Etkileşimli REPL (Okuma-Değerlendirme-Yazdırma Döngüsü)
    #[command(alias = "kabuk")]
    Repl,

    /// Projedeki test dosyalarını çalıştırır (birim_test.hb çıktısını raporlar)
    #[command(alias = "sına")]
    Test {
        /// İsteğe bağlı: tek bir .hb dosyası veya bir klasör yolu
        target: Option<String>,
    },

    /// Kaynak dosyalarında sözcük ve sözdizimi denetimi yapar
    #[command(alias = "check")]
    Kontrol {
        /// Denetlenecek .hb dosyası veya dizin yolu
        yol: String,
    },

    /// Hüma kaynak dosyalarını yorumları koruyarak biçimlendirir
    #[command(name = "biçimle", alias = "bicimle", alias = "fmt")]
    Bicimle {
        /// Biçimlendirilecek .hb dosyası veya dizin yolu
        yol: String,

        /// Dosyaları değiştirmeden biçim uygunluğunu denetle
        #[arg(long = "kontrol", alias = "check")]
        check: bool,

        /// Tek dosyanın biçimlenmiş çıktısını standart çıktıya yaz
        #[arg(long = "stdout")]
        stdout: bool,
    },

    /// Paket yöneticisi (yerel kütüphane kurma, silme ve doğrulama)
    #[command(alias = "package")]
    Paket {
        #[command(subcommand)]
        action: PackageAction,
    },

    /// Sürüm checksum/ikili dosyalarını Ed25519 ile imzala veya doğrula
    #[command(name = "dağıtım", alias = "artifact")]
    Dagitim {
        #[command(subcommand)]
        action: DistributionAction,
    },

    /// Sürüm bilgisini göster
    #[command(alias = "sürüm")]
    Version,

    /// Proje bağımlılıklarını kurar (Kısa yol)
    #[command(alias = "install", alias = "add")]
    Kur {
        /// Paketin adı
        name: Option<String>,

        /// Yalnız yerel geliştirmede imzasız pakete açık onay verir; native ABI'yi etkinleştirmez
        #[arg(long = "güvenilir", alias = "trusted")]
        trusted: bool,
    },

    /// Yeni bir paket projesi şablonu oluşturur (Kısa yol)
    #[command(alias = "new")]
    Yeni {
        /// Paketin adı
        name: String,
    },

    /// Kurulu paketleri listeler (Kısa yol)
    #[command(alias = "liste", alias = "list")]
    Listele,

    /// Mevcut dizini ilklendirir (Kısa yol)
    #[command(name = "ilkle", alias = "init")]
    İlkle,
}

#[derive(Subcommand)]
enum DistributionAction {
    /// Bir dağıtım dosyasını imzala
    #[command(name = "imzala", alias = "sign")]
    Imzala {
        input: std::path::PathBuf,
        #[arg(long = "anahtar", alias = "key")]
        key: std::path::PathBuf,
        #[arg(short, long)]
        output: std::path::PathBuf,
    },
    /// Bir dağıtım dosyası ve imza zarfını doğrula
    #[command(name = "doğrula", alias = "verify")]
    Dogrula {
        input: std::path::PathBuf,
        signature: std::path::PathBuf,
    },
}

#[derive(Subcommand)]
pub enum PackageAction {
    /// Proje bağımlılıklarını kurar veya yeni bir paket ekler
    #[command(alias = "install", alias = "add", alias = "ekle")]
    Kur {
        /// Paketin adı (boş bırakılırsa tüm bağımlılıklar kurulur)
        name: Option<String>,

        /// Ayrılmış uyumluluk bayrağı; doğrulanmamış native ABI'yi etkinleştirmez
        #[arg(long = "güvenilir", alias = "trusted")]
        trusted: bool,
    },
    /// Kurulu bir paketi siler
    #[command(alias = "remove", alias = "uninstall")]
    Sil {
        /// Paketin adı
        name: String,
    },
    /// Mevcut tüm paketleri listeler
    #[command(alias = "list")]
    Liste,
    /// Yeni bir paket projesi şablonu oluşturur (yeni klasörde)
    #[command(alias = "new", alias = "create")]
    Yeni {
        /// Paketin adı
        name: String,
    },
    /// Mevcut dizini bir Hüma projesi olarak ilklendirir
    #[command(name = "ilkle", alias = "init")]
    İlkle,
    /// Projenin yayınlanmaya hazır olup olmadığını kontrol eder
    #[command(alias = "verify")]
    Doğrula,
    /// Mevcut paketin kanonik özetini Ed25519 ile imzalar
    #[command(name = "imzala", alias = "sign")]
    Imzala {
        /// 32 baytlık küçük harfli hex Ed25519 tohumunu içeren, izinleri 0600 dosya
        #[arg(long = "anahtar", alias = "key")]
        key: std::path::PathBuf,
    },
    /// Mevcut paketin huma.sig Ed25519 zarfını doğrular
    #[command(name = "imza-doğrula", alias = "verify-signature")]
    ImzaDogrula,
    /// İki paket metadata'sı arasında HMI/API geriye uyumluluğunu denetler
    #[command(name = "api-kontrol", alias = "check-api")]
    ApiKontrol {
        /// Önceki sürümün huma.json veya paket.json dosyası
        previous: std::path::PathBuf,
        /// Yeni sürümün huma.json veya paket.json dosyası
        current: std::path::PathBuf,
    },
    /// Projedeki bir betiği çalıştırır (npm run gibi)
    #[command(alias = "çalıştır", alias = "betik")]
    Run {
        /// Betiğin adı
        name: String,
    },
}

// ─── Main ──────────────────────────────────────────────────────────────────

fn main() {
    // Initialise structured tracing.
    // Interactive usage → coloured stderr.  JSON flag → machine-readable stdout.
    tracing_subscriber::fmt()
        .with_target(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();
    let exit_code = run(cli);
    std::process::exit(exit_code);
}

/// `--json` paket betiklerinin alt süreçlerine bu değişkenle taşınır.
const JSON_TANI_ENV: &str = "HUMA_JSON_TANI";

fn run(cli: Cli) -> i32 {
    let json_diagnostics = cli.json || std::env::var_os(JSON_TANI_ENV).is_some_and(|v| v == "1");
    if json_diagnostics {
        std::env::set_var(JSON_TANI_ENV, "1");
    }
    let trusted_in_process_ffi = cli.trusted_in_process_ffi;
    let capability_set = if cli.allow_all {
        huma_core::capability::CapabilitySet::allow_all()
    } else {
        cli.capabilities.iter().copied().fold(
            huma_core::capability::CapabilitySet::deny_all(),
            |set, item| set.allow(item.into()),
        )
    };
    let _capability_guard = match huma_core::capability::install(capability_set) {
        Ok(guard) => guard,
        Err(message) => {
            eprintln!("hata: {message}");
            return exit_codes::GENERAL_ERROR;
        }
    };
    let result = match cli.command {
        Some(Commands::Run { target, eval, vm }) => {
            if let Some(code) = eval {
                if target.is_some() {
                    Err(anyhow!(
                        "'-e/--eval' ile birlikte dosya veya betik adı verilemez."
                    ))
                } else {
                    package_manager::verify_project_lock_if_present()
                        .and_then(|()| commands::run_source(&code, vm, trusted_in_process_ffi))
                }
            } else if let Some(t) = target {
                if std::path::Path::new(&t).is_file() {
                    package_manager::require_managed_run(std::path::Path::new(&t)).and_then(|()| {
                        if vm {
                            commands::run_vm_file(&t, trusted_in_process_ffi)
                        } else {
                            commands::run_file(&t, trusted_in_process_ffi)
                        }
                    })
                } else {
                    match package_manager::has_local_script(&t) {
                        Ok(true) => package_manager::run_script(&t),
                        Ok(false) => Err(dosya_bulunamadi(&t)),
                        Err(error) if std::path::Path::new("huma.json").exists() => Err(error),
                        Err(_) => Err(dosya_bulunamadi(&t)),
                    }
                }
            } else {
                match package_manager::get_local_metadata() {
                    Ok(meta) => {
                        if meta
                            .betikler
                            .as_ref()
                            .is_some_and(|scripts| scripts.contains_key("baslat"))
                        {
                            package_manager::run_script("baslat")
                        } else if meta
                            .betikler
                            .as_ref()
                            .is_some_and(|scripts| scripts.contains_key("start"))
                        {
                            package_manager::run_script("start")
                        } else {
                            Err(anyhow!(
                                "Paketin 'baslat' veya 'start' betiği yok. Bir .hb dosyası verin, '-e' kullanın veya huma.json içine bir betik ekleyin."
                            ))
                        }
                    }
                    Err(error) => Err(error.context(
                        "Ne bir .hb dosyası belirtildi ne de geçerli bir huma.json projesi bulundu",
                    )),
                }
            }
        }
        Some(Commands::Build { file, output, json }) => {
            let output = output.unwrap_or_else(|| commands::default_bytecode_output(&file));
            package_manager::require_managed_run(std::path::Path::new(&file))
                .and_then(|()| commands::build_file(&file, &output, json))
        }
        Some(Commands::Exec { file }) => {
            package_manager::require_managed_run(std::path::Path::new(&file))
                .and_then(|()| commands::exec_bytecode(&file, trusted_in_process_ffi))
        }
        Some(Commands::Aot {
            file,
            output,
            opt_level,
        }) => package_manager::require_managed_run(std::path::Path::new(&file))
            .and_then(|()| commands::compile_aot(&file, &output, opt_level)),
        Some(Commands::Repl) => commands::start_repl(trusted_in_process_ffi),

        Some(Commands::Test { target }) => {
            let mut test_capability_args = Vec::new();
            for cap in &cli.capabilities {
                test_capability_args.push("--izin".to_string());
                test_capability_args.push(cap.as_cli_flag().to_string());
            }
            if cli.allow_all {
                test_capability_args.push("--tüm-izinler".to_string());
            }
            if cli.trusted_in_process_ffi {
                test_capability_args.push("--güvenilir-süreç-içi-ffi".to_string());
            }
            commands::run_tests(target.as_deref(), &test_capability_args)
        }
        Some(Commands::Kontrol { yol }) => commands::check_path(&yol),
        Some(Commands::Bicimle { yol, check, stdout }) => {
            commands::format_path(&yol, check, stdout)
        }
        Some(Commands::Paket { action }) => match action {
            PackageAction::Kur { name, trusted } => {
                package_manager::install_package(name.as_deref(), trusted)
            }
            PackageAction::Sil { name } => package_manager::remove_package(&name),
            PackageAction::Yeni { name } => package_manager::create_package(&name),
            PackageAction::İlkle => package_manager::init_project(),
            PackageAction::Liste => package_manager::list_packages(),
            PackageAction::Doğrula => package_manager::verify_package(),
            PackageAction::Imzala { key } => package_manager::sign_current_package(&key),
            PackageAction::ImzaDogrula => package_manager::verify_current_package_signature(),
            PackageAction::ApiKontrol { previous, current } => {
                package_manager::check_api_compatibility(&previous, &current)
            }
            PackageAction::Run { name } => package_manager::run_script(&name),
        },
        Some(Commands::Dagitim { action }) => match action {
            DistributionAction::Imzala { input, key, output } => {
                package_manager::sign_distribution_artifact(&input, &key, &output)
            }
            DistributionAction::Dogrula { input, signature } => {
                package_manager::verify_distribution_artifact(&input, &signature)
            }
        },

        Some(Commands::Kur { name, trusted }) => {
            package_manager::install_package(name.as_deref(), trusted)
        }
        Some(Commands::Yeni { name }) => package_manager::create_package(&name),
        Some(Commands::Listele) => package_manager::list_packages(),
        Some(Commands::İlkle) => package_manager::init_project(),

        Some(Commands::Version) => {
            println!(
                "{} {} ({} {})",
                "Hüma".bright_cyan().bold(),
                env!("CARGO_PKG_VERSION").bright_white().bold(),
                std::env::consts::OS,
                std::env::consts::ARCH,
            );
            Ok(())
        }
        // No subcommand — check if `-e` or a bare file was passed
        None => {
            if let Some(code) = cli.eval {
                if cli.file.is_some() {
                    Err(anyhow!(
                        "'-e/--eval' ile birlikte dosya veya betik adı verilemez."
                    ))
                } else {
                    package_manager::verify_project_lock_if_present()
                        .and_then(|()| commands::run_source(&code, false, trusted_in_process_ffi))
                }
            } else if let Some(file) = cli.file {
                if std::path::Path::new(&file).is_file() {
                    package_manager::require_managed_run(std::path::Path::new(&file))
                        .and_then(|()| commands::run_file(&file, trusted_in_process_ffi))
                } else {
                    match package_manager::has_local_script(&file) {
                        Ok(true) => package_manager::run_script(&file),
                        Ok(false) => Err(dosya_bulunamadi(&file)),
                        Err(error) if std::path::Path::new("huma.json").exists() => Err(error),
                        Err(_) => Err(dosya_bulunamadi(&file)),
                    }
                }
            } else {
                // Default: start the REPL
                commands::start_repl(trusted_in_process_ffi)
            }
        }
    };

    match result {
        Ok(()) => exit_codes::SUCCESS,
        Err(e) => {
            if json_diagnostics {
                // Başarısız paket betiğinin alt süreci kendi tanısını zaten
                // JSON olarak yazdı; ikinci bir zarf akışı bozardı.
                if e.downcast_ref::<package_manager::BetikCikisKodu>()
                    .is_none()
                {
                    eprintln!("{}", tani_json(&e));
                }
            } else if e
                .downcast_ref::<package_manager::BetikCikisKodu>()
                .is_none()
            {
                let use_color =
                    std::io::stderr().is_terminal() && std::env::var_os("NO_COLOR").is_none();
                if let Some(source_err) = e
                    .chain()
                    .find_map(|cause| cause.downcast_ref::<commands::SourceError>())
                {
                    eprintln!(
                        "{}",
                        huma_core::error::format_diagnostic(
                            &source_err.error,
                            Some(&source_err.file),
                            Some(&source_err.source),
                            use_color,
                        )
                    );
                } else if let Some(he) = e
                    .chain()
                    .find_map(|cause| cause.downcast_ref::<huma_core::HumaError>())
                {
                    eprintln!(
                        "{}",
                        huma_core::error::format_diagnostic(he, None, None, use_color)
                    );
                } else {
                    let prefix = if use_color {
                        "hata:".bright_red().bold().to_string()
                    } else {
                        "hata:".to_string()
                    };
                    eprintln!("{prefix} {e:#}");
                }
            } else {
                eprintln!("hata: {e:#}");
            }
            hata_cikis_kodu(&e)
        }
    }
}

/// `--json` için tek satırlık `DiagnosticEnvelope`. Dil hataları kendi
/// kod/kategori/konumunu taşır; diğer araç hataları `HUMA-CLI-0001` olur.
fn tani_json(e: &anyhow::Error) -> String {
    use huma_core::error::{DiagnosticEnvelope, ErrorCategory};
    let arac_tanisi = |code: &str, category, details| DiagnosticEnvelope {
        schema_version: DiagnosticEnvelope::SCHEMA_VERSION,
        code: code.to_string(),
        category,
        message: format!("{e:#}"),
        location: None,
        stack: Box::default(),
        details: Box::new(details),
        causes: Box::default(),
    };
    let envelope = e
        .chain()
        .find_map(|cause| cause.downcast_ref::<huma_core::HumaError>())
        .map(huma_core::HumaError::diagnostic)
        .or_else(|| {
            e.chain()
                .find_map(|cause| cause.downcast_ref::<std::io::Error>())
                .map(|io| {
                    let details = [("io_kind".to_string(), format!("{:?}", io.kind()))].into();
                    arac_tanisi("HUMA-IO-0001", ErrorCategory::Io, details)
                })
        })
        .unwrap_or_else(|| arac_tanisi("HUMA-CLI-0001", ErrorCategory::Arac, Default::default()));
    serde_json::to_string(&envelope).unwrap_or_else(|error| {
        // Zarf yalnız metin ve sayılardan oluşur; serileştirme hatası
        // beklenmez, yine de çıktı JSON olarak kalır.
        serde_json::json!({
            "schema_version": 1,
            "code": "HUMA-CLI-0002",
            "category": "arac",
            "message": error.to_string(),
        })
        .to_string()
    })
}

fn dosya_bulunamadi(hedef: &str) -> anyhow::Error {
    std::io::Error::new(
        std::io::ErrorKind::NotFound,
        format!("'{hedef}' adlı dosya veya proje betiği bulunamadı."),
    )
    .into()
}

/// Hata zincirindeki ilk tanınan nedene göre çıkış kodu seçer.
fn hata_cikis_kodu(e: &anyhow::Error) -> i32 {
    if let Some(package_manager::BetikCikisKodu(code)) = e.downcast_ref() {
        return *code;
    }
    for cause in e.chain() {
        if let Some(io) = cause.downcast_ref::<std::io::Error>() {
            if io.kind() == std::io::ErrorKind::NotFound {
                return exit_codes::FILE_NOT_FOUND;
            }
        }
        if let Some(he) = cause.downcast_ref::<huma_core::HumaError>() {
            return match he {
                huma_core::HumaError::IoError(io) if io.kind() == std::io::ErrorKind::NotFound => {
                    exit_codes::FILE_NOT_FOUND
                }
                huma_core::HumaError::CompileError(_)
                | huma_core::HumaError::SyntaxError { .. } => exit_codes::COMPILATION_ERROR,
                huma_core::HumaError::RuntimeError(_) => exit_codes::RUNTIME_ERROR,
                _ => exit_codes::GENERAL_ERROR,
            };
        }
    }
    exit_codes::GENERAL_ERROR
}
