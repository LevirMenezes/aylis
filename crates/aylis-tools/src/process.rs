//! Processos externos (cargo, adb, o programa do usuário) com a saída linha a linha,
//! cancelamento e as mensagens do compilador estruturadas.

use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};

use serde_json::Value;

use crate::Location;

/// De onde vem uma linha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    /// Progresso de uma ferramenta (cargo, aapt2...).
    Tool,
    /// Saída normal do programa do usuário.
    Program,
    /// Saída de erro do programa do usuário (`eprintln!`, exceções do Python).
    ProgramError,
}

/// Gravidade de uma mensagem do compilador.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
    Note,
}

/// Uma mensagem do compilador com o local (a lista de erros clicável).
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub level: Level,
    /// A mensagem curta (`cannot find value `x` in this scope`).
    pub message: String,
    /// Código do erro (`E0425`), se houver.
    pub code: Option<String>,
    pub location: Option<Location>,
    /// O texto completo como o compilador mostra (com o trecho do código).
    pub rendered: String,
}

/// Andamento de um trabalho.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Uma etapa começou ("Compilando...", "Instalando no aparelho...").
    Step(String),
    /// Uma linha de saída.
    Line(String, LineKind),
    Diagnostic(Diagnostic),
    /// Quantas unidades da compilação terminaram e quantas são ao todo (o contador do cargo:
    /// a barra de progresso da IDE sobe com o que compilou, não com o tempo).
    Progress { done: usize, total: usize },
}

/// Recebe o andamento (a IDE manda para a thread da interface).
pub type Sink<'a> = &'a mut dyn FnMut(Event);

/// Interrompe um trabalho: mata o processo em andamento e as etapas seguintes não começam.
#[derive(Default)]
pub struct Control {
    cancelled: AtomicBool,
    child: Mutex<Option<Child>>,
}

impl Control {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Ok(mut child) = self.child.lock() {
            if let Some(c) = child.as_mut() {
                let _ = c.kill();
            }
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Erro de "interrompido" se o trabalho foi cancelado.
    pub fn check(&self) -> Result<(), String> {
        if self.is_cancelled() { Err(CANCELLED.into()) } else { Ok(()) }
    }
}

/// Mensagem de erro de um trabalho interrompido.
pub const CANCELLED: &str = "interrompido";

/// Sem janela de console para cada ferramenta (a IDE é um programa de janela).
pub fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// As variáveis que o cargo põe no ambiente do programa que ele roda (`cargo run`, `cargo
/// test`, e o `test-all` imita) e que descrevem o pacote dele, não a máquina.
const PACKAGE_ENV: &[&str] = &[
    "CARGO_MANIFEST_DIR",
    "CARGO_MANIFEST_PATH",
    "CARGO_MANIFEST_LINKS",
    "CARGO_CRATE_NAME",
    "CARGO_BIN_NAME",
    "CARGO_PRIMARY_PACKAGE",
    "CARGO_TARGET_TMPDIR",
    "OUT_DIR",
];

/// Se `name` é uma variável de pacote ([`PACKAGE_ENV`] ou `CARGO_PKG_*`).
pub fn is_package_env(name: &str) -> bool {
    name.starts_with("CARGO_PKG_") || PACKAGE_ENV.contains(&name)
}

/// Tira do `command` (um cargo) as variáveis de pacote herdadas. O build script do `ring` (e
/// outros) declara `rerun-if-env-changed` para `CARGO_MANIFEST_DIR`, `CARGO_PKG_NAME`,
/// `OUT_DIR`..., e o cargo compara com o ambiente dele: um cargo aberto de dentro de um teste
/// (ou de um `aylis-tool` rodado pelo `cargo run`) via outros valores, rodava o build script de
/// novo e relinkava tudo o que depende do `ring` (o `rcgen`, o `rustls`, ...); a rodada
/// seguinte do `test-all`, sem eles, relinkava de volta (~130 alvos e ~60 s a mais, 22/11).
///
/// `AYLIS_KEEP_PACKAGE_ENV=1` deixa como era, só para medir o antes (`medicoes/`).
pub fn without_package_env(command: &mut Command) -> &mut Command {
    if std::env::var_os("AYLIS_KEEP_PACKAGE_ENV").is_some_and(|v| v == "1") {
        return command;
    }
    for (name, _) in std::env::vars_os() {
        if name.to_str().is_some_and(is_package_env) {
            command.env_remove(&name);
        }
    }
    command
}

/// Roda o comando até o fim, mandando cada linha (stdout e stderr) para `on_line`.
/// Devolve o código de saída (`None` se o processo foi morto).
pub fn run_lines(command: &mut Command, control: &Control, on_line: impl FnMut(String, bool)) -> Result<Option<i32>, String> {
    run_lines_with_input(command, control, None, on_line)
}

/// Como [`run_lines`], escrevendo `input` (uma linha) no stdin do processo logo ao iniciar.
pub fn run_lines_with_input(
    command: &mut Command,
    control: &Control,
    input: Option<&str>,
    on_line: impl FnMut(String, bool),
) -> Result<Option<i32>, String> {
    run_lines_announced(command, control, input, |_| {}, on_line)
}

/// Como [`run_lines_with_input`], avisando o número do processo (`on_spawn`) assim que ele
/// sobe (o depurador da IDE se anexa a ele).
pub fn run_lines_announced(
    command: &mut Command,
    control: &Control,
    input: Option<&str>,
    on_spawn: impl FnOnce(u32),
    mut on_line: impl FnMut(String, bool),
) -> Result<Option<i32>, String> {
    control.check()?;
    let program = command.get_program().to_string_lossy().to_string();
    quiet(command).stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().map_err(|e| format!("não consegui iniciar {program}: {e}"))?;
    on_spawn(child.id());
    if let (Some(text), Some(mut stdin)) = (input, child.stdin.take()) {
        use std::io::Write;
        let _ = writeln!(stdin, "{text}");
    }
    let (tx, rx) = mpsc::channel::<(String, bool)>();
    let readers: Vec<(Box<dyn Read + Send>, bool)> = [
        child.stdout.take().map(|s| (Box::new(s) as Box<dyn Read + Send>, false)),
        child.stderr.take().map(|s| (Box::new(s) as Box<dyn Read + Send>, true)),
    ]
    .into_iter()
    .flatten()
    .collect();
    for (reader, is_err) in readers {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(reader);
            let mut buf = Vec::new();
            // Linha a linha, aceitando texto que não é UTF-8 (ferramentas do Windows).
            while reader.read_until(b'\n', &mut buf).is_ok_and(|n| n > 0) {
                let line = String::from_utf8_lossy(&buf).trim_end_matches(['\r', '\n']).to_string();
                buf.clear();
                if tx.send((line, is_err)).is_err() {
                    break;
                }
            }
        });
    }
    drop(tx);
    *control.child.lock().map_err(|_| "controle")? = Some(child);
    if control.is_cancelled() {
        control.cancel();
    }
    for (line, is_err) in rx {
        on_line(line, is_err);
    }
    let child = control.child.lock().map_err(|_| "controle")?.take();
    let status = child.map(|mut c| c.wait()).transpose().map_err(|e| e.to_string())?;
    control.check()?;
    Ok(status.and_then(|s| s.code()))
}

/// Roda uma ferramenta: cada linha vira [`Event::Line`] do tipo `kind`. Erro se o código
/// de saída não for 0.
pub fn run_tool(command: &mut Command, control: &Control, sink: Sink, kind: LineKind) -> Result<(), String> {
    let program = Path::new(command.get_program()).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    match run_lines(command, control, |line, _| sink(Event::Line(line, kind)))? {
        Some(0) => Ok(()),
        Some(code) => Err(format!("{program} terminou com erro (código {code})")),
        None => Err(format!("{program} foi interrompido")),
    }
}

/// O que o cargo produziu.
#[derive(Clone, Debug, Default)]
pub struct Artifact {
    /// `bin`, `lib`, `cdylib`...
    pub kinds: Vec<String>,
    pub name: String,
    pub executable: Option<PathBuf>,
    pub filenames: Vec<PathBuf>,
}

/// Resultado de uma compilação.
#[derive(Clone, Debug, Default)]
pub struct CargoOutput {
    pub artifacts: Vec<Artifact>,
    pub errors: usize,
    pub warnings: usize,
}

/// Roda o cargo com `--message-format=json` em `dir`: as mensagens do compilador viram
/// [`Event::Diagnostic`] (só as do projeto: as dos crates do aylis não interessam aqui), o
/// resto vira [`Event::Line`]. `args` é o subcomando e as opções (`["build", "--release"]`).
pub fn cargo(
    program: &str,
    args: &[&str],
    dir: &Path,
    envs: &[(&str, &Path)],
    control: &Control,
    sink: Sink,
) -> Result<CargoOutput, String> {
    // `envs` pode trocar a pasta (os testes usam uma só deles).
    let target = envs.iter().find(|(k, _)| *k == "CARGO_TARGET_DIR").map_or_else(crate::shared_target_dir, |(_, v)| v.to_path_buf());
    // No máximo uma vez por hora, o que nenhum projeto usa mais sai da pasta de compilação.
    // Com o disco abaixo do mínimo das Opções, na hora, até voltar a ele.
    if let Some(r) = crate::cleanup::automatic(&target).filter(|r| r.bytes > 0 || r.low_space) {
        match crate::cleanup::low_space_notice(&target, &r) {
            Some(notice) => sink(Event::Line(format!("⚠ {notice}"), LineKind::Tool)),
            None => sink(Event::Line(format!("limpeza do target: {} unidades sem uso, {} MB", r.units, r.bytes / (1024 * 1024)), LineKind::Tool)),
        }
    }
    let mut command = Command::new(program);
    without_package_env(&mut command);
    command.args(args).args(["--message-format=json", "--color", "never"]).current_dir(dir);
    // Dependências sem informação de depuração (os .pdb delas passam de gigabytes); o
    // código do projeto continua depurável.
    command.args(["--config", &format!("profile.dev.package.\"*\".{DEPENDENCY_DEBUG}")]);
    command.env("CARGO_TARGET_DIR", &target);
    // O contador do cargo (`Building [==> ] 59/69: ...`) mesmo sem terminal: vira
    // `Event::Progress`, e a linha não vai para as mensagens.
    command.env("CARGO_TERM_PROGRESS_WHEN", "always").env("CARGO_TERM_PROGRESS_WIDTH", "200");
    for (k, v) in envs {
        command.env(k, v);
    }
    // O runtime do Visual C++ dentro do `.exe` (`publish.windows.static_crt`): no
    // `.cargo/config.toml` do projeto, para o cargo de fora compilar igual; onde o Aylis não
    // grava o arquivo (o repositório do Aylis, um arquivo do autor), na linha de comando.
    let static_crt = project_static_crt(dir);
    if !write_cargo_config(dir, &target, static_crt) && static_crt {
        command.args(["--config", &format!("target.'{STATIC_CRT_TARGET}'.{STATIC_CRT_FLAGS}")]);
    }
    let mut out = CargoOutput::default();
    let mut success = None;
    // O que esta compilação usou, para o índice da limpeza (mesmo se falhar: o que compilou
    // está no disco).
    let mut used = crate::build_index::Collector::default();
    let code = run_lines(&mut command, control, |line, _| {
        let Some(json) = line.starts_with('{').then(|| serde_json::from_str::<Value>(&line).ok()).flatten() else {
            // O contador vem entre `\r`, colado nas linhas do cargo.
            for part in line.split('\r') {
                match cargo_progress(part) {
                    Some((done, total)) => sink(Event::Progress { done, total }),
                    None if part.trim().is_empty() => {}
                    None => sink(Event::Line(part.trim_end().to_string(), LineKind::Tool)),
                }
            }
            return;
        };
        used.message(&json, &target, dir);
        match json["reason"].as_str() {
            Some("compiler-message") => {
                let manifest = json["manifest_path"].as_str().map(PathBuf::from);
                let own = manifest.as_deref().and_then(Path::parent).is_some_and(|m| same_dir(m, dir));
                if let Some(d) = diagnostic(&json["message"], dir) {
                    match d.level {
                        Level::Error => out.errors += 1,
                        Level::Warning => out.warnings += 1,
                        Level::Note => {}
                    }
                    if own || d.level == Level::Error {
                        sink(Event::Diagnostic(d));
                    }
                }
            }
            Some("compiler-artifact") => {
                let strings = |v: &Value| -> Vec<String> {
                    v.as_array().map(|a| a.iter().filter_map(|s| s.as_str().map(str::to_string)).collect()).unwrap_or_default()
                };
                out.artifacts.push(Artifact {
                    kinds: strings(&json["target"]["kind"]),
                    name: json["target"]["name"].as_str().unwrap_or_default().to_string(),
                    executable: json["executable"].as_str().map(PathBuf::from),
                    filenames: strings(&json["filenames"]).into_iter().map(PathBuf::from).collect(),
                });
            }
            Some("build-finished") => success = json["success"].as_bool(),
            _ => {}
        }
    });
    used.finish(&target, dir);
    let code = code?;
    if code == Some(0) && success != Some(false) {
        Ok(out)
    } else if out.errors > 0 {
        Err(format!("a compilação falhou: {} erro(s)", out.errors))
    } else {
        Err(format!("{program} falhou (código {})", code.map_or("?".into(), |c| c.to_string())))
    }
}

/// O contador do cargo numa linha (`    Building [=====>   ] 59/69: serde, syn`): (prontas, total).
pub fn cargo_progress(line: &str) -> Option<(usize, usize)> {
    let rest = line.trim_start().strip_prefix("Building [")?;
    let (_, counts) = rest.split_once(']')?;
    let counts = counts.trim_start();
    let counts = counts.split(':').next()?.trim();
    let (done, total) = counts.split_once('/')?;
    let (done, total) = (done.trim().parse().ok()?, total.trim().parse().ok()?);
    (total > 0 && done <= total).then_some((done, total))
}

#[cfg(test)]
mod progress_tests {
    use super::cargo_progress;

    #[test]
    fn the_cargo_counter_is_read() {
        assert_eq!(cargo_progress("    Building [=====>      ] 59/69: memchr, serde_core"), Some((59, 69)));
        assert_eq!(cargo_progress("    Building [            ] 0/412"), Some((0, 412)));
        assert_eq!(cargo_progress("   Compiling aylis v0.16.1"), None);
        assert_eq!(cargo_progress("    Building [==] x/69"), None);
        assert_eq!(cargo_progress(""), None);
    }

    /// O cargo aberto pelo Aylis não herda as variáveis do pacote que o rodou (o `cargo test`
    /// e o `test-all` põem `CARGO_MANIFEST_DIR` e `CARGO_PKG_NAME` neste teste); as da máquina
    /// (`CARGO_HOME`, `CARGO_TARGET_DIR`) ficam.
    #[test]
    fn the_cargo_does_not_inherit_the_package_variables() {
        use super::{is_package_env, without_package_env};
        if std::env::var_os("AYLIS_KEEP_PACKAGE_ENV").is_some() {
            return; // a medição do antes
        }
        assert!(is_package_env("CARGO_MANIFEST_DIR") && is_package_env("CARGO_PKG_NAME") && is_package_env("CARGO_PKG_VERSION_MAJOR") && is_package_env("OUT_DIR"));
        assert!(!is_package_env("CARGO_HOME") && !is_package_env("CARGO_TARGET_DIR") && !is_package_env("CARGO") && !is_package_env("PATH"));
        let mut command = std::process::Command::new("cargo");
        without_package_env(&mut command);
        let removed: Vec<String> = command.get_envs().filter(|(_, v)| v.is_none()).map(|(k, _)| k.to_string_lossy().to_string()).collect();
        for name in ["CARGO_MANIFEST_DIR", "CARGO_PKG_NAME"] {
            if std::env::var_os(name).is_some() {
                assert!(removed.iter().any(|r| r == name), "{name} ficou: {removed:?}");
            }
        }
        assert!(removed.iter().all(|r| is_package_env(r)), "{removed:?}");
    }
}

/// A primeira linha do `.cargo/config.toml` que o aylis grava (o que não começa com ela é do
/// autor e fica como está).
const CARGO_CONFIG_MARK: &str = "# Gravado pelo aylis";

/// A depuração das dependências nas compilações do Aylis, no `--config` e nos `config.toml`
/// (o do projeto e o global, `crate::cargo_config`): sem ela, o `target/` cai à metade.
pub const DEPENDENCY_DEBUG: &str = "debug = false";

/// Grava em `<projeto>/.cargo/config.toml` a pasta de compilação compartilhada: o cargo de
/// fora do aylis (no terminal, o servidor de linguagem do editor) usa a mesma pasta, em vez de
/// compilar o aylis inteiro de novo num `target/` do projeto. Fica de fora o que está dentro do
/// repositório do aylis (os exemplos de lá cuidam disso no próprio repositório). Com
/// `static_crt`, também as flags do runtime do Visual C++ dentro do `.exe`: só neste arquivo,
/// do projeto (o `config.toml` global vale para todos os projetos da máquina). Devolve se o
/// arquivo é do Aylis e ficou gravado; senão, quem chama passa as flags na linha de comando.
pub fn write_cargo_config(dir: &Path, target: &Path, static_crt: bool) -> bool {
    if !dir.join("Cargo.toml").is_file() {
        return false;
    }
    let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    if canon(dir).starts_with(canon(&crate::aylis_root())) {
        return false;
    }
    let file = dir.join(".cargo").join("config.toml");
    let current = std::fs::read_to_string(&file).ok();
    if current.as_deref().is_some_and(|c| !c.starts_with(CARGO_CONFIG_MARK)) {
        return false;
    }
    let crt = if static_crt { format!("\n# O runtime do Visual C++ dentro do .exe (Projeto → Windows).\n[target.'{STATIC_CRT_TARGET}']\n{STATIC_CRT_FLAGS}\n") } else { String::new() };
    // Uma string literal do TOML (entre aspas simples): as barras invertidas valem como estão.
    // O perfil é o mesmo do `cargo` acima: com outro, o cargo de fora compilaria as
    // dependências de novo e a pasta guardaria as duas cópias.
    let text = format!(
        "{CARGO_CONFIG_MARK}: o cargo fora do aylis (terminal, editor) compila na mesma pasta\n# e do mesmo jeito que a IDE (Opções → Rust e Python). Pode apagar: o aylis grava de novo.\n[build]\ntarget-dir = '{}'\n\n[profile.dev.package.\"*\"]\n{DEPENDENCY_DEBUG}\n{crt}",
        target.display()
    );
    let written = current.as_deref() == Some(text.as_str()) || std::fs::create_dir_all(file.parent().unwrap()).and_then(|_| std::fs::write(&file, &text)).is_ok();
    // A pasta de compilação é desta máquina (o caminho tem o nome do usuário): o arquivo não vai
    // para o git do projeto. O `.gitignore` ao lado dele vale em qualquer repositório.
    let ignore = dir.join(".cargo").join(".gitignore");
    if !ignore.exists() {
        let _ = std::fs::write(&ignore, format!("{CARGO_CONFIG_MARK}: o config.toml é desta máquina.\nconfig.toml\n.gitignore\n"));
    }
    written
}

/// Os alvos do `+crt-static` (`publish.windows.static_crt`): o Windows com o MSVC, em qualquer
/// arquitetura.
pub const STATIC_CRT_TARGET: &str = "cfg(all(windows, target_env = \"msvc\"))";

/// As flags do runtime do Visual C++ dentro do `.exe`.
pub const STATIC_CRT_FLAGS: &str = "rustflags = [\"-C\", \"target-feature=+crt-static\"]";

/// Se o projeto de `dir` pede o runtime do Visual C++ dentro do `.exe`
/// (`publish.windows.static_crt`). `dir` é a pasta do código (`<projeto>/rust`), a do projeto
/// ou a do app casca (`<projeto>/.aylis/shell`).
pub fn project_static_crt(dir: &Path) -> bool {
    let Some(project) = dir.ancestors().take(3).find_map(aylis_build::find_project) else { return false };
    let Some(value) = std::fs::read_to_string(project).ok().and_then(|t| serde_json::from_str::<Value>(t.trim_start_matches('\u{feff}')).ok()) else { return false };
    value["publish"]["windows"]["static_crt"] == Value::Bool(true)
}

fn same_dir(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Uma mensagem do compilador (o objeto `message` do JSON do cargo), com os caminhos
/// relativos a `dir`.
pub fn diagnostic(message: &Value, dir: &Path) -> Option<Diagnostic> {
    let level = match message["level"].as_str()? {
        "error" | "error: internal compiler error" => Level::Error,
        "warning" => Level::Warning,
        "note" | "help" => Level::Note,
        _ => return None,
    };
    let text = message["message"].as_str()?.to_string();
    // "aborting due to N previous errors" e "N warnings emitted": resumos, não mensagens.
    if message["spans"].as_array().is_some_and(Vec::is_empty) && (text.starts_with("aborting due to") || text.contains("warning emitted") || text.contains("warnings emitted")) {
        return None;
    }
    let location = message["spans"].as_array().and_then(|spans| {
        let span = spans.iter().find(|s| s["is_primary"].as_bool() == Some(true)).or(spans.first())?;
        let file = PathBuf::from(span["file_name"].as_str()?);
        let file = if file.is_absolute() { file } else { dir.join(file) };
        Some(Location {
            file,
            line: span["line_start"].as_u64().unwrap_or(1) as u32,
            column: span["column_start"].as_u64().unwrap_or(1) as u32,
        })
    });
    Some(Diagnostic {
        level,
        message: text,
        code: message["code"]["code"].as_str().map(str::to_string),
        location,
        rendered: message["rendered"].as_str().unwrap_or_default().trim_end().to_string(),
    })
}

/// Faz o processo `child` morrer junto com este (o da IDE): no Windows, ele entra num Job
/// Object com "matar ao fechar", que o sistema fecha quando este processo termina, de
/// qualquer jeito (fechou, caiu, foi morto). Para os servidores que a IDE inicia (de
/// linguagem, de depuração): um teste ou a IDE fechando no meio da partida deixava o
/// `rust-analyzer` órfão, gastando CPU e memória. Nos outros sistemas não faz nada (lá o
/// servidor sai sozinho quando a entrada dele fecha).
pub fn kill_with_parent(child: &Child) {
    #[cfg(windows)]
    win_job::assign(child);
    #[cfg(not(windows))]
    let _ = child;
}

/// Faz os processos que este inicia (o cargo de uma compilação) morrerem junto com ele: o
/// `aylis-tool build` que a IDE interrompe não deixa o cargo compilando sozinho. No Windows,
/// este processo entra num Job Object com "matar ao fechar" (os filhos herdam o Job); nos outros
/// sistemas não faz nada.
pub fn children_die_with_me() {
    #[cfg(windows)]
    win_job::assign_current();
}

#[cfg(windows)]
mod win_job {
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::sync::OnceLock;

    type Handle = *mut core::ffi::c_void;

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimits {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimits {
        basic: BasicLimits,
        io: [u64; 6],
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *mut core::ffi::c_void, name: *const u16) -> Handle;
        fn SetInformationJobObject(job: Handle, class: i32, info: *const core::ffi::c_void, length: u32) -> i32;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn GetCurrentProcess() -> isize;
    }

    /// O Job do processo (criado na primeira vez; nunca fechado: o sistema fecha ao sair).
    fn job() -> Option<usize> {
        static JOB: OnceLock<Option<usize>> = OnceLock::new();
        *JOB.get_or_init(|| unsafe {
            let job = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let mut limits = ExtendedLimits::default();
            limits.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let ok = SetInformationJobObject(job, JOB_OBJECT_EXTENDED_LIMIT_INFORMATION, &limits as *const _ as *const _, std::mem::size_of::<ExtendedLimits>() as u32);
            (ok != 0).then_some(job as usize)
        })
    }

    /// Este processo no Job: quando ele termina (ou é morto), o sistema fecha o Job e mata os
    /// filhos que ficaram.
    pub fn assign_current() {
        if let Some(job) = job() {
            // SAFETY: `job` é um handle válido (criado acima e nunca fechado) e
            // `GetCurrentProcess` devolve o pseudo-handle deste processo, sempre válido.
            unsafe {
                AssignProcessToJobObject(job as Handle, GetCurrentProcess() as Handle);
            }
        }
    }

    pub fn assign(child: &Child) {
        if let Some(job) = job() {
            unsafe {
                AssignProcessToJobObject(job as Handle, child.as_raw_handle() as Handle);
            }
        }
    }
}
