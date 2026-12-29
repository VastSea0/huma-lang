//! Implementations for each CLI subcommand.

use anyhow::{Context, Result};
use colored::Colorize;
use huma_core::interpreter::Yorumlayici;
use huma_core::lexer::Lexer;
use huma_core::parser::Parser;
use huma_core::vm::VM;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use wait_timeout::ChildExt;

const MAX_TEST_OUTPUT_BYTES: usize = 16 * 1024 * 1024;
const MAX_REPL_INPUT_BYTES: usize = 1024 * 1024;
const MAX_TEST_FILES: usize = 10_000;

/// Yorumlayıcıya standart kütüphaneleri ve ağ görev bekleyicisini kurar.
fn yorumlayiciyi_hazirla(interp: &mut Yorumlayici, trusted_in_process_ffi: bool) {
    huma_core::standart_kutuphaneleri_kaydet(
        &mut interp.global_degiskenler,
        trusted_in_process_ffi,
    );
    huma_stdlib_net::yorumlayiciyi_yapilandir(interp);
}

/// VM'e yorumlayıcıyla aynı standart kütüphaneleri kurar.
fn vm_hazirla(program: huma_core::bytecode::Program, trusted_in_process_ffi: bool) -> VM {
    let mut vm = VM::new(program).with_task_host(huma_stdlib_net::vm_task_host());
    huma_core::standart_kutuphaneleri_kaydet(vm.global_degiskenler_mut(), trusted_in_process_ffi);
    if trusted_in_process_ffi {
        vm = vm.with_native_call_host(huma_stdlib_native::vm_call_host());
    }
    vm
}

/// Kaynak metni ve dosya adını `HumaError` zincirini bozmadan taşır.
#[derive(Debug)]
pub struct SourceError {
    pub error: huma_core::HumaError,
    pub file: String,
    pub source: String,
}

impl std::fmt::Display for SourceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&huma_core::error::format_diagnostic(
            &self.error,
            Some(&self.file),
            Some(&self.source),
            false,
        ))
    }
}

impl std::error::Error for SourceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

fn wrap_source_error(error: huma_core::HumaError, file: &str, source: &str) -> anyhow::Error {
    SourceError {
        error,
        file: file.to_string(),
        source: source.to_string(),
    }
    .into()
}

/// Run a `.hb` source file through the tree-walking interpreter.
pub fn run_file(path: &str, trusted_in_process_ffi: bool) -> Result<()> {
    let source = huma_compiler::pipeline::read_source_file(path)
        .with_context(|| format!("'{}' dosyası okunamadı", path))?;
    run_source_named(&source, path, false, trusted_in_process_ffi)
}

/// Run a `.hb` source file by compiling to Bytecode and executing in Bytecode VM.
pub fn run_vm_file(path: &str, trusted_in_process_ffi: bool) -> Result<()> {
    let source = huma_compiler::pipeline::read_source_file(path)
        .with_context(|| format!("'{}' dosyası okunamadı", path))?;
    run_source_named(&source, path, true, trusted_in_process_ffi)
}

/// Execute inline Hüma source text on the interpreter or VM.
pub fn run_source(source: &str, vm: bool, trusted_in_process_ffi: bool) -> Result<()> {
    run_source_named(source, "<ifade>", vm, trusted_in_process_ffi)
}

fn run_source_named(
    source: &str,
    file: &str,
    vm: bool,
    trusted_in_process_ffi: bool,
) -> Result<()> {
    if vm {
        eprintln!("Uyarı: Hüma VM deneysel bir backend'dir; normatif backend yorumlayıcıdır.");
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let (program_ast, diagnostics) = parser.parse_program_with_diagnostics();
        if let Some(first) = diagnostics.into_iter().next() {
            return Err(wrap_source_error(first, file, source));
        }

        let mut derleyici = huma_core::compiler::Derleyici::new();
        let bytecode_prog = derleyici.derle_kontrollu(program_ast).map_err(|err| {
            wrap_source_error(huma_core::HumaError::CompileError(err), file, source)
        })?;

        let mut vm = vm_hazirla(bytecode_prog, trusted_in_process_ffi);
        vm.run_checked()
            .map_err(|err| wrap_source_error(err, file, source))?;
        Ok(())
    } else {
        let mut interp = Yorumlayici::new();
        yorumlayiciyi_hazirla(&mut interp, trusted_in_process_ffi);
        execute_source(source, &mut interp).map_err(|err| wrap_source_error(err, file, source))
    }
}

/// Derive the default `.hbc` output path from a `.hb` source path.
pub fn default_bytecode_output(input: &str) -> String {
    let path = Path::new(input);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("cikti");
    let mut out = path.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    out.push(format!("{stem}.hbc"));
    out.to_string_lossy().into_owned()
}

/// Compile a `.hb` file to bytecode.
pub fn build_file(input: &str, output: &str, json_output: bool) -> Result<()> {
    if json_output {
        let result = huma_compiler::pipeline::compile_with_diagnostics(input, output)
            .with_context(|| format!("'{}' dosyası derlenirken hata oluştu", input))?;
        println!("{}", serde_json::to_string_pretty(&result)?);
    } else {
        huma_compiler::pipeline::compile_file(input, output)
            .with_context(|| format!("'{}' dosyası derlenirken hata oluştu", input))?;
        println!(
            "{} {} dosyası {} olarak derlendi.",
            "[Başarı]".bright_green().bold(),
            input.bright_white(),
            output.bright_cyan(),
        );
    }
    Ok(())
}

/// Execute a pre-compiled `.hbc` bytecode file in the VM.
pub fn exec_bytecode(path: &str, trusted_in_process_ffi: bool) -> Result<()> {
    eprintln!("Uyarı: Hüma VM deneysel bir backend'dir; normatif backend yorumlayıcıdır.");
    let program = huma_compiler::pipeline::load_bytecode(path)
        .with_context(|| format!("'{}' bytecode dosyası yüklenirken hata oluştu", path))?;

    let mut vm = vm_hazirla(program, trusted_in_process_ffi);
    vm.run_checked()?;
    Ok(())
}

/// Compile a `.hb` file to a native machine code binary using Cranelift AOT.
pub fn compile_aot(input: &str, output_name: &str, opt_level: u8) -> Result<()> {
    eprintln!("Uyarı: AOT yalnız deneysel sayısal alt kümeyi destekler.");
    let source = huma_compiler::pipeline::read_source_file(input)
        .with_context(|| format!("'{}' dosyası okunamadı", input))?;

    let out_path = std::path::Path::new(output_name);
    let opts = huma_compiler::aot::AotOptions {
        output_bin: out_path,
        opt_level,
    };

    huma_compiler::aot::compile_to_binary(&source, &opts)
        .with_context(|| format!("'{}' Cranelift AOT derlemesi sırasında hata oluştu", input))?;

    println!(
        "{} Native binary üretildi: {}",
        "[Başarı]".bright_green().bold(),
        output_name.bright_cyan().bold(),
    );
    Ok(())
}

/// Start the interactive REPL.
pub fn start_repl(trusted_in_process_ffi: bool) -> Result<()> {
    let interactive = std::io::IsTerminal::is_terminal(&io::stdin());
    let use_color =
        std::io::IsTerminal::is_terminal(&io::stderr()) && std::env::var_os("NO_COLOR").is_none();
    if interactive {
        println!(
            "Hüma {} — Etkileşimli REPL (:yardım için yardım, :çıkış için çıkış)",
            env!("CARGO_PKG_VERSION")
        );
    }

    let mut interp = Yorumlayici::new();
    yorumlayiciyi_hazirla(&mut interp, trusted_in_process_ffi);
    let builtin_names: std::collections::BTreeSet<String> =
        interp.global_degiskenler.keys().cloned().collect();

    let mut line = String::new();
    let mut buffer = String::new();
    let stdin = io::stdin();
    let mut stdin = stdin.lock();

    loop {
        if interactive {
            let prompt = if buffer.is_empty() {
                "hüma > "
            } else {
                "...    "
            };
            print!("{prompt}");
            io::stdout().flush()?;
        }

        line.clear();
        let bytes_read = {
            let mut limited = (&mut stdin).take((MAX_REPL_INPUT_BYTES as u64) + 1);
            limited.read_line(&mut line)?
        };
        if bytes_read == 0 {
            if !buffer.trim().is_empty() {
                eval_repl_buffer(&buffer, &mut interp, use_color);
            }
            break;
        }
        if buffer.len().saturating_add(line.len()) > MAX_REPL_INPUT_BYTES {
            if line.len() > MAX_REPL_INPUT_BYTES {
                loop {
                    let available = stdin.fill_buf()?;
                    if available.is_empty() {
                        break;
                    }
                    if let Some(newline) = available.iter().position(|byte| *byte == b'\n') {
                        stdin.consume(newline + 1);
                        break;
                    }
                    let length = available.len();
                    stdin.consume(length);
                }
            }
            buffer.clear();
            eprintln!(
                "REPL girdisi {} bayt sınırını aşıyor.",
                MAX_REPL_INPUT_BYTES
            );
            continue;
        }

        if buffer.is_empty() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if matches!(trimmed, ":çıkış" | ":cikis" | ":exit" | "çıkış" | "exit") {
                if interactive {
                    println!("Çıkıldı.");
                }
                break;
            }
            if matches!(trimmed, ":yardım" | ":yardim" | ":help") {
                println!(
                    "Komutlar:\n  :yardım, :help          Bu yardımı göster\n  :temizle, :clear        Oturum değişkenlerini sıfırla\n  :değişkenler, :vars     Tanımlı kullanıcı değişkenlerini listele\n  :yükle <yol>, :load     Dosyayı mevcut oturuma yükle\n  :çıkış, çıkış, exit     REPL'den çık"
                );
                continue;
            }
            if matches!(trimmed, ":temizle" | ":clear") {
                interp = Yorumlayici::new();
                yorumlayiciyi_hazirla(&mut interp, trusted_in_process_ffi);
                println!("Oturum sıfırlandı.");
                continue;
            }
            if matches!(trimmed, ":değişkenler" | ":degiskenler" | ":vars") {
                let mut vars: Vec<(&String, &huma_core::value::Deger)> = interp
                    .global_degiskenler
                    .iter()
                    .filter(|(k, _)| !builtin_names.contains(*k))
                    .collect();
                vars.sort_by_key(|(k, _)| *k);
                if vars.is_empty() {
                    println!("Tanımlı kullanıcı değişkeni yok.");
                } else {
                    for (name, val) in vars {
                        println!("{name} = {val}");
                    }
                }
                continue;
            }
            if let Some(rest) = trimmed
                .strip_prefix(":yükle ")
                .or_else(|| trimmed.strip_prefix(":yukle "))
                .or_else(|| trimmed.strip_prefix(":load "))
            {
                let path = rest.trim();
                if path.is_empty() {
                    eprintln!("hata: dosya yolu verilmedi (kullanım: :yükle <yol>)");
                    continue;
                }
                match huma_compiler::pipeline::read_source_file(path) {
                    Ok(source) => {
                        if let Err(error) = execute_source(&source, &mut interp) {
                            eprintln!(
                                "{}",
                                huma_core::error::format_diagnostic(
                                    &error,
                                    Some(path),
                                    Some(&source),
                                    use_color,
                                )
                            );
                        }
                    }
                    Err(error) => {
                        eprintln!("hata: '{path}' dosyası okunamadı: {error}");
                    }
                }
                continue;
            }
        }

        buffer.push_str(&line);
        if repl_needs_more_input(&buffer) {
            continue;
        }

        eval_repl_buffer(&buffer, &mut interp, use_color);
        buffer.clear();
    }
    Ok(())
}

fn eval_repl_buffer(buffer: &str, interp: &mut Yorumlayici, use_color: bool) {
    let trimmed = buffer.trim();
    if trimmed.is_empty() {
        return;
    }
    match huma_core::parser::parse_repl_input(trimmed) {
        Ok(huma_core::parser::ReplInput::Komutlar(komutlar)) => {
            if let Err(error) = interp.yorumla_kontrollu(komutlar) {
                eprintln!(
                    "{}",
                    huma_core::error::format_diagnostic(
                        &error,
                        Some("<repl>"),
                        Some(trimmed),
                        use_color
                    )
                );
            }
        }
        Ok(huma_core::parser::ReplInput::Ifade(ifade)) => {
            match interp.ifade_calistir_kontrollu(ifade) {
                Ok(huma_core::value::Deger::Bos) => {}
                Ok(deger) => println!("=> {deger}"),
                Err(error) => {
                    eprintln!(
                        "{}",
                        huma_core::error::format_diagnostic(
                            &error,
                            Some("<repl>"),
                            Some(trimmed),
                            use_color
                        )
                    );
                }
            }
        }
        Err(error) => {
            eprintln!(
                "{}",
                huma_core::error::format_diagnostic(
                    &error,
                    Some("<repl>"),
                    Some(trimmed),
                    use_color
                )
            );
        }
    }
}

/// Dize literalleri ve `//` yorumlarını yok sayarak açık `{`, `(`, `[` dengesini ölçer.
fn repl_needs_more_input(source: &str) -> bool {
    let mut chars = source.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;
    let mut in_comment = false;
    let mut brace: isize = 0;
    let mut paren: isize = 0;
    let mut bracket: isize = 0;

    while let Some(ch) = chars.next() {
        if in_comment {
            if ch == '\n' {
                in_comment = false;
            }
            continue;
        }
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '/' if chars.peek() == Some(&'/') => {
                chars.next();
                in_comment = true;
            }
            '{' => brace += 1,
            '}' => brace = (brace - 1).max(0),
            '(' => paren += 1,
            ')' => paren = (paren - 1).max(0),
            '[' => bracket += 1,
            ']' => bracket = (bracket - 1).max(0),
            _ => {}
        }
    }

    brace > 0 || paren > 0 || bracket > 0
}

/// Run project/unit tests.
///
/// Discovery rules (v0.6 roadmap friendly):
/// - If `target` is a file: run only that file.
/// - If `target` is a directory: scan it recursively.
/// - If `target` is not given:
///   - Prefer `tests/` if it exists, otherwise scan current directory.
///
/// Test file matching:
/// - `*_test.hb`
/// - OR any `.hb` file under a `tests/` directory
pub fn run_tests(target: Option<&str>, capability_args: &[String]) -> Result<()> {
    let root = match target {
        Some(t) => PathBuf::from(t),
        None => {
            let tests_dir = PathBuf::from("tests");
            if tests_dir.exists() {
                tests_dir
            } else {
                PathBuf::from(".")
            }
        }
    };

    let mut files = Vec::new();
    if root.is_file() {
        if root.extension().and_then(|s| s.to_str()) == Some("hb") {
            files.push(root.clone());
        } else {
            anyhow::bail!("Test hedefi bir .hb dosyası olmalı: {}", root.display());
        }
    } else {
        collect_test_files(&root, &mut files)?;
    }

    files.sort();
    files.dedup();

    if files.is_empty() {
        println!(
            "{} Çalıştırılacak test dosyası bulunamadı. (Arama: {})",
            "Bilgi:".bright_yellow(),
            root.display().to_string().dimmed()
        );
        return Ok(());
    }

    println!(
        "{} {} test dosyası bulundu.",
        "Hüma:".bright_cyan(),
        files.len().to_string().bright_white().bold(),
    );

    let mut passed_files = 0usize;
    let mut failed_files = 0usize;

    for file in &files {
        let file_str = file.display().to_string();
        print!(
            "{} {} ... ",
            "[TEST]".bright_cyan().bold(),
            file_str.bright_white()
        );
        io::stdout().flush().ok();

        match run_test_file(file, capability_args) {
            Ok(TestOutcome::Passed { failed_tests }) => {
                if failed_tests > 0 {
                    failed_files += 1;
                    println!("{}", "FAIL".bright_red().bold());
                } else {
                    passed_files += 1;
                    println!("{}", "OK".bright_green().bold());
                }
            }
            Ok(TestOutcome::Golden) => {
                passed_files += 1;
                println!("{}", "OK (çıktı doğrulandı)".bright_green().bold());
            }
            Ok(TestOutcome::Unknown) => {
                passed_files += 1;
                println!(
                    "{}",
                    "OK (yalnız çalıştı; çıktı doğrulanmadı)".bright_yellow()
                );
            }
            Err(e) => {
                failed_files += 1;
                println!("{}", "ERROR".bright_red().bold());
                println!(
                    "  {} {}",
                    "↳".bright_black(),
                    format!("{:#}", e).bright_red()
                );
            }
        }
    }

    println!();
    println!("{}", "-----------------------------".bright_black());
    println!("Toplam Dosya: {}", files.len());
    println!("Başarılı: {}", passed_files.to_string().bright_green());
    println!("Başarısız: {}", failed_files.to_string().bright_red());
    println!("{}", "-----------------------------".bright_black());

    if failed_files > 0 {
        anyhow::bail!(
            "Bazı test dosyaları başarısız oldu ({} adet).",
            failed_files
        );
    }

    Ok(())
}

#[derive(Debug)]
enum TestOutcome {
    /// We detected a `birim_test.hb` report, and parsed failed test count.
    Passed { failed_tests: usize },
    /// Çıktı `.beklenen`/`.hata` dosyalarıyla birebir doğrulandı.
    Golden,
    /// Test ran without panic, but we couldn't detect a report.
    Unknown,
}

fn run_test_file(path: &Path, capability_args: &[String]) -> Result<TestOutcome> {
    fn read_pipe_limited<R: Read>(pipe: R, name: &str) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        pipe.take((MAX_TEST_OUTPUT_BYTES as u64) + 1)
            .read_to_end(&mut bytes)
            .with_context(|| format!("Test {name} okunamadı"))?;
        if bytes.len() > MAX_TEST_OUTPUT_BYTES {
            anyhow::bail!(
                "Test {name} {} bayt sınırını aşıyor.",
                MAX_TEST_OUTPUT_BYTES
            );
        }
        Ok(bytes)
    }

    let executable =
        std::env::current_exe().with_context(|| "Hüma test yürütülebilirinin yolu bulunamadı")?;
    let path = path
        .canonicalize()
        .with_context(|| format!("'{}' test yolu çözümlenemedi", path.display()))?;
    // Paket testleri modüllerini paket kökünden çözer (`huma paket run test`
    // ile aynı); paket dışındaki dosyalar çağıranın dizininde çalışır.
    let package_root = path
        .ancestors()
        .skip(1)
        .find(|dir| dir.join("huma.json").is_file());
    // Golden test: yanındaki `.beklenen` tam stdout'u, `.hata` beklenen hata
    // iletisini tanımlar (tests/golden_tests.rs ile aynı sözleşme).
    let expected_stdout = read_optional_text(&path.with_extension("beklenen"))?;
    let expected_error = read_optional_text(&path.with_extension("hata"))?;
    let mut command = Command::new(executable);
    if let Some(root) = package_root {
        command.current_dir(root);
    }
    command.arg("run");
    command.args(capability_args);
    if expected_error.is_some() {
        command.arg("--json");
    }
    let mut child = command
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("'{}' test süreci başlatılamadı", path.display()))?;
    let stdout = match child.stdout.take() {
        Some(stdout) => stdout,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Test standart çıktısı yakalanamadı")
        }
    };
    let stderr = match child.stderr.take() {
        Some(stderr) => stderr,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            anyhow::bail!("Test standart hatası yakalanamadı")
        }
    };
    let stdout_reader = match std::thread::Builder::new()
        .name("huma-test-stdout".to_string())
        .spawn(move || read_pipe_limited(stdout, "standart çıktısı"))
    {
        Ok(reader) => reader,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error).with_context(|| "Test çıktı okuyucusu başlatılamadı");
        }
    };
    let stderr_reader = match std::thread::Builder::new()
        .name("huma-test-stderr".to_string())
        .spawn(move || read_pipe_limited(stderr, "standart hatası"))
    {
        Ok(reader) => reader,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_reader.join();
            return Err(error).with_context(|| "Test hata okuyucusu başlatılamadı");
        }
    };
    let status = match child.wait_timeout(Duration::from_secs(3))? {
        Some(status) => status,
        None => {
            let _ = child.kill();
            let _ = child.wait();
            let _ = stdout_reader.join();
            let _ = stderr_reader.join();
            anyhow::bail!("Zaman aşımı (3s). Test süreci sonlandırıldı.")
        }
    };
    let stdout = stdout_reader
        .join()
        .map_err(|_| anyhow::anyhow!("Test çıktı okuyucusu beklenmedik biçimde sonlandı"))??;
    let stderr = stderr_reader
        .join()
        .map_err(|_| anyhow::anyhow!("Test hata okuyucusu beklenmedik biçimde sonlandı"))??;
    let out =
        String::from_utf8(stdout).with_context(|| "Test standart çıktısı geçerli UTF-8 değil")?;
    let stderr =
        String::from_utf8(stderr).with_context(|| "Test standart hatası geçerli UTF-8 değil")?;

    if expected_stdout.is_some() || expected_error.is_some() {
        let mut mismatches = Vec::new();
        if out != expected_stdout.clone().unwrap_or_default() {
            mismatches.push(format!(
                "stdout beklenenden farklı:\n--- beklenen\n{}--- gelen\n{}",
                expected_stdout.unwrap_or_default(),
                out
            ));
        }
        match expected_error {
            Some(error) if status.success() => mismatches.push(format!(
                "'{}' hatası bekleniyordu, program başarılı bitti",
                error.trim()
            )),
            Some(error) => {
                let canonical = canonical_error_from_stderr(&stderr);
                if !canonical.contains(error.trim()) {
                    mismatches.push(format!(
                        "hata beklenenden farklı:\n--- beklenen\n{}\n--- gelen\n{}",
                        error.trim(),
                        canonical.trim()
                    ));
                }
            }
            None if !status.success() => {
                mismatches.push(format!("beklenmeyen hata: {}", stderr.trim()))
            }
            _ => {}
        }
        return if mismatches.is_empty() {
            Ok(TestOutcome::Golden)
        } else {
            anyhow::bail!("{}", mismatches.join("\n"))
        };
    }

    if !status.success() {
        let detail = if stderr.trim().is_empty() {
            out.trim()
        } else {
            stderr.trim()
        };
        anyhow::bail!(
            "Test süreci başarısız oldu (çıkış: {}): {}",
            status
                .code()
                .map_or_else(|| "sinyal".to_string(), |code| code.to_string()),
            detail
        );
    }

    if let Some(failed) = parse_birim_test_failed_count(&out) {
        return Ok(TestOutcome::Passed {
            failed_tests: failed,
        });
    }

    // Fallback: If framework printed explicit failure marker, treat as failed.
    if out.contains("!!! HATA !!!") {
        return Ok(TestOutcome::Passed { failed_tests: 1 });
    }

    Ok(TestOutcome::Unknown)
}

fn read_optional_text(path: &Path) -> Result<Option<String>> {
    if !path.is_file() {
        return Ok(None);
    }
    std::fs::read_to_string(path)
        .map(Some)
        .with_context(|| format!("'{}' okunamadı", path.display()))
}

fn parse_birim_test_failed_count(output: &str) -> Option<usize> {
    // Example lines:
    // "Başarısız: 0"
    // "Başarısız: 3"
    for line in output.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("Başarısız:") {
            let n_str = rest.trim();
            if let Ok(n) = n_str.parse::<usize>() {
                return Some(n);
            }
        }
    }
    None
}

fn collect_test_files(root: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    fn collect(root: &Path, out: &mut Vec<PathBuf>, depth: usize) -> Result<()> {
        if depth > 32 {
            anyhow::bail!(
                "Test dizin derinliği 32 sınırını aşıyor: {}",
                root.display()
            );
        }
        if out.len() > MAX_TEST_FILES {
            anyhow::bail!("Test dosyası sayısı {} sınırını aşıyor.", MAX_TEST_FILES);
        }
        if !root.exists() {
            return Ok(());
        }
        let metadata = std::fs::symlink_metadata(root)
            .with_context(|| format!("Test yolu incelenemedi: {}", root.display()))?;
        if metadata.file_type().is_symlink() {
            anyhow::bail!(
                "Test keşfinde sembolik bağlantı reddedildi: {}",
                root.display()
            );
        }
        if metadata.is_file() {
            if is_test_file(root) {
                out.push(root.to_path_buf());
            }
            return Ok(());
        }
        if !metadata.is_dir() {
            return Ok(());
        }

        for entry in std::fs::read_dir(root)
            .with_context(|| format!("Dizin okunamadı: {}", root.display()))?
        {
            let entry = entry?;
            let path = entry.path();
            let file_type = entry.file_type()?;
            if file_type.is_symlink() {
                anyhow::bail!(
                    "Test keşfinde sembolik bağlantı reddedildi: {}",
                    path.display()
                );
            }
            if file_type.is_dir() {
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if matches!(name, "huma_modulleri" | "target" | ".git" | "node_modules") {
                    continue;
                }
                collect(&path, out, depth + 1)?;
            } else if file_type.is_file() && is_test_file(&path) {
                out.push(path);
                if out.len() > MAX_TEST_FILES {
                    anyhow::bail!("Test dosyası sayısı {} sınırını aşıyor.", MAX_TEST_FILES);
                }
            }
        }
        Ok(())
    }

    collect(root, out, 0)
}

fn is_test_file(path: &Path) -> bool {
    if path.extension().and_then(|s| s.to_str()) != Some("hb") {
        return false;
    }

    let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
    if file_name.ends_with("_test.hb") {
        return true;
    }

    if path.with_extension("beklenen").is_file() || path.with_extension("hata").is_file() {
        return true;
    }

    // Any `.hb` file under a `tests/` folder is considered a test.
    path.components().any(|c| c.as_os_str() == "tests")
}

fn canonical_error_from_stderr(stderr: &str) -> String {
    use huma_core::error::{DiagnosticEnvelope, ErrorCategory, HumaError, RuntimeDiagnostic};
    let Some(json_line) = stderr.lines().find(|line| line.starts_with('{')) else {
        return stderr.to_string();
    };
    let Ok(envelope) = serde_json::from_str::<DiagnosticEnvelope>(json_line) else {
        return stderr.to_string();
    };
    match envelope.category {
        ErrorCategory::Syntax => {
            if let Some(loc) = envelope.location {
                HumaError::SyntaxError {
                    line: loc.line,
                    col: loc.column,
                    message: envelope.message,
                }
                .to_string()
            } else {
                envelope.message
            }
        }
        ErrorCategory::Runtime => HumaError::RuntimeError(RuntimeDiagnostic {
            message: envelope.message,
            location: envelope.location,
            stack: envelope.stack.into_vec(),
        })
        .to_string(),
        ErrorCategory::Compile => HumaError::CompileError(envelope.message).to_string(),
        _ => envelope.message,
    }
}

/// Helper: lex → parse → interpret.
fn execute_source(source: &str, interp: &mut Yorumlayici) -> huma_core::HumaResult<()> {
    let lexer = Lexer::new(source);
    let mut parser = Parser::new(lexer);
    let (program, diagnostics) = parser.parse_program_with_diagnostics();
    if let Some(first) = diagnostics.into_iter().next() {
        return Err(first);
    }
    interp.yorumla_kontrollu(program)?;
    Ok(())
}

/// Dosya veya dizin altındaki `.hb` kaynak dosyalarını belirlenimli sırayla toplar.
fn collect_hb_files(root: &Path) -> Result<Vec<PathBuf>> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) -> Result<()> {
        if depth > 32 {
            anyhow::bail!("Kaynak keşfi azami derinliği (32) aştı.");
        }
        if out.len() > MAX_TEST_FILES {
            anyhow::bail!("Kaynak dosyası sayısı {} sınırını aşıyor.", MAX_TEST_FILES);
        }
        let metadata = std::fs::symlink_metadata(dir)
            .with_context(|| format!("Yol incelenemedi: {}", dir.display()))?;
        if metadata.file_type().is_symlink() {
            anyhow::bail!(
                "Kaynak keşfinde sembolik bağlantı reddedildi: {}",
                dir.display()
            );
        }
        if metadata.is_file() {
            out.push(dir.to_path_buf());
            return Ok(());
        }
        if !metadata.is_dir() {
            return Ok(());
        }
        for entry in
            std::fs::read_dir(dir).with_context(|| format!("Dizin okunamadı: {}", dir.display()))?
        {
            let entry = entry?;
            let path = entry.path();
            let file_type = entry.file_type()?;
            if file_type.is_symlink() {
                continue;
            }
            let name = entry.file_name();
            if file_type.is_dir() {
                if matches!(name.to_str(), Some(".git" | "target" | "huma_modulleri")) {
                    continue;
                }
                walk(&path, out, depth + 1)?;
            } else if file_type.is_file()
                && path.extension().and_then(|ext| ext.to_str()) == Some("hb")
            {
                out.push(path);
                if out.len() > MAX_TEST_FILES {
                    anyhow::bail!("Kaynak dosyası sayısı {} sınırını aşıyor.", MAX_TEST_FILES);
                }
            }
        }
        Ok(())
    }

    if !root.exists() {
        anyhow::bail!("Dosya veya dizin bulunamadı: {}", root.display());
    }
    let mut files = Vec::new();
    walk(root, &mut files, 0)?;
    files.sort();
    Ok(files)
}

/// Verilen `.hb` dosyasında veya dizindeki tüm `.hb` dosyalarında sözcük ve
/// sözdizimi denetimi yapar.
pub fn check_path(target: &str) -> Result<()> {
    let files = collect_hb_files(Path::new(target))?;
    if files.is_empty() {
        println!("Denetlenecek .hb dosyası bulunamadı: {target}");
        return Ok(());
    }
    let use_color =
        std::io::IsTerminal::is_terminal(&io::stderr()) && std::env::var_os("NO_COLOR").is_none();
    let mut failed_files = 0usize;
    let mut first_single_error: Option<anyhow::Error> = None;

    for file in &files {
        let file_str = file.display().to_string();
        let source = huma_compiler::pipeline::read_source_file(&file_str)
            .with_context(|| format!("Kaynak dosyası okunamadı: {file_str}"))?;
        let mut parser = Parser::new(Lexer::new(&source));
        let (_program, diagnostics) = parser.parse_program_with_diagnostics();
        if !diagnostics.is_empty() {
            failed_files += 1;
            if files.len() == 1 && diagnostics.len() == 1 {
                if let Some(error) = diagnostics.into_iter().next() {
                    first_single_error = Some(wrap_source_error(error, &file_str, &source));
                }
            } else {
                for error in diagnostics {
                    eprintln!(
                        "{}",
                        huma_core::error::format_diagnostic(
                            &error,
                            Some(&file_str),
                            Some(&source),
                            use_color,
                        )
                    );
                }
            }
        }
    }

    if let Some(error) = first_single_error {
        return Err(error);
    }
    if failed_files > 0 {
        anyhow::bail!(
            "{} dosyada sözdizimi hatası bulundu ({} dosya denetlendi).",
            failed_files,
            files.len()
        );
    }
    println!("{} dosya denetlendi, sözdizimi hatası yok.", files.len());
    Ok(())
}

/// Verilen `.hb` dosyasını veya dizindeki tüm `.hb` dosyalarını biçimlendirir.
pub fn format_path(target: &str, check_only: bool, to_stdout: bool) -> Result<()> {
    let root = Path::new(target);
    if to_stdout {
        if !root.is_file() {
            anyhow::bail!("'--stdout' yalnızca tek bir dosya ile kullanılabilir: {target}");
        }
        let source = huma_compiler::pipeline::read_source_file(target)
            .with_context(|| format!("Kaynak dosyası okunamadı: {target}"))?;
        let formatted = huma_core::formatter::bicimle(&source)
            .map_err(|error| wrap_source_error(error, target, &source))?;
        print!("{formatted}");
        return Ok(());
    }

    let files = collect_hb_files(root)?;
    if files.is_empty() {
        println!("Biçimlendirilecek .hb dosyası bulunamadı: {target}");
        return Ok(());
    }

    let mut needs_format = Vec::new();
    let mut updated_count = 0usize;
    for file in &files {
        let file_str = file.display().to_string();
        let source = huma_compiler::pipeline::read_source_file(&file_str)
            .with_context(|| format!("Kaynak dosyası okunamadı: {file_str}"))?;
        let formatted = huma_core::formatter::bicimle(&source)
            .map_err(|error| wrap_source_error(error, &file_str, &source))?;
        if formatted != source {
            if check_only {
                needs_format.push(file_str);
            } else {
                std::fs::write(file, formatted)
                    .with_context(|| format!("Biçimlenmiş dosya yazılamadı: {file_str}"))?;
                updated_count += 1;
            }
        }
    }

    if check_only {
        if !needs_format.is_empty() {
            for file in &needs_format {
                eprintln!("Biçimlendirme gerekiyor: {file}");
            }
            anyhow::bail!("{} dosya biçim standardına uymuyor.", needs_format.len());
        }
        println!("{} dosya biçim standardına uygun.", files.len());
    } else {
        println!(
            "{} dosya incelendi, {} dosya güncellendi.",
            files.len(),
            updated_count
        );
    }
    Ok(())
}
