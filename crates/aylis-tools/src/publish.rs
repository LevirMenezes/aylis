//! Publicar: o aplicativo final de cada plataforma, em `<projeto>/dist/<plataforma>/`.
//!
//! | Plataforma | Rust | Outras linguagens |
//! |---|---|---|
//! | Windows/Linux/macOS | um executável só (forms e assets embutidos; ícone e dados de versão no .exe; no Windows, assinado se houver certificado, veja `codesign`) | uma pasta com dois programas: a tela (`<App>.exe`, com o projeto embutido) e o backend em `backend/` |
//! | Android | APK assinado (arm64 + x86_64) | — |
//! | Navegador | pasta com `index.html` e o `.wasm` (sirva com qualquer servidor) | — |
//! | iOS | num Mac: `.app` para o simulador, ou (`ios_device`) o `.app` e o `.ipa` do iPhone, assinados com o certificado e o perfil da máquina (veja `ios_device`) | — |

use std::path::{Path, PathBuf};
use std::process::Command;

use aylis_core::Color;
use aylis_project::{Language, Project};

use crate::env::{self, exe};
use crate::process::{Control, Event, LineKind, Sink, cargo, run_tool};
use crate::{Target, copy_dir, file_name};

// Os instaladores `.exe` do Windows (NSIS e Inno Setup); o `.msi` fica aqui.
#[path = "win_installer.rs"]
pub mod win_installer;

/// Opções de uma publicação.
#[derive(Clone, Debug)]
pub struct Options {
    pub target: Target,
    /// Pasta de saída. `None` = `<projeto>/dist/<plataforma>`.
    pub out_dir: Option<PathBuf>,
    /// Compilação de desenvolvimento (mais rápida, sem otimizações): usada pelo Executar.
    pub debug: bool,
    /// Android: arquiteturas (`arm64-v8a`, `x86_64`). Vazio = todas.
    pub abis: Vec<String>,
    /// O `aylis-host` (projetos Python no desktop).
    pub aylis_host: Option<PathBuf>,
    /// Features a mais do projeto (o Executar liga `inspect`: o canal com a IDE).
    pub features: Vec<String>,
    /// Android: AAB (o pacote da Play Store) em vez de APK.
    pub android_bundle: bool,
    /// Windows: também o instalador, do tipo do projeto (`publish.windows.installer`: o `.msi`,
    /// o NSIS ou o Inno Setup).
    pub installer: bool,
    /// Android: a chave do desenvolvedor (com as senhas). `None`: a de depuração.
    pub signing: Option<Signing>,
    /// O crate compilado no lugar do projeto (o app casca dos projetos em outras
    /// linguagens, no celular e no navegador).
    pub crate_dir: Option<PathBuf>,
    /// Windows: não assinar nesta publicação, mesmo com certificado na máquina
    /// ([`crate::codesign`]).
    pub unsigned: bool,
    /// iOS: para o iPhone (ARM64, assinado com o certificado e o perfil da máquina, e o
    /// `.ipa`) em vez do simulador ([`crate::ios_device`]). Com `unsigned`, o `.ipa` sem a
    /// assinatura da Apple (para o Sideloadly assinar com o Apple ID de quem instala).
    pub ios_device: bool,
    /// iOS: o UDID do aparelho em que o app vai rodar (o perfil tem de listá-lo).
    pub ios_udid: Option<String>,
}

impl Options {
    pub fn new(target: Target) -> Self {
        Self {
            target,
            out_dir: None,
            debug: false,
            abis: Vec::new(),
            aylis_host: None,
            features: Vec::new(),
            android_bundle: false,
            installer: false,
            signing: None,
            crate_dir: None,
            unsigned: false,
            ios_device: false,
            ios_udid: None,
        }
    }
}

/// A chave de assinatura do Android e as senhas (só em memória).
#[derive(Clone, Debug)]
pub struct Signing {
    pub keystore: PathBuf,
    pub alias: String,
    pub store_password: String,
    pub key_password: String,
}

impl Signing {
    /// A chave do projeto com as senhas das variáveis `AYLIS_KEYSTORE_PASSWORD` e
    /// `AYLIS_KEY_PASSWORD` (sem a segunda, vale a primeira). `None` se o projeto não tem
    /// chave ou falta a senha.
    pub fn from_env(project: &Project) -> Option<Signing> {
        if project.publish.keystore.is_empty() {
            return None;
        }
        let store_password = std::env::var("AYLIS_KEYSTORE_PASSWORD").ok()?;
        let key_password = std::env::var("AYLIS_KEY_PASSWORD").unwrap_or_else(|_| store_password.clone());
        Some(Signing { keystore: project.file(&project.publish.keystore), alias: project.publish.key_alias.clone(), store_password, key_password })
    }
}

/// Cria uma chave de assinatura (como o "Generate Signed Bundle" do Android Studio): RSA
/// 2048, válida por 25 anos. `name` vai no certificado (`CN`).
pub fn create_keystore(path: &Path, alias: &str, password: &str, name: &str, control: &Control, sink: Sink) -> Result<(), String> {
    let java = env::java_bin().ok_or("Java (JDK 17+) não encontrado")?;
    if path.exists() {
        return Err(format!("{} já existe", path.display()));
    }
    if password.chars().count() < 6 {
        return Err("a senha precisa ter pelo menos 6 caracteres".into());
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let dname = format!("CN={}", name.replace(',', " "));
    run_tool(
        Command::new(java.join(exe("keytool")))
            .args(["-genkeypair", "-keystore"])
            .arg(path)
            .args(["-storetype", "PKCS12", "-alias", alias, "-keyalg", "RSA", "-keysize", "2048", "-validity", "9125", "-dname", &dname])
            .args(["-storepass", password, "-keypass", password]),
        control,
        sink,
        LineKind::Tool,
    )
}

/// O bundletool do Google (monta o AAB): o escolhido nas Opções da IDE ou na pasta de
/// ferramentas do aylis.
pub fn bundletool() -> Option<PathBuf> {
    crate::settings::tool("bundletool")
        .or_else(|| crate::toolpacks::installed_dir("bundletool").map(|d| d.join("bundletool.jar")).filter(|p| p.is_file()))
        .or_else(|| crate::dap::tools_dir().map(|d| d.join("bundletool.jar")))
        .filter(|p| p.is_file())
}

/// O WiX (monta o .msi): o escolhido nas Opções da IDE, o pacote `wix` (o `wix.dll`, que roda
/// pelo `dotnet`), a pasta de ferramentas do aylis ou o PATH.
pub fn wix() -> Option<PathBuf> {
    crate::settings::tool("wix")
        .or_else(|| crate::toolpacks::installed_dir("wix").map(|d| d.join("wix.dll")))
        .filter(|p| p.is_file())
        .or_else(|| crate::dap::tools_dir().map(|d| d.join("wix").join(exe("wix"))).filter(|p| p.is_file()))
        .or_else(|| crate::hostlang::which("wix"))
}

/// O comando do WiX: o `.dll` do pacote roda pelo `dotnet` (é uma ferramenta do .NET sem
/// executável próprio); o `.exe`, direto.
fn wix_command(wix: &Path) -> Result<Command, String> {
    if wix.extension().is_some_and(|e| e.eq_ignore_ascii_case("dll")) {
        let dotnet = crate::hostlang::which("dotnet").ok_or("o WiX do pacote precisa do .NET (o pacote dotnet ou o instalado)")?;
        let mut c = Command::new(dotnet);
        c.arg(wix);
        return Ok(c);
    }
    Ok(Command::new(wix))
}

/// O que foi gerado.
#[derive(Clone, Debug)]
pub struct Published {
    /// O arquivo principal (o .exe, o .apk, o index.html, o .app).
    pub main: PathBuf,
    /// A pasta com tudo.
    pub dir: PathBuf,
}

/// Publica o projeto. Demora (compila em modo otimizado): rode numa thread de trabalho.
pub fn publish(project: &Project, options: &Options, control: &Control, sink: Sink) -> Result<Published, String> {
    // A versão gravada (a do projeto ou a da última tag do git) resolvida uma vez, para todas as
    // plataformas saírem com a mesma; sem git ou sem tag, a publicação para aqui. O código é
    // gerado do projeto como está (a versão da tag não vai para o `Cargo.toml`).
    let source = project;
    let resolved = project.with_published_version()?;
    let project = &resolved;
    let out = options.out_dir.clone().unwrap_or_else(|| project.dir().join("dist").join(options.target.id()));
    // O `.ico` do Windows com todos os tamanhos (o build põe no .exe) sai antes de compilar.
    if !project.publish.icon.is_empty() {
        let icon = crate::icons::Icon::open(&project.file(&project.publish.icon))?;
        for w in icon.warnings() {
            sink(Event::Line(format!("ícone: {w}"), LineKind::Tool));
        }
        crate::icons::windows(&icon, &project.dir().join(aylis_build::APP_ICON))?;
    }
    // Outras linguagens no celular e no navegador: o app casca liga a tela ao servidor.
    let mut shell_options;
    let options = if project.language.uses_host() && matches!(options.target, Target::Android | Target::Web) {
        if project.publish.backend_url.is_empty() {
            return Err(format!(
                "projetos em {} rodam o código num servidor no celular e no navegador: informe o endereço dele (Publicar → Servidor, wss://...) \
                 e rode lá: aylis-host --bridge 0.0.0.0:9443 --project {} -- <o comando do backend>",
                project.language.name(),
                project.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
            ));
        }
        aylis_project::codegen::generate(source)?;
        shell_options = options.clone();
        shell_options.crate_dir = Some(aylis_project::codegen::remote_shell(source, &project.publish.backend_url)?);
        &shell_options
    } else if !matches!(options.target, Target::Desktop | Target::Linux) && project.language.uses_host() {
        return Err(format!("projetos em {} não publicam para {} (troque a linguagem para Rust)", project.language.name(), options.target.name()));
    } else {
        options
    };
    if project.language == Language::Rust {
        aylis_project::codegen::generate(source)?;
        if !project.code_dir().join("src/lib.rs").is_file() {
            return Err("o projeto não tem src/lib.rs (foi criado por uma versão antiga da IDE e o main.rs foi editado): \
                        mova o código para src/lib.rs com uma função app(), como num projeto novo"
                .into());
        }
    }
    let _ = std::fs::remove_dir_all(&out);
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    match (options.target, project.language) {
        (Target::Desktop, Language::Rust) => desktop_rust(project, options, &out, control, sink),
        (Target::Desktop, _) => desktop_shell(project, options, &out, control, sink),
        (Target::Android, _) => android(project, options, &out, control, sink),
        (Target::Web, _) => web(project, options, &out, control, sink),
        (Target::Ios, _) => ios(project, options, &out, control, sink),
        (Target::Linux, _) => linux_wsl(project, options, &out, control, sink),
        // Os projetos em Rust (as outras linguagens pararam acima).
        (Target::WindowsArm64, _) => windows_arm64(project, options, &out, control, sink),
    }
}

/// Windows ARM64: o mesmo desktop em Rust, compilado para `aarch64-pc-windows-msvc` (de um x64,
/// de forma cruzada, pelo C++ para ARM64 do Visual Studio), com o runtime do Visual C++ de ARM64
/// e o instalador para ARM64.
fn windows_arm64(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    if !cfg!(windows) {
        return Err("o Windows ARM64 publica a partir de um Windows".into());
    }
    if project.publish.windows.webview2_runtime() == aylis_project::WebView2Runtime::Fixed {
        return Err("o runtime de versão fixa do WebView2 do Aylis é o de x64: para o Windows ARM64, use o do Windows (Projeto → Windows → WebView2)".into());
    }
    if !crate::env::rust_has_target(crate::WINDOWS_ARM64_TRIPLE) {
        return Err(format!("falta o alvo do Rust {0} (rustup target add {0}; Ferramentas → Verificar ambiente → Windows ARM64)", crate::WINDOWS_ARM64_TRIPLE));
    }
    desktop_rust(project, options, out, control, sink)
}

/// Linux pelo WSL: o executável otimizado e, com `installer`, o pacote `.deb`.
fn linux_wsl(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    let distro = crate::wsl::distro().ok_or("nenhuma distribuição Linux no WSL (Ferramentas → Verificar ambiente instala o Ubuntu)")?;
    let app_file = file_name(project.app_name());
    // O Rust compila no WSL, na pasta-espelho (o `Cargo.toml` do projeto tem os caminhos do
    // Windows); as outras linguagens, e os pacotes que só o Linux monta (o `.rpm`, o AppImage e
    // o Flatpak), pelo publicar do Linux (o `aylis-tool` de Linux no WSL), com a tela, o
    // backend e o pacote iguais aos do Linux. A distribuição é a `Ubuntu-22.04`, que tem a
    // glibc mínima (`crate::glibc`): ligado na 2.43 do Ubuntu 26.04, o app não abria no Mint 22
    // (22/11).
    let linux_only = options.installer && project.publish.linux.kind() != aylis_project::LinuxInstaller::Deb;
    if project.language != Language::Rust || linux_only {
        let script = crate::wsl::publish_with_tool_script(project, out, options.installer);
        match crate::wsl::run(&distro, &script, control, sink, false)? {
            Some(0) | None => {}
            Some(3) => return Err("o Rust não está instalado no Linux do WSL (Ferramentas → Verificar ambiente instala)".into()),
            Some(c) => return Err(format!("a publicação no WSL terminou com código {c} (veja as mensagens)")),
        }
        let deb = std::fs::read_dir(out).ok().and_then(|d| d.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| ["deb", "rpm", "AppImage", "flatpak"].iter().any(|k| x.eq_ignore_ascii_case(k)))));
        let app = out.join(&app_file);
        return Ok(Published { main: deb.unwrap_or_else(|| app.join(&app_file)), dir: app });
    }
    let script = crate::wsl::publish_script(project, out, &app_file);
    match crate::wsl::run(&distro, &script, control, sink, false)? {
        Some(0) | None => {}
        Some(3) => return Err("o Rust não está instalado no Linux do WSL (Ferramentas → Verificar ambiente instala)".into()),
        Some(c) => return Err(format!("a compilação no WSL terminou com código {c} (veja as mensagens)")),
    }
    if project.kind == aylis_project::ProjectKind::Library {
        let lib = out.join(crate::wsl::linux_library_file(project));
        sink(Event::Line(format!("{} ({})", lib.display(), size(&lib)), LineKind::Tool));
        check_glibc(&lib, sink);
        return Ok(Published { main: lib, dir: out.to_path_buf() });
    }
    let exe = out.join(&app_file);
    sink(Event::Line(format!("{} ({})", exe.display(), size(&exe)), LineKind::Tool));
    check_glibc(&exe, sink);
    if project.kind == aylis_project::ProjectKind::Service {
        // A unidade do systemd ao lado (com o caminho do executável no Linux; o `--install` grava
        // a dele com o caminho da hora). Sem pacote: o serviço se registra pelo `--install`.
        let name = project.service_name();
        if !aylis_project::valid_service_name(&name) {
            return Err(format!("'{name}' não serve como nome de serviço (Projeto → Opções: letras, números, '-', '_' e '.')"));
        }
        let unit = out.join(format!("{name}.service"));
        let exe_linux = crate::wsl::to_linux(&exe);
        std::fs::write(&unit, aylis_project::service::systemd_unit(project, &exe_linux)).map_err(|e| format!("{}: {e}", unit.display()))?;
        sink(Event::Line(format!("Serviço '{name}': no Linux, registre com \"sudo ./{app_file} --install\" e tire com --uninstall ({} ao lado).", unit.display()), LineKind::Tool));
        return Ok(Published { main: exe, dir: out.to_path_buf() });
    }
    if options.installer {
        // O mesmo `.deb` do Linux, montado aqui (o executável veio do WSL).
        let deb = linux_package(project, &[(app_file.clone(), exe)], &app_file, out, sink)?;
        return Ok(Published { main: deb, dir: out.to_path_buf() });
    }
    Ok(Published { main: exe, dir: out.to_path_buf() })
}

fn profile(options: &Options) -> &'static str {
    if options.debug { "debug" } else { "release" }
}

/// Depois de compilar para o Linux: o que o executável pede à glibc (`crate::glibc`, a mínima
/// decidida em 22/11). Passar dela é um aviso: o app abre nesta máquina, mas não nas
/// distribuições mais antigas (os da 0.9.1, ligados no Ubuntu 26.04, no Mint 22).
fn check_glibc(exe: &Path, sink: Sink) {
    match crate::glibc::check_file(exe) {
        Ok(req) => {
            let asked = req.glibc.map(|v| v.iter().map(u32::to_string).collect::<Vec<_>>().join(".")).unwrap_or_else(|| "nenhuma".into());
            sink(Event::Line(format!("glibc pedida: {asked} (abre na {} ou mais nova)", crate::glibc::minimum_text()), LineKind::Tool));
        }
        Err(e) => sink(Event::Line(format!("⚠ {e}"), LineKind::Tool)),
    }
}

// ---------------------------------------------------------------------------
// Desktop

fn desktop_rust(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    static_crt_renderer(project)?;
    sink(Event::Step(format!("Compilando {} ({})…", project.name, if options.debug { "desenvolvimento" } else { "otimizado" })));
    // O binário do projeto (`output.bin`, ou o `[[bin]]`; I08 do Tabernáculo).
    let package = project.bin_name();
    let library = project.kind == aylis_project::ProjectKind::Library;
    let mut args = if library { vec!["build", "--lib"] } else { vec!["build", "--bin", package.as_str()] };
    if !options.debug {
        args.push("--release");
    }
    // Outro alvo (o Windows ARM64): o executável e o que vai ao lado dele são dessa arquitetura.
    let triple = options.target.rust_triple();
    if let Some(triple) = triple {
        args.extend(["--target", triple]);
    }
    let built = cargo("cargo", &args, &project.code_dir(), &[], control, sink)?;
    if library {
        return publish_library(project, &built, out, sink);
    }
    let exe_path = built
        .artifacts
        .iter()
        .filter(|a| a.kinds.iter().any(|k| k == "bin"))
        .find_map(|a| a.executable.clone())
        .ok_or("o cargo não informou o executável")?;
    let name = format!("{}{}", file_name(project.app_name()), std::env::consts::EXE_SUFFIX);
    let dest = out.join(&name);
    std::fs::copy(&exe_path, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    sink(Event::Line(format!("{} ({})", dest.display(), size(&dest)), LineKind::Tool));
    if cfg!(target_os = "linux") {
        check_glibc(&dest, sink);
    }
    let mut extra = if triple.is_none() {
        ray_tracing_dlls(project, out, sink)?
    } else {
        if cfg!(windows) && uses_ray_tracing(project) {
            sink(Event::Line("Traçado de raios: o compilador DXC desta máquina é o de x64; o app para Windows ARM64 desenha o 3D sem raios.".into(), LineKind::Tool));
        }
        Vec::new()
    };
    // Os arquivos que o projeto pede ao lado do executável (DLLs de terceiros).
    if cfg!(windows) {
        extra.extend(match triple {
            Some(_) => visual_cpp_runtime_for(project, out, "arm64", sink)?,
            None => visual_cpp_runtime(project, out, sink)?,
        });
        extra.extend(webview2_fixed_runtime(project, out, control, sink)?);
        extra.extend(win_installer::copy_extra_files(project, out, sink)?);
    }
    // O serviço: o que o registra no sistema (o executável faz com `--install`; a unidade e o
    // `.plist` vão ao lado dele para quem registra à mão).
    if project.kind == aylis_project::ProjectKind::Service {
        extra.extend(service_files(project, &dest, out, sink)?);
    }
    // A assinatura (Authenticode) com o certificado da máquina: o `.exe` antes de entrar no
    // instalador, e o instalador depois. Sem certificado, um aviso só; o Executar não assina.
    let signing = if cfg!(windows) && !options.debug {
        crate::codesign::plan(options.unsigned || project.publish.windows.skip_signing, crate::codesign::Config::from_settings())
    } else {
        crate::codesign::Plan::Skip
    };
    crate::codesign::apply(&signing, std::slice::from_ref(&dest), true, control, sink)?;
    // O manifesto do `Updater` (depois da assinatura: o SHA-256 é o do `.exe` que vai subir).
    // Com os arquivos ao lado do `.exe` (as DLLs), o manifesto leva todos (`files`).
    let updater = cfg!(windows) && aylis_build::used_classes(&project.dir().join("forms")).iter().any(|c| c == "Updater");
    if updater {
        let manifest = write_update_manifest(project, &dest, &extra, None)?;
        sink(Event::Line(format!("{} (suba junto com o executável)", manifest.display()), LineKind::Tool));
    }
    // Console: a pasta com o executável (o instalador e o atalho no menu são de quem tem janela).
    // O serviço tem instalador no Windows (registra o serviço) e se registra pelo `--install` nos
    // outros sistemas.
    let no_installer = project.kind == aylis_project::ProjectKind::Console || (project.kind == aylis_project::ProjectKind::Service && !cfg!(windows));
    if no_installer {
        if options.installer {
            sink(Event::Line(format!("Sem instalador para um projeto de {}: a pasta publicada é o programa.", project.kind.title().to_lowercase()), LineKind::Tool));
        }
        return Ok(Published { main: dest, dir: out.to_path_buf() });
    }
    if options.installer && cfg!(windows) {
        // O tipo de instalador do projeto (`publish.windows.installer`): o `.msi` é o padrão.
        let (main, kind) = match project.publish.windows.kind() {
            aylis_project::WindowsInstaller::Msi => (windows_installer(project, &dest, &extra, out, control, sink)?, "msi"),
            aylis_project::WindowsInstaller::Nsis => (win_installer::nsis(project, &dest, &extra, out, control, sink)?, "nsis"),
            aylis_project::WindowsInstaller::Inno => (win_installer::inno(project, &dest, &extra, out, control, sink)?, "inno"),
        };
        crate::codesign::apply(&signing, std::slice::from_ref(&main), false, control, sink)?;
        // O `Updater` roda o instalador em silêncio (o `.msi` instala para todos: o UAC).
        if updater {
            write_update_manifest(project, &dest, &extra, Some((&main, kind, kind == "msi")))?;
        }
        return Ok(Published { main, dir: out.to_path_buf() });
    }
    // No Linux, o pacote de `publish.linux.installer` (o `.deb` por padrão), com o executável e
    // os arquivos que o projeto pede.
    if options.installer && cfg!(target_os = "linux") {
        let mut files = vec![(name.clone(), dest.clone())];
        files.extend(extra.iter().filter_map(|p| Some((p.file_name()?.to_string_lossy().to_string(), p.clone()))));
        let package = linux_package(project, &files, &name, out, sink)?;
        return Ok(Published { main: package, dir: out.to_path_buf() });
    }
    linux_menu_shortcut(project, &dest, sink);
    Ok(Published { main: dest, dir: out.to_path_buf() })
}

/// A biblioteca publicada (`kind: library`): o `cdylib` (a DLL, `.so` ou `.dylib`) na pasta, com
/// o nome que o cargo deu (o que o hospedeiro carrega).
fn publish_library(project: &Project, built: &crate::process::CargoOutput, out: &Path, sink: Sink) -> Result<Published, String> {
    let file = built
        .artifacts
        .iter()
        .filter(|a| a.kinds.iter().any(|k| k == "cdylib"))
        .flat_map(|a| a.filenames.iter())
        .find(|f| f.extension().is_some_and(|x| x == std::env::consts::DLL_EXTENSION))
        .ok_or("o cargo não informou a biblioteca (o crate-type \"cdylib\" do Cargo.toml)")?;
    let dest = out.join(file.file_name().ok_or("biblioteca sem nome")?);
    std::fs::copy(file, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    sink(Event::Line(format!("{} ({})", dest.display(), size(&dest)), LineKind::Tool));
    if cfg!(windows) {
        visual_cpp_runtime(project, out, sink)?;
    }
    sink(Event::Line(format!("Funções exportadas: as `extern \"C\"` do src/lib.rs (a do esqueleto: {}).", aylis_project::LIBRARY_ENTRY), LineKind::Tool));
    Ok(Published { main: dest, dir: out.to_path_buf() })
}

/// Ao lado do executável de um serviço: a unidade do systemd (Linux) e o `.plist` do launchd
/// (macOS). O `--install` grava os dele com o caminho do executável na hora; estes levam o da
/// pasta publicada, para editar se o programa for para outro lugar.
fn service_files(project: &Project, exe: &Path, out: &Path, sink: Sink) -> Result<Vec<PathBuf>, String> {
    let name = project.service_name();
    if !aylis_project::valid_service_name(&name) {
        return Err(format!("'{name}' não serve como nome de serviço (Projeto → Opções: letras, números, '-', '_' e '.')"));
    }
    let mut files = Vec::new();
    let exe_text = exe.display().to_string();
    if cfg!(target_os = "linux") {
        let unit = out.join(format!("{name}.service"));
        std::fs::write(&unit, aylis_project::service::systemd_unit(project, &exe_text)).map_err(|e| format!("{}: {e}", unit.display()))?;
        files.push(unit);
    }
    if cfg!(target_os = "macos") {
        let plist = out.join(format!("{name}.plist"));
        std::fs::write(&plist, aylis_project::service::launchd_plist(project, &exe_text)).map_err(|e| format!("{}: {e}", plist.display()))?;
        files.push(plist);
    }
    let exe_name = exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    sink(Event::Line(
        format!("Serviço '{name}': registre com \"{exe_name} --install\" (como administrador; no Linux e no macOS, sudo) e tire com --uninstall."),
        LineKind::Tool,
    ));
    Ok(files)
}

/// Um GUID estável derivado do texto (o UpgradeCode: o mesmo em todas as versões, para o
/// Windows trocar a versão antiga pela nova).
fn stable_guid(text: &str) -> String {
    // FNV-1a de 128 bits feito com duas metades de 64.
    let hash = |seed: u64| text.bytes().fold(seed, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    let (a, b) = (hash(0xcbf29ce484222325), hash(0x84222325cbf29ce4));
    let hex = format!("{a:016X}{b:016X}");
    format!("{}-{}-4{}-8{}-{}", &hex[0..8], &hex[8..12], &hex[13..16], &hex[17..20], &hex[20..32])
}

/// O instalador do Windows (`.msi`, pelo WiX): instala em Arquivos de Programas, com atalho
/// no menu Iniciar e desinstalação em Aplicativos; uma versão nova substitui a anterior.
fn windows_installer(project: &Project, exe_path: &Path, extra: &[PathBuf], out: &Path, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let wix = wix().ok_or("WiX não encontrado (Ferramentas → Verificar ambiente instala o pacote wix)")?;
    win_installer::check_windows_options(&project.publish.windows)?;
    sink(Event::Step("Montando o instalador (.msi)…".into()));
    let wxs = wix_source(project, exe_path, extra);
    let wxs_path = out.join("instalador.wxs");
    std::fs::write(&wxs_path, wxs).map_err(|e| e.to_string())?;
    let msi = out.join(format!("{}-{}.msi", file_name(project.app_name()), project.version()));
    run_tool(wix_command(&wix)?.arg("build").arg(&wxs_path).arg("-arch").arg(if win_installer::is_arm64_exe(exe_path) { "arm64" } else { "x64" }).arg("-o").arg(&msi), control, sink, LineKind::Tool)?;
    let _ = std::fs::remove_file(&wxs_path);
    let _ = std::fs::remove_file(msi.with_extension("wixpdb"));
    sink(Event::Line(format!("{} ({})", msi.display(), size(&msi)), LineKind::Tool));
    Ok(msi)
}

/// O `.wxs` do instalador `.msi` (o que o `wix build` compila).
pub fn wix_source(project: &Project, exe_path: &Path, extra: &[PathBuf]) -> String {
    let app = xml_escape(project.app_name());
    let publisher = xml_escape(if project.publish.publisher.is_empty() { project.app_name() } else { &project.publish.publisher });
    // O MSI quer a versão com 4 partes, cada uma até 65535, só números: a de antes do `-`
    // (a beta `1.2.0-beta.1` sai `1.2.0.0`, como a final).
    let version = aylis_build::version4(project.version());
    let exe_name = exe_path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let upgrade = stable_guid(&project.identifier());
    // Os arquivos ao lado do executável (o compilador DXC do traçado de raios).
    // Um componente por arquivo: o WiX recusa o GUID automático num componente com mais de um
    // arquivo com versão (o runtime do Visual C++ junto do executável dava o WIX0368).
    let extra_files: String = extra
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.is_dir())
        .map(|(i, p)| format!("\n        <Component Id=\"Extra{i}\" Guid=\"*\">\n          <File Id=\"Extra{i}\" Source=\"{}\" KeyPath=\"yes\" />\n        </Component>", xml_escape(&p.display().to_string())))
        .collect();
    let extra_refs: String = extra.iter().enumerate().filter(|(_, p)| !p.is_dir()).map(|(i, _)| format!("\n      <ComponentRef Id=\"Extra{i}\" />")).collect();
    // As pastas (o runtime de versão fixa do WebView2) vão inteiras, com o nome delas: o
    // `Files` do WiX 5 gera um componente por arquivo.
    let extra_dirs: Vec<(usize, &PathBuf)> = extra.iter().enumerate().filter(|(_, p)| p.is_dir()).collect();
    let dir_entries: String = extra_dirs
        .iter()
        .map(|(i, p)| format!("\n        <Directory Id=\"ExtraDir{i}\" Name=\"{}\" />", xml_escape(&p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())))
        .collect();
    let dir_files: String = extra_dirs.iter().map(|(i, p)| format!("\n      <Files Directory=\"ExtraDir{i}\" Include=\"{}\\**\" />", xml_escape(&p.display().to_string()))).collect();
    // O WebView2 de versão fixa no Windows 10: a leitura para as contas de contêiner de app
    // (`win_installer::WEBVIEW2_FIXED_GRANTS`), pelo `icacls` como sistema, depois de copiar os
    // arquivos. Sem a barra no fim do caminho: entre aspas, ela escaparia a aspa.
    let webview_acl: String = win_installer::webview2_fixed_dir(extra)
        .map(|name| {
            let name = xml_escape(&name);
            let actions: String = win_installer::WEBVIEW2_FIXED_GRANTS
                .iter()
                .enumerate()
                .map(|(i, grant)| format!("\n    <CustomAction Id=\"AylisWebView2Acl{i}\" Directory=\"INSTALLFOLDER\" ExeCommand=\"&quot;[System64Folder]icacls.exe&quot; &quot;[INSTALLFOLDER]{name}&quot; /grant {grant}\" Execute=\"deferred\" Impersonate=\"no\" Return=\"ignore\" />"))
                .collect();
            let custom: String = (0..win_installer::WEBVIEW2_FIXED_GRANTS.len()).map(|i| format!("\n      <Custom Action=\"AylisWebView2Acl{i}\" Before=\"InstallFinalize\" Condition=\"NOT REMOVE\" />")).collect();
            format!("{actions}\n    <InstallExecuteSequence>{custom}\n    </InstallExecuteSequence>")
        })
        .unwrap_or_default();
    let icon = if project.publish.icon.is_empty() { String::new() } else { format!("\n    <Property Id=\"ARPPRODUCTICON\" Value=\"AppIcon\" />\n    <Icon Id=\"AppIcon\" SourceFile=\"{}\" />", xml_escape(&exe_path.display().to_string())) };
    // Os prefixos dos `UrlScheme` e os de `publish.windows.url_schemes`: registrados na
    // instalação e tirados na desinstalação.
    let schemes = windows_url_schemes(project);
    let scheme_ref = if schemes.is_empty() { "" } else { "\n      <ComponentRef Id=\"UrlSchemes\" />" };
    let scheme_component = if schemes.is_empty() {
        String::new()
    } else {
        let exe_quoted = format!("&quot;[INSTALLFOLDER]{}&quot;", xml_escape(&exe_name));
        let keys: String = schemes
            .iter()
            .enumerate()
            .map(|(i, (scheme, description))| {
                let description = xml_escape(if description.is_empty() { project.app_name() } else { description });
                let key_path = if i == 0 { " KeyPath=\"yes\"" } else { "" };
                format!(
                    "\n        <RegistryKey Root=\"HKCU\" Key=\"Software\\Classes\\{scheme}\" ForceDeleteOnUninstall=\"yes\">\n          <RegistryValue Type=\"string\" Value=\"URL:{description}\"{key_path} />\n          <RegistryValue Name=\"URL Protocol\" Type=\"string\" Value=\"\" />\n          <RegistryKey Key=\"DefaultIcon\"><RegistryValue Type=\"string\" Value=\"{exe_quoted},0\" /></RegistryKey>\n          <RegistryKey Key=\"shell\\open\\command\"><RegistryValue Type=\"string\" Value=\"{exe_quoted} &quot;%1&quot;\" /></RegistryKey>\n        </RegistryKey>"
                )
            })
            .collect();
        format!("\n      <Component Id=\"UrlSchemes\" Guid=\"*\">{keys}\n      </Component>")
    };
    // Os AppUserModelID que as notificações gravam (o app, na primeira): tirados na desinstalação.
    let app_ids: String = notification_app_ids(project)
        .iter()
        .map(|id| format!("\n        <RemoveRegistryKey Root=\"HKCU\" Key=\"Software\\Classes\\AppUserModelId\\{id}\" Action=\"removeOnUninstall\" />"))
        .collect();
    // As chaves do app (`publish.windows.uninstall_registry`): só apagadas na desinstalação.
    let app_ids: String = app_ids
        + &project
            .publish
            .windows
            .uninstall_registry
            .iter()
            .filter_map(|k| aylis_project::uninstall_registry_key(k).ok())
            .map(|key| format!("\n        <RemoveRegistryKey Root=\"HKCU\" Key=\"{}\" Action=\"removeOnUninstall\" />", xml_escape(&key)))
            .collect::<String>();
    // O AppUserModelID no atalho (o mesmo que o app põe no processo).
    let aumid = Some(project.publish.windows.app_user_model_id.trim()).filter(|id| aylis_project::valid_app_user_model_id(id));
    // O ativador das notificações do AppUserModelID: o `CustomActivator` e o `LocalServer32` do
    // CLSID apontando para o exe (o toque com o app fechado, os botões que não abrem o app).
    let toast_ref = if aumid.is_some() { "\n      <ComponentRef Id=\"ToastActivator\" />" } else { "" };
    let scheme_component = scheme_component
        + &aumid
            .map(|id| {
                let clsid = aylis_core::platform::clsid_text(aylis_core::platform::toast_activator_clsid(id));
                let exe_quoted = format!("&quot;[INSTALLFOLDER]{}&quot;", xml_escape(&exe_name));
                format!(
                    "\n      <Component Id=\"ToastActivator\" Guid=\"*\">\n        <RegistryKey Root=\"HKCU\" Key=\"Software\\Classes\\AppUserModelId\\{id}\" ForceDeleteOnUninstall=\"yes\">\n          <RegistryValue Name=\"DisplayName\" Type=\"string\" Value=\"{}\" KeyPath=\"yes\" />\n          <RegistryValue Name=\"CustomActivator\" Type=\"string\" Value=\"{clsid}\" />\n        </RegistryKey>\n        <RegistryKey Root=\"HKCU\" Key=\"Software\\Classes\\CLSID\\{clsid}\\LocalServer32\" ForceDeleteOnUninstall=\"yes\">\n          <RegistryValue Type=\"string\" Value=\"{exe_quoted} {}\" />\n        </RegistryKey>\n      </Component>",
                    xml_escape(project.app_name()),
                    aylis_core::platform::TOAST_ACTIVATED_ARG
                )
            })
            .unwrap_or_default();
    // O serviço (`kind: service`): o Windows Installer registra, inicia (início automático), para
    // e tira o serviço; o executável roda com `--service` (o que o SCM chama). Sem atalho.
    let service = project.kind == aylis_project::ProjectKind::Service;
    let service_xml = if service {
        let name = xml_escape(&project.service_name());
        let display = xml_escape(project.service_display_name());
        let description = project.service.description.trim();
        let description = if description.is_empty() { String::new() } else { format!(" Description=\"{}\"", xml_escape(description)) };
        let (start, control_start) = match project.service.start {
            aylis_project::ServiceStart::Auto => ("auto", " Start=\"install\""),
            aylis_project::ServiceStart::Manual => ("demand", ""),
        };
        format!(
            "\n          <ServiceInstall Id=\"AylisService\" Name=\"{name}\" DisplayName=\"{display}\"{description} Type=\"ownProcess\" Start=\"{start}\" ErrorControl=\"normal\" Arguments=\"--service\" Vital=\"yes\" />\n          <ServiceControl Id=\"AylisServiceControl\" Name=\"{name}\"{control_start} Stop=\"both\" Remove=\"uninstall\" Wait=\"yes\" />"
        )
    } else {
        String::new()
    };
    let start_menu = if service {
        String::new()
    } else {
        format!(
            "\n    <StandardDirectory Id=\"ProgramMenuFolder\">\n      <Component Id=\"StartMenu\" Guid=\"*\">\n        <Shortcut Id=\"AppShortcut\" Name=\"{app}\" Target=\"[INSTALLFOLDER]{exe_name}\" WorkingDirectory=\"INSTALLFOLDER\"{shortcut_end}\n        <RegistryValue Root=\"HKCU\" Key=\"Software\\aylis\\{app}\" Name=\"atalho\" Type=\"integer\" Value=\"1\" KeyPath=\"yes\" />{app_ids}\n      </Component>{scheme_component}\n    </StandardDirectory>",
            shortcut_end = shortcut_end(aumid),
        )
    };
    let start_menu_ref = if service { "" } else { "\n      <ComponentRef Id=\"StartMenu\" />" };
    let (scheme_ref, toast_ref) = if service { ("", "") } else { (scheme_ref, toast_ref) };
    format!(
        r#"<!-- Gerado pelo aylis (Publicar → Windows → instalador). -->
<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
  <Package Name="{app}" Manufacturer="{publisher}" Version="{version}" UpgradeCode="{upgrade}" Scope="perMachine">
    <MajorUpgrade AllowSameVersionUpgrades="yes" DowngradeErrorMessage="Uma versão mais nova de {app} já está instalada." />
    <MediaTemplate EmbedCab="yes" />{icon}
    <StandardDirectory Id="ProgramFiles64Folder">
      <Directory Id="INSTALLFOLDER" Name="{app}">
        <Component Id="MainExe" Guid="*">
          <File Id="AppExe" Source="{source}" KeyPath="yes" />{service_xml}
        </Component>{extra_files}{dir_entries}
      </Directory>
    </StandardDirectory>{start_menu}
    <Feature Id="Main" Title="{app}">
      <ComponentRef Id="MainExe" />{extra_refs}{start_menu_ref}{scheme_ref}{toast_ref}{dir_files}
    </Feature>{webview_acl}
  </Package>
</Wix>
"#,
        source = xml_escape(&exe_path.display().to_string()),
    )
}

/// O fim do `<Shortcut>` do menu Iniciar: com o AppUserModelID, a propriedade dentro dele.
fn shortcut_end(aumid: Option<&str>) -> String {
    match aumid {
        Some(id) => format!(">\n          <ShortcutProperty Key=\"System.AppUserModel.ID\" Value=\"{id}\" />\n        </Shortcut>"),
        None => " />".to_string(),
    }
}

/// Python, TypeScript, C#, Java, Go, C++ e Free Pascal: dois programas numa pasta. O
/// `<App>.exe` é a tela, uma casca em Rust com forms, temas, assets e traduções embutidos
/// (`aylis_project::codegen::local_shell`), que inicia o backend da pasta `backend/` (o
/// programa da linguagem, compilado e otimizado; Python e TypeScript vão como fontes).
fn desktop_shell(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    static_crt_renderer(project)?;
    aylis_project::codegen::generate(project)?;
    let app = out.join(file_name(project.app_name()));
    let backend_dir = app.join("backend");
    std::fs::create_dir_all(&backend_dir).map_err(|e| e.to_string())?;
    // O backend: compilado na pasta (as linguagens compiladas) ou as fontes copiadas.
    let (command, needs) = match project.language {
        Language::Python => {
            copy_dir(&project.code_dir().join("src"), &backend_dir)?;
            remove_pycache(&backend_dir);
            bundle_client(project, "python/aylis_client.py", &backend_dir.join("aylis_client.py"))?;
            let python = if cfg!(windows) { "python" } else { "python3" };
            (vec![python.to_string(), "backend/main.py".into()], "o Python 3.8+")
        }
        language => {
            let tc = crate::hostlang::find(language)?;
            let built = crate::hostlang::build(project, &tc, &backend_dir, !options.debug, control, sink)?;
            // O que só serviu para compilar (as units do Free Pascal, os .obj do Visual C++).
            for name in crate::hostlang::INTERMEDIATES {
                let path = backend_dir.join(name);
                let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
            }
            let base = format!("{}{}", app.display(), std::path::MAIN_SEPARATOR);
            let mut command: Vec<String> = built.iter().map(|a| a.replace(&base, "").replace('\\', "/")).collect();
            // O runtime pelo nome (o da máquina de quem usa, no PATH), não pelo caminho desta.
            let runtime = |p: &str| Path::new(p).file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.to_string());
            let needs = match language {
                Language::TypeScript => {
                    copy_dir(&project.code_dir().join("src"), &backend_dir)?;
                    bundle_client(project, "typescript/aylis.ts", &backend_dir.join("aylis.ts"))?;
                    // Os `.ts` viram `.js` aqui, com o Node desta máquina: o Node das
                    // distribuições (o 22 do Ubuntu) vem sem o TypeScript ("ERR_NO_TYPESCRIPT"),
                    // e o app publicado não abria (21/11). Assim roda em qualquer Node 18+.
                    if strip_typescript(&backend_dir, control, sink).is_ok() {
                        command = vec![runtime(&command[0]), "backend/main.js".into()];
                        "o Node 18+ (ou o Bun)"
                    } else {
                        command = command.iter().map(|a| if a == "src/main.ts" { "backend/main.ts".to_string() } else { a.clone() }).collect();
                        command[0] = runtime(&command[0]);
                        "o Bun ou o Node 22.6+"
                    }
                }
                Language::CSharp => {
                    command[0] = runtime(&command[0]);
                    "o .NET 8"
                }
                Language::Java => {
                    command[0] = runtime(&command[0]);
                    "o Java 17+"
                }
                _ => "",
            };
            (command, needs)
        }
    };
    // A tela: a casca compilada como um app em Rust (ícone e versão no .exe).
    let shell = aylis_project::codegen::local_shell(project, &command)?;
    sink(Event::Step(format!("Compilando a tela de {} ({})…", project.name, if options.debug { "desenvolvimento" } else { "otimizado" })));
    let mut args = vec!["build"];
    if !options.debug {
        args.push("--release");
    }
    let built = cargo("cargo", &args, &shell, &[], control, sink)?;
    let exe_path = built
        .artifacts
        .iter()
        .filter(|a| a.kinds.iter().any(|k| k == "bin"))
        .find_map(|a| a.executable.clone())
        .ok_or("o cargo não informou o executável")?;
    let dest = app.join(format!("{}{}", file_name(project.app_name()), std::env::consts::EXE_SUFFIX));
    std::fs::copy(&exe_path, &dest).map_err(|e| format!("{}: {e}", dest.display()))?;
    // A tela e o backend compilado (o C++ pelo g++ da máquina) ligam na glibc desta máquina.
    let backend_exe = backend_dir.join(exe("app"));
    if cfg!(target_os = "linux") {
        check_glibc(&dest, sink);
        if backend_exe.is_file() {
            check_glibc(&backend_exe, sink);
        }
    }
    ray_tracing_dlls(project, &app, sink)?;
    if cfg!(windows) {
        visual_cpp_runtime(project, &app, sink)?;
        webview2_fixed_runtime(project, &app, control, sink)?;
        win_installer::copy_extra_files(project, &app, sink)?;
    }
    let signing = if cfg!(windows) && !options.debug {
        crate::codesign::plan(options.unsigned || project.publish.windows.skip_signing, crate::codesign::Config::from_settings())
    } else {
        crate::codesign::Plan::Skip
    };
    let mut to_sign = vec![dest.clone()];
    let backend_exe = backend_dir.join(exe("app"));
    if backend_exe.is_file() {
        to_sign.push(backend_exe);
    }
    crate::codesign::apply(&signing, &to_sign, true, control, sink)?;
    let note = if needs.is_empty() { String::new() } else { format!("; a máquina precisa d{needs}") };
    sink(Event::Line(format!("{} ({}{note})", dest.display(), size(&dest)), LineKind::Tool));
    // O serviço: a unidade e o `.plist` ao lado (o `--install` da tela registra); como no Rust,
    // sem instalador fora do Windows. O console sai sem instalador.
    if project.kind == aylis_project::ProjectKind::Service {
        service_files(project, &dest, &app, sink)?;
    }
    let no_installer = project.kind == aylis_project::ProjectKind::Console || (project.kind == aylis_project::ProjectKind::Service && !cfg!(windows));
    if options.installer && no_installer {
        sink(Event::Line(format!("Sem instalador para um projeto de {}: a pasta publicada é o programa.", project.kind.title().to_lowercase()), LineKind::Tool));
        return Ok(Published { main: dest, dir: app });
    }
    if options.installer {
        // No Linux, o `.deb` com a pasta inteira (a tela e o backend).
        if cfg!(target_os = "linux") {
            let main = dest.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let package = linux_package(project, &crate::app_linux::files_in(&app)?, &main, out, sink)?;
            return Ok(Published { main: package, dir: app });
        }
        // No Windows, o instalador do tipo do projeto com a pasta inteira: a tela, o `backend/`
        // (com as subpastas dele) e o que vai ao lado (o runtime do Visual C++, o WebView2 de
        // versão fixa, os arquivos do projeto). Os três montadores levam uma pasta inteira, com
        // o nome dela, ao lado do executável.
        if cfg!(windows) {
            let extra = beside_exe(&app, &dest)?;
            let main = match project.publish.windows.kind() {
                aylis_project::WindowsInstaller::Msi => windows_installer(project, &dest, &extra, out, control, sink)?,
                aylis_project::WindowsInstaller::Nsis => win_installer::nsis(project, &dest, &extra, out, control, sink)?,
                aylis_project::WindowsInstaller::Inno => win_installer::inno(project, &dest, &extra, out, control, sink)?,
            };
            crate::codesign::apply(&signing, std::slice::from_ref(&main), false, control, sink)?;
            return Ok(Published { main, dir: app });
        }
        sink(Event::Line(format!("O instalador ainda não sai para projetos em {} neste sistema: distribua a pasta {}", project.language.name(), app.display()), LineKind::Tool));
    }
    Ok(Published { main: dest, dir: app })
}

/// O que está na pasta do app além do executável `exe` (arquivos e pastas, em ordem): o que o
/// instalador leva ao lado dele.
fn beside_exe(dir: &Path, exe: &Path) -> Result<Vec<PathBuf>, String> {
    let mut list: Vec<PathBuf> = std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten().map(|e| e.path()).filter(|p| p.as_path() != exe).collect();
    list.sort();
    Ok(list)
}

/// Tira as pastas `__pycache__` (o que o Python gerou ao rodar no desenvolvimento).
fn remove_pycache(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if entry.file_name() == "__pycache__" {
                let _ = std::fs::remove_dir_all(&path);
            } else {
                remove_pycache(&path);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Android

/// Arquivos do Android usados na compilação.
struct AndroidTools {
    ndk: PathBuf,
    build_tools: PathBuf,
    platform_jar: PathBuf,
    java: PathBuf,
}

fn android_tools() -> Result<AndroidTools, String> {
    let sdk = env::android_sdk().ok_or("Android SDK não encontrado (Ferramentas → Verificar ambiente)")?;
    Ok(AndroidTools {
        ndk: env::android_ndk(&sdk).ok_or("NDK não encontrado (Ferramentas → Verificar ambiente)")?,
        build_tools: env::android_build_tools(&sdk).ok_or("build tools do Android não encontradas")?,
        platform_jar: env::android_platform(&sdk).ok_or("plataforma do Android não encontrada")?.join("android.jar"),
        java: env::java_bin().ok_or("Java (JDK 17+) não encontrado")?,
    })
}

/// O ABI do primeiro aparelho conectado (para o Executar compilar só o necessário).
pub fn device_abi(serial: Option<&str>) -> Option<String> {
    let sdk = env::android_sdk()?;
    let adb = env::adb(&sdk).display().to_string();
    let mut args = Vec::new();
    if let Some(s) = serial {
        args.extend(["-s", s]);
    }
    args.extend(["shell", "getprop", "ro.product.cpu.abi"]);
    env::output(&adb, &args).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// O que o `armeabi-v7a` precisa antes de compilar: o alvo do Rust (o pacote
/// `rust-android-armv7` no toolchain do Aylis; com o rustup, `rustup target add`) e o Skia de 32
/// bits (o pacote `skia-android-armv7`). Devolve o `SKIA_BINARIES_URL` que aponta para ele.
fn armv7_prerequisites(control: &Control, sink: Sink) -> Result<String, String> {
    let triple = crate::skia_android::TRIPLE;
    if !env::rust_has_target(triple) {
        if crate::toolpacks::installed_dir("rust").is_some() {
            sink(Event::Step("Instalando o Rust para Android de 32 bits…".into()));
            env::install_package("rust-android-armv7", control, sink)?;
        } else {
            return Err(format!("falta o alvo do Rust para Android de 32 bits: rustup target add {triple}"));
        }
    }
    let skia = match crate::toolpacks::installed_dir(crate::skia_android::PACKAGE) {
        Some(dir) => dir,
        None => {
            sink(Event::Step("Instalando o Skia para Android de 32 bits…".into()));
            env::install_package(crate::skia_android::PACKAGE, control, sink)?;
            crate::toolpacks::installed_dir(crate::skia_android::PACKAGE).ok_or("o pacote do Skia de 32 bits não ficou instalado")?
        }
    };
    Ok(crate::skia_android::binaries_url(&skia))
}

/// As arquiteturas do APK: as pedidas no publicar (`Options::abis`, o Executar põe a do
/// aparelho), senão as do projeto (`publish.android.abis`), senão as padrão (arm64 e x86_64).
fn android_abis(project: &Project, options: &Options) -> Result<Vec<(&'static str, &'static str)>, String> {
    let wanted = if options.abis.is_empty() { &project.publish.android.abis } else { &options.abis };
    if wanted.is_empty() {
        return Ok(env::ANDROID_ABIS.to_vec());
    }
    let unknown: Vec<&str> = wanted.iter().map(|a| a.trim()).filter(|a| !env::ANDROID_ALL_ABIS.iter().any(|(abi, _)| abi == a)).collect();
    if !unknown.is_empty() {
        let known: Vec<&str> = env::ANDROID_ALL_ABIS.iter().map(|(abi, _)| *abi).collect();
        return Err(format!("arquitetura não suportada: {} (as aceitas: {})", unknown.join(", "), known.join(", ")));
    }
    Ok(env::ANDROID_ALL_ABIS.iter().copied().filter(|(abi, _)| wanted.iter().any(|a| a.trim() == *abi)).collect())
}

fn android(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    let tools = android_tools()?;
    let abis = android_abis(project, options)?;
    // O nome da biblioteca (`[lib] name`, ou o pacote com `_` no lugar do `-`): o cargo grava
    // `librtsplayer_app.so` para o pacote `rtsplayer-app`.
    let package = project.lib_name();
    let work = out.join("build");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work).map_err(|e| e.to_string())?;

    // 1. A biblioteca nativa de cada arquitetura.
    let mut libs = Vec::new();
    for (abi, triple) in &abis {
        control.check()?;
        sink(Event::Step(format!("Compilando para Android {abi}…")));
        let mut args = vec!["ndk", "-t", abi, "-P", "26", "rustc", "--lib", "--crate-type", "cdylib"];
        if !options.debug {
            args.push("--release");
        }
        let features = options.features.join(",");
        if !features.is_empty() {
            args.extend(["--features", features.as_str()]);
        }
        let crate_dir = options.crate_dir.clone().unwrap_or_else(|| project.code_dir());
        let mut envs: Vec<(&str, PathBuf)> = vec![("ANDROID_NDK_HOME", tools.ndk.clone())];
        // A de 32 bits fica fora da verificação de ambiente (não é padrão): o alvo do Rust e o
        // Skia dela (o projeto do Skia não publica pronto; o pacote skia-android-armv7) vêm aqui.
        let armv7 = *abi == "armeabi-v7a";
        if armv7 {
            envs.push(("SKIA_BINARIES_URL", PathBuf::from(armv7_prerequisites(control, sink)?)));
        }
        let env_refs: Vec<(&str, &Path)> = envs.iter().map(|(k, v)| (*k, v.as_path())).collect();
        let built = cargo("cargo", &args, &crate_dir, &env_refs, control, sink).map_err(|e| {
            if armv7 {
                format!(
                    "{e}\nO Skia de 32 bits do pacote {} é o das features {} do aylis-platform-winit; com outras, refaça com `aylis-tool skia-android`",
                    crate::skia_android::PACKAGE,
                    crate::skia_android::FEATURES_KEY
                )
            } else {
                e
            }
        })?;
        let so = built
            .artifacts
            .iter()
            .flat_map(|a| a.filenames.iter())
            .find(|f| f.extension().is_some_and(|e| e == "so") && f.to_string_lossy().contains(triple))
            .cloned()
            .unwrap_or_else(|| crate::shared_target_dir().join(triple).join(profile(options)).join(format!("lib{package}.so")));
        if !so.is_file() {
            return Err(format!("a biblioteca {} não foi gerada", so.display()));
        }
        let dest = work.join("lib").join(abi).join(format!("lib{package}.so"));
        std::fs::create_dir_all(dest.parent().expect("tem pai")).map_err(|e| e.to_string())?;
        std::fs::copy(&so, &dest).map_err(|e| e.to_string())?;
        libs.push(dest);
    }

    // 2. Manifesto e recursos (o ícone).
    sink(Event::Step("Montando o APK…".into()));
    let manifest = work.join("AndroidManifest.xml");
    let has_icon = android_icon(project, &work)?;
    std::fs::write(&manifest, android_manifest(project, &package, has_icon)?).map_err(|e| e.to_string())?;
    let bt = |name: &str| tools.build_tools.join(name);
    let mut link = Command::new(bt(&exe("aapt2")));
    let unsigned = work.join("unsigned.apk");
    link.arg("link").arg("-o").arg(&unsigned).arg("--manifest").arg(&manifest).arg("-I").arg(&tools.platform_jar);
    // Desenvolvimento (`--debug` ou o `dev` do Executar): depurável, para o `run-as` do
    // `aylis-tool debug-android`.
    if options.debug || options.features.iter().any(|f| f == "dev") {
        link.arg("--debug-mode");
    }
    if has_icon {
        let compiled = work.join("res.zip");
        run_tool(Command::new(bt(&exe("aapt2"))).arg("compile").arg("--dir").arg(work.join("res")).arg("-o").arg(&compiled), control, sink, LineKind::Tool)?;
        link.arg("-R").arg(&compiled).arg("--auto-add-overlay");
    }
    run_tool(&mut link, control, sink, LineKind::Tool)?;
    // A `AylisActivity` (teclado completo) vira o classes.dex.
    android_activity_dex(&tools, &work, control, sink)?;
    // As bibliotecas e o código Java entram no APK com o `jar` do JDK (sem o manifesto do
    // Java).
    run_tool(
        Command::new(tools.java.join(exe("jar")))
            .arg("--update")
            .arg("--file")
            .arg(&unsigned)
            .arg("--no-manifest")
            .arg("-C")
            .arg(&work)
            .arg("lib")
            .arg("-C")
            .arg(work.join("dex"))
            .arg("classes.dex"),
        control,
        sink,
        LineKind::Tool,
    )?;

    // A chave: a do desenvolvedor, ou a de depuração.
    let (keystore, alias, store_pass, key_pass) = match &options.signing {
        Some(s) => {
            if !s.keystore.is_file() {
                return Err(format!("chave de assinatura não encontrada: {}", s.keystore.display()));
            }
            (s.keystore.clone(), s.alias.clone(), s.store_password.clone(), s.key_password.clone())
        }
        None => (debug_keystore(&tools, control, sink)?, "androiddebugkey".into(), "android".into(), "android".into()),
    };
    if options.android_bundle {
        return android_bundle(project, &tools, &work, out, has_icon, &manifest, (&keystore, &alias, &store_pass, &key_pass), options.signing.is_some(), control, sink);
    }

    // 3. Alinhar e assinar.
    let aligned = work.join("aligned.apk");
    run_tool(Command::new(bt(&exe("zipalign"))).args(["-p", "-f", "4"]).arg(&unsigned).arg(&aligned), control, sink, LineKind::Tool)?;
    let apk = out.join(format!("{}-{}.apk", file_name(project.app_name()), project.version()));
    let apksigner = bt(if cfg!(windows) { "apksigner.bat" } else { "apksigner" });
    // As senhas pelo ambiente do processo (não aparecem na linha de comando).
    run_tool(
        Command::new(apksigner)
            .args(["sign", "--ks"])
            .arg(&keystore)
            .args(["--ks-key-alias", &alias, "--ks-pass", "env:AYLIS_SIGN_STORE", "--key-pass", "env:AYLIS_SIGN_KEY", "--out"])
            .arg(&apk)
            .arg(&aligned)
            .env("AYLIS_SIGN_STORE", &store_pass)
            .env("AYLIS_SIGN_KEY", &key_pass)
            .env("JAVA_HOME", tools.java.parent().unwrap_or(&tools.java)),
        control,
        sink,
        LineKind::Tool,
    )?;
    if options.signing.is_none() {
        sink(Event::Line("Assinado com a chave de depuração: para a Play Store, configure a chave do desenvolvedor (Projeto → Opções).".into(), LineKind::Tool));
    }
    let _ = std::fs::remove_dir_all(&work);
    let _ = std::fs::remove_file(out.join(format!("{}.idsig", apk.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())));
    let archs = abis.iter().map(|(a, _)| *a).collect::<Vec<_>>().join(", ");
    let key = if options.signing.is_some() { "assinado com a chave do desenvolvedor" } else { "assinado com a chave de depuração" };
    sink(Event::Line(format!("{} ({}, {archs}; {key})", apk.display(), size(&apk)), LineKind::Tool));
    Ok(Published { main: apk, dir: out.to_path_buf() })
}

/// O código Java do aylis no Android: a `dev.aylis.AylisActivity`, a NativeActivity com o
/// teclado virtual completo (sugestões, correção, emoji). Compilada com o `javac` do JDK e
/// convertida com o `d8` das build tools em `work/dex/classes.dex`.
const AYLIS_ACTIVITY: &str = include_str!("../android/AylisActivity.java");

fn android_activity_dex(tools: &AndroidTools, work: &Path, control: &Control, sink: Sink) -> Result<(), String> {
    let src = work.join("java/dev/aylis/AylisActivity.java");
    let classes = work.join("classes");
    let dex = work.join("dex");
    for dir in [src.parent().expect("tem pai"), &classes, &dex] {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(&src, AYLIS_ACTIVITY).map_err(|e| e.to_string())?;
    run_tool(
        Command::new(tools.java.join(exe("javac")))
            .args(["-source", "8", "-target", "8", "-nowarn", "-encoding", "UTF-8", "-bootclasspath"])
            .arg(&tools.platform_jar)
            .arg("-d")
            .arg(&classes)
            .arg(&src),
        control,
        sink,
        LineKind::Tool,
    )?;
    // As classes vão num .jar: uma por argumento passava do limite de linha do `cmd` que roda o
    // `d8.bat` (8191 caracteres) com dezenas de classes internas e uma pasta comprida.
    let jar = work.join("classes.jar");
    let _ = std::fs::remove_file(&jar);
    run_tool(
        Command::new(tools.java.join(exe("jar"))).arg("--create").arg("--no-manifest").arg("--file").arg(&jar).arg("-C").arg(&classes).arg("."),
        control,
        sink,
        LineKind::Tool,
    )?;
    let d8 = tools.build_tools.join(if cfg!(windows) { "d8.bat" } else { "d8" });
    run_tool(
        Command::new(d8)
            .args(["--min-api", "26", "--lib"])
            .arg(&tools.platform_jar)
            .arg("--output")
            .arg(&dex)
            .arg(&jar)
            .env("JAVA_HOME", tools.java.parent().unwrap_or(&tools.java)),
        control,
        sink,
        LineKind::Tool,
    )
}

/// O que os componentes `Permissions` e `Biometrics` dos forms pedem ao sistema.
#[derive(Default)]
struct DeviceNeeds {
    permissions: Vec<aylis_core::platform::Permission>,
    /// O texto que explica cada uma (`reasons`): o iOS exige.
    reasons: Vec<(aylis_core::platform::Permission, String)>,
    /// Usa biometria, com o texto (`reason` do `Biometrics`).
    biometrics: Option<String>,
    /// Um `AudioMixer` abre entradas do sistema (`device:`): pede o microfone.
    mixer_inputs: bool,
}

/// Lê dos forms (e subpastas) os `Permissions` (`permissions`, `reasons`) e os `Biometrics`.
/// O `BackgroundService` dos forms: o tipo do serviço (`kind`) e o `keep_alive`.
fn background_service(forms: &Path) -> Option<(String, bool)> {
    fn walk(value: &serde_json::Value) -> Option<(String, bool)> {
        match value {
            serde_json::Value::Object(map) if map.get("class").and_then(|c| c.as_str()) == Some("BackgroundService") => Some((
                map.get("kind").and_then(|k| k.as_str()).filter(|k| !k.is_empty()).unwrap_or("dataSync").to_string(),
                map.get("keep_alive").and_then(|k| k.as_bool()).unwrap_or(false),
            )),
            serde_json::Value::Object(map) => map.values().find_map(walk),
            serde_json::Value::Array(items) => items.iter().find_map(walk),
            _ => None,
        }
    }
    std::fs::read_dir(forms).into_iter().flatten().flatten().find_map(|e| {
        std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()).and_then(|v| walk(&v))
    })
}

/// Algum form usa o som dos outros apps do Android (`loopback:Android`).
fn uses_android_loopback(forms: &Path) -> bool {
    std::fs::read_dir(forms).into_iter().flatten().flatten().any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains("loopback:Android")))
}

/// Algum componente da classe `class` nos forms tem `prop` ligada.
fn component_flag(forms: &Path, class: &str, prop: &str) -> bool {
    fn walk(value: &serde_json::Value, class: &str, prop: &str) -> bool {
        match value {
            serde_json::Value::Object(map) => {
                (map.get("class").and_then(|c| c.as_str()) == Some(class) && map.get(prop).and_then(|v| v.as_bool()) == Some(true))
                    || map.values().any(|v| walk(v, class, prop))
            }
            serde_json::Value::Array(items) => items.iter().any(|v| walk(v, class, prop)),
            _ => false,
        }
    }
    std::fs::read_dir(forms).into_iter().flatten().flatten().any(|e| {
        std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()).is_some_and(|v| walk(&v, class, prop))
    })
}

/// A permissão do Android 14+ para o tipo do serviço em primeiro plano.
fn foreground_permission(kind: &str) -> &'static str {
    match kind {
        "location" => "android.permission.FOREGROUND_SERVICE_LOCATION",
        "mediaPlayback" => "android.permission.FOREGROUND_SERVICE_MEDIA_PLAYBACK",
        "connectedDevice" => "android.permission.FOREGROUND_SERVICE_CONNECTED_DEVICE",
        "microphone" => "android.permission.FOREGROUND_SERVICE_MICROPHONE",
        "camera" => "android.permission.FOREGROUND_SERVICE_CAMERA",
        _ => "android.permission.FOREGROUND_SERVICE_DATA_SYNC",
    }
}

/// Algum form trata o evento `event` (a chave dele, com um handler, em qualquer componente).
fn forms_use_event(forms: &Path, event: &str) -> bool {
    fn walk(value: &serde_json::Value, event: &str) -> bool {
        match value {
            serde_json::Value::Object(map) => map.get(event).and_then(|v| v.as_str()).is_some_and(|h| !h.is_empty()) || map.values().any(|v| walk(v, event)),
            serde_json::Value::Array(items) => items.iter().any(|v| walk(v, event)),
            _ => false,
        }
    }
    std::fs::read_dir(forms).into_iter().flatten().flatten().any(|e| {
        std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok()).is_some_and(|v| walk(&v, event))
    })
}

fn device_needs(forms: &Path) -> DeviceNeeds {
    use aylis_core::platform::Permission;
    fn walk(value: &serde_json::Value, needs: &mut DeviceNeeds) {
        match value {
            serde_json::Value::Object(map) => {
                let class = map.get("class").and_then(|c| c.as_str()).unwrap_or("");
                let text = |key: &str| map.get(key).and_then(|v| v.as_str()).unwrap_or("").to_string();
                if class == "Permissions" {
                    for p in Permission::parse_list(&text("permissions")) {
                        if !needs.permissions.contains(&p) {
                            needs.permissions.push(p);
                        }
                    }
                    // `reasons`: a lista de `{"permission", "reason"}` (no form, a lista; o texto
                    // com o JSON também vale).
                    let reasons = match map.get("reasons") {
                        Some(serde_json::Value::String(t)) => serde_json::from_str::<serde_json::Value>(t).unwrap_or_default(),
                        Some(v) => v.clone(),
                        None => serde_json::Value::Null,
                    };
                    for item in reasons.as_array().into_iter().flatten() {
                        let field = |k: &str| item.get(k).and_then(|v| v.as_str()).unwrap_or("");
                        if let Some(p) = Permission::parse(field("permission")) {
                            needs.reasons.push((p, field("reason").trim().to_string()));
                        }
                    }
                }
                if class == "AudioMixer" && text("sources").contains("device:") {
                    needs.mixer_inputs = true;
                }
                // O componente Bluetooth: as permissões do Android e a chave do Info.plist.
                if class == "Bluetooth" && !needs.permissions.contains(&aylis_core::platform::Permission::Bluetooth) {
                    needs.permissions.push(aylis_core::platform::Permission::Bluetooth);
                }
                if class == "Biometrics" {
                    let reason = text("reason");
                    if needs.biometrics.as_ref().is_none_or(|r| r.is_empty()) {
                        needs.biometrics = Some(reason);
                    }
                }
                map.values().for_each(|v| walk(v, needs));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, needs)),
            _ => {}
        }
    }
    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else if p.extension().is_some_and(|x| x == "json") {
                out.push(p);
            }
        }
    }
    let mut needs = DeviceNeeds::default();
    let mut list = Vec::new();
    files(forms, &mut list);
    for f in list {
        if let Ok(Ok(value)) = std::fs::read_to_string(&f).map(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}'))) {
            walk(&value, &mut needs);
        }
    }
    needs
}

/// As permissões do Android de cada uma (as mesmas que o app pede em tempo de execução).
fn android_permission_names(p: aylis_core::platform::Permission) -> &'static [&'static str] {
    use aylis_core::platform::Permission::*;
    match p {
        Camera => &["android.permission.CAMERA"],
        Microphone => &["android.permission.RECORD_AUDIO"],
        Location => &["android.permission.ACCESS_FINE_LOCATION", "android.permission.ACCESS_COARSE_LOCATION"],
        Notifications => &["android.permission.POST_NOTIFICATIONS"],
        Photos => &["android.permission.READ_MEDIA_IMAGES", "android.permission.READ_MEDIA_VIDEO", "android.permission.READ_EXTERNAL_STORAGE\" android:maxSdkVersion=\"32"],
        Contacts => &["android.permission.READ_CONTACTS"],
        Calendar => &["android.permission.READ_CALENDAR", "android.permission.WRITE_CALENDAR"],
        Bluetooth => &["android.permission.BLUETOOTH_CONNECT", "android.permission.BLUETOOTH_SCAN"],
    }
}

/// As chaves do Info.plist que o iOS exige de cada uma (o texto aparece na pergunta).
fn ios_usage_keys(p: aylis_core::platform::Permission) -> &'static [&'static str] {
    use aylis_core::platform::Permission::*;
    match p {
        Camera => &["NSCameraUsageDescription"],
        Microphone => &["NSMicrophoneUsageDescription"],
        Location => &["NSLocationWhenInUseUsageDescription"],
        Notifications => &[],
        Photos => &["NSPhotoLibraryUsageDescription"],
        Contacts => &["NSContactsUsageDescription"],
        Calendar => &["NSCalendarsFullAccessUsageDescription", "NSCalendarsUsageDescription"],
        Bluetooth => &["NSBluetoothAlwaysUsageDescription"],
    }
}

/// As entradas do Info.plist das permissões e da biometria (sem texto, um genérico: sem a
/// chave o iOS fecha o app ao perguntar).
fn ios_usage_plist(needs: &DeviceNeeds, saves: bool) -> String {
    let mut out = String::new();
    // O SaveDialog grava na pasta Documentos do app: o app Arquivos passa a mostrá-la.
    if saves {
        out.push_str("  <key>UIFileSharingEnabled</key><true/>\n  <key>LSSupportsOpeningDocumentsInPlace</key><true/>\n");
    }
    let mut add = |key: &str, text: &str| {
        let text = if text.trim().is_empty() { "Usado pelos recursos do aplicativo." } else { text };
        out.push_str(&format!("  <key>{key}</key><string>{}</string>\n", xml_escape(text)));
    };
    for &p in &needs.permissions {
        let reason = needs.reasons.iter().find(|(q, _)| *q == p).map(|(_, r)| r.as_str()).unwrap_or("");
        for key in ios_usage_keys(p) {
            add(key, reason);
        }
    }
    if needs.mixer_inputs && !needs.permissions.contains(&aylis_core::platform::Permission::Microphone) {
        add("NSMicrophoneUsageDescription", "");
    }
    if let Some(reason) = &needs.biometrics {
        add("NSFaceIDUsageDescription", reason);
    }
    out
}

/// As permissões que os componentes usados nos forms pedem (só as necessárias: a loja
/// cobra justificativa de cada uma).

/// Os AppUserModelID que as notificações do app gravam no registro do Windows
/// (`HKCU\Software\Classes\AppUserModelId\<id>`, na primeira notificação): os
/// desinstaladores apagam. São o `app_id` de cada `Notification` (ou o derivado do `app_name`
/// dela) e o padrão, derivado do título do form principal (o que o app usa sem `app_id`).
/// O `aylis.aylis` (o de um app sem título, comum a todos) fica.
pub fn notification_app_ids(project: &Project) -> Vec<String> {
    /// O id derivado do nome, como o app em execução deriva.
    fn derived(name: &str) -> String {
        format!("aylis.{}", name.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>())
    }
    fn walk(value: &serde_json::Value, out: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(map) => {
                let text = |key: &str| map.get(key).and_then(|v| v.as_str()).unwrap_or_default().trim().to_string();
                if map.get("class").and_then(|c| c.as_str()).and_then(|c| c.split('.').next()) == Some("Notification") {
                    let (id, name) = (text("app_id"), text("app_name"));
                    if !id.is_empty() {
                        out.push(id);
                    } else if !name.is_empty() {
                        out.push(derived(&name));
                    }
                }
                map.values().for_each(|v| walk(v, out));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let main = project.read_form(&project.main_form).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}')).ok());
    if let Some(caption) = main.as_ref().and_then(|v| v.pointer("/root/caption")).and_then(|c| c.as_str()).filter(|c| !c.trim().is_empty()) {
        out.push(derived(caption));
    }
    let mut stack = vec![project.dir().join("forms")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x == "json") {
                if let Ok(Ok(value)) = std::fs::read_to_string(&path).map(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}'))) {
                    walk(&value, &mut out);
                }
            }
        }
    }
    // Só o que é seguro numa chave do registro e num script de instalador.
    out.retain(|id| id != "aylis." && id != "aylis.aylis" && id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')));
    out.sort();
    out.dedup();
    out
}

/// Os prefixos de URL dos `UrlScheme` ligados nos forms (o prefixo e a descrição, sem
/// repetir): os instaladores do Windows registram e tiram na desinstalação, e o Android ganha
/// o filtro de intent de cada um.
pub fn url_schemes(project: &Project) -> Vec<(String, String)> {
    fn walk(value: &serde_json::Value, out: &mut Vec<(String, String)>) {
        match value {
            serde_json::Value::Object(map) => {
                let class = map.get("class").and_then(|c| c.as_str()).unwrap_or_default();
                let active = map.get("active").and_then(|a| a.as_bool()).unwrap_or(false);
                if class.split('.').next() == Some("UrlScheme") && active {
                    let scheme = map.get("scheme").and_then(|s| s.as_str()).unwrap_or_default();
                    if let Ok(scheme) = aylis_core::platform::check_scheme(scheme) {
                        let description = map.get("description").and_then(|d| d.as_str()).unwrap_or_default().trim().to_string();
                        if !out.iter().any(|(s, _)| *s == scheme) {
                            out.push((scheme, description));
                        }
                    }
                }
                map.values().for_each(|v| walk(v, out));
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut stack = vec![project.dir().join("forms")];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for path in entries.flatten().map(|e| e.path()) {
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|x| x == "json") {
                if let Ok(Ok(value)) = std::fs::read_to_string(&path).map(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}'))) {
                    walk(&value, &mut out);
                }
            }
        }
    }
    out
}

/// O nome do manifesto da atualização, ao lado do `.exe` publicado (o mesmo que o
/// `aylis_providers::update::MANIFEST_FILE`).
pub const UPDATE_MANIFEST: &str = "update.json";

/// Grava o manifesto que o `Updater` do app lê (`update.json`, ao lado do `.exe`): a versão
/// publicada, o nome do `.exe` (relativo ao manifesto: os dois sobem para a mesma pasta), o
/// SHA-256 e o tamanho. Com `extra` (os arquivos ao lado do `.exe`), todos vão em `files` (a
/// atualização troca um a um); com o `installer` (o arquivo, o tipo e se é para todos), o
/// `Updater` roda o instalador em silêncio.
pub fn write_update_manifest(project: &Project, exe: &Path, extra: &[PathBuf], installer: Option<(&Path, &str, bool)>) -> Result<PathBuf, String> {
    use sha2::Digest;
    let read = |p: &Path| -> Result<(String, String, usize), String> {
        let bytes = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let sha256: String = sha2::Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        Ok((p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), sha256, bytes.len()))
    };
    let (file, sha256, size) = read(exe)?;
    let mut manifest = serde_json::json!({ "aylis_update": 1, "version": project.version(), "url": file, "sha256": sha256, "size": size });
    let dir = exe.parent().unwrap_or(Path::new("."));
    let beside: Vec<&PathBuf> = extra.iter().filter(|p| p.is_file() && p.parent() == Some(dir)).collect();
    if !beside.is_empty() {
        let mut files = vec![serde_json::json!({ "path": file, "url": file, "sha256": sha256, "size": size })];
        for p in beside {
            let (name, sha256, size) = read(p)?;
            files.push(serde_json::json!({ "path": name, "url": name, "sha256": sha256, "size": size }));
        }
        manifest["files"] = serde_json::Value::Array(files);
    }
    if let Some((setup, kind, all_users)) = installer {
        let (name, sha256, size) = read(setup)?;
        manifest["installer"] = serde_json::json!({ "url": name, "sha256": sha256, "size": size, "kind": kind, "all_users": all_users });
    }
    let path = exe.with_file_name(UPDATE_MANIFEST);
    std::fs::write(&path, serde_json::to_string_pretty(&manifest).unwrap_or_default()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// Os protocolos que os instaladores do Windows registram: os dos `UrlScheme` ligados nos forms
/// e os de `publish.windows.url_schemes` (sem o componente; a descrição é o nome do app). Os
/// inválidos ficam de fora (a publicação já parou neles: `check_windows_options`).
pub fn windows_url_schemes(project: &Project) -> Vec<(String, String)> {
    let mut out = url_schemes(project);
    for scheme in &project.publish.windows.url_schemes {
        if let Ok(scheme) = aylis_core::platform::check_scheme(scheme) {
            if !out.iter().any(|(s, _)| *s == scheme) {
                out.push((scheme, String::new()));
            }
        }
    }
    out
}

/// As permissões que os componentes do projeto pedem, com o motivo (o que a aba Android
/// mostra marcado e travado).
pub fn android_required_permissions(project: &Project) -> Vec<(String, String)> {
    let forms = project.dir().join("forms");
    let classes = aylis_build::used_classes(&forms);
    let needs = device_needs(&forms);
    let mut out: Vec<(String, String)> = vec![("android.permission.INTERNET".into(), "o Aylis (rede e canal de desenvolvimento)".into())];
    let mut add = |name: &str, why: String| {
        // O nome sem os atributos a mais (`" android:maxSdkVersion="30`): uma permissão só uma vez.
        let base = |n: &str| n.split('"').next().unwrap_or(n).to_string();
        if !out.iter().any(|(n, _)| base(n) == base(name)) {
            out.push((name.to_string(), why));
        }
    };
    for &p in &needs.permissions {
        for name in android_permission_names(p) {
            add(name, format!("componente Permissions ({p:?})"));
        }
    }
    if needs.mixer_inputs {
        add("android.permission.RECORD_AUDIO", "componente AudioMixer (entradas do sistema)".into());
    }
    if needs.biometrics.is_some() {
        add("android.permission.USE_BIOMETRIC", "componente Biometrics".into());
    }
    for (class, name) in [
        ("CameraView", "android.permission.CAMERA"),
        ("Microphone", "android.permission.RECORD_AUDIO"),
        ("Notification", "android.permission.POST_NOTIFICATIONS"),
        ("Location", "android.permission.ACCESS_FINE_LOCATION"),
        ("Location", "android.permission.ACCESS_COARSE_LOCATION"),
        ("Network", "android.permission.ACCESS_NETWORK_STATE"),
        ("Vibration", "android.permission.VIBRATE"),
        ("Nfc", "android.permission.NFC"),
        // O push do FCM: mostrar a notificação e receber do Play Services.
        ("PushNotifications", "android.permission.POST_NOTIFICATIONS"),
        ("PushNotifications", "com.google.android.c2dm.permission.RECEIVE"),
        // As ações do aparelho: notificar e, no WakeAppAction, abrir o app em tela cheia.
        ("NotifyAction", "android.permission.POST_NOTIFICATIONS"),
        ("WakeAppAction", "android.permission.POST_NOTIFICATIONS"),
        ("WakeAppAction", "android.permission.USE_FULL_SCREEN_INTENT"),
        ("WakeAppAction", "android.permission.VIBRATE"),
        // O Android 12+ pede as duas do Bluetooth; antes, a localização (procurar) e as antigas.
        ("Bluetooth", "android.permission.BLUETOOTH_SCAN"),
        ("Bluetooth", "android.permission.BLUETOOTH_CONNECT"),
        ("Bluetooth", "android.permission.ACCESS_FINE_LOCATION\" android:maxSdkVersion=\"30"),
        ("Bluetooth", "android.permission.BLUETOOTH\" android:maxSdkVersion=\"30"),
        ("Bluetooth", "android.permission.BLUETOOTH_ADMIN\" android:maxSdkVersion=\"30"),
    ] {
        if classes.iter().any(|c| c == class) {
            add(name, format!("componente {class}"));
        }
    }
    // As ligações: o que cada opção do Phone pede (a Play Store restringe, a aba Android avisa).
    let phone = |prop: &str| component_flag(&forms, "Phone", prop);
    if phone("direct_call") || phone("dialer_app") {
        add("android.permission.CALL_PHONE", "componente Phone (ligar direto)".into());
    }
    if phone("watch_state") || phone("dialer_app") {
        add("android.permission.READ_PHONE_STATE", "componente Phone (estado das chamadas)".into());
        add("android.permission.READ_CALL_LOG", "componente Phone (o número e o histórico)".into());
    }
    if uses_android_loopback(&forms) {
        add("android.permission.RECORD_AUDIO", "o som dos outros apps (loopback:Android)".into());
        add("android.permission.FOREGROUND_SERVICE", "o som dos outros apps (loopback:Android)".into());
        add("android.permission.FOREGROUND_SERVICE_MEDIA_PROJECTION", "o som dos outros apps (loopback:Android)".into());
    }
    if component_flag(&forms, "Notification", "full_screen") {
        add("android.permission.USE_FULL_SCREEN_INTENT", "componente Notification (tela cheia)".into());
    }
    if let Some((kind, keep_alive)) = background_service(&forms) {
        let why = || "componente BackgroundService".to_string();
        add("android.permission.FOREGROUND_SERVICE", why());
        add(foreground_permission(&kind), why());
        add("android.permission.POST_NOTIFICATIONS", why());
        if keep_alive {
            add("android.permission.RECEIVE_BOOT_COMPLETED", why());
            add("android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS", why());
        }
    }
    out
}

/// As permissões que a Play Store restringe (só aceita com justificativa ou em apps de
/// certas categorias): a aba Android avisa.
pub const ANDROID_RESTRICTED: [&str; 12] = [
    "android.permission.CALL_PHONE",
    "android.permission.READ_PHONE_STATE",
    "android.permission.READ_CALL_LOG",
    "android.permission.WRITE_CALL_LOG",
    "android.permission.READ_SMS",
    "android.permission.SEND_SMS",
    "android.permission.ACCESS_BACKGROUND_LOCATION",
    "android.permission.MANAGE_EXTERNAL_STORAGE",
    "android.permission.QUERY_ALL_PACKAGES",
    "android.permission.REQUEST_INSTALL_PACKAGES",
    "android.permission.SYSTEM_ALERT_WINDOW",
    "android.permission.USE_FULL_SCREEN_INTENT",
];

/// O arquivo do projeto com o XML a mais do manifesto (mesclado no gerado).
pub const ANDROID_MANIFEST_EXTRA: &str = "android/manifest-extra.xml";

/// O manifesto final do Android (o mesmo do publicar), para a aba Android mostrar.
/// O `android:screenOrientation` da orientação do projeto (`None`: gira com o aparelho, sem o
/// atributo).
pub fn android_screen_orientation(orientation: aylis_core::ScreenOrientation) -> Option<&'static str> {
    use aylis_core::ScreenOrientation as O;
    match orientation {
        O::Any => None,
        O::Portrait => Some("portrait"),
        O::Landscape => Some("landscape"),
        O::SensorPortrait => Some("sensorPortrait"),
        O::SensorLandscape => Some("sensorLandscape"),
    }
}

/// As orientações do iOS (`UIInterfaceOrientation...`) de uma orientação do Aylis, no iPhone
/// (`ipad` falso) ou no iPad. "Deitado num sentido" é o `LandscapeRight` (o botão de início à
/// direita, como o `landscape` do Android).
fn ios_orientations(orientation: aylis_core::ScreenOrientation, ipad: bool) -> &'static [&'static str] {
    use aylis_core::ScreenOrientation as O;
    const PORTRAIT: &str = "UIInterfaceOrientationPortrait";
    const UPSIDE_DOWN: &str = "UIInterfaceOrientationPortraitUpsideDown";
    const LEFT: &str = "UIInterfaceOrientationLandscapeLeft";
    const RIGHT: &str = "UIInterfaceOrientationLandscapeRight";
    match (orientation, ipad) {
        // O iPhone não usa o de cabeça para baixo (os com entalhe nem deixam); o iPad, todos.
        (O::Any, false) => &[PORTRAIT, LEFT, RIGHT],
        (O::Any, true) => &[PORTRAIT, UPSIDE_DOWN, LEFT, RIGHT],
        (O::Portrait, _) => &[PORTRAIT],
        (O::SensorPortrait, _) => &[PORTRAIT, UPSIDE_DOWN],
        (O::Landscape, _) => &[RIGHT],
        (O::SensorLandscape, _) => &[LEFT, RIGHT],
    }
}

/// As chaves de orientação do `Info.plist`: as do projeto somadas às dos forms com orientação
/// própria (o iOS só gira para as que o `Info.plist` declara, e um form deitado num app em pé
/// precisa da dele lá); a primeira é a do projeto, com que o app abre. No iPad, sem todas as
/// orientações, o app pede a tela inteira (`UIRequiresFullScreen`, sem dividir a tela).
pub fn ios_orientation_plist(project: aylis_core::ScreenOrientation, forms: &[aylis_core::ScreenOrientation]) -> String {
    let list = |ipad: bool| {
        let mut out: Vec<&str> = Vec::new();
        for o in std::iter::once(&project).chain(forms) {
            for name in ios_orientations(*o, ipad) {
                if !out.contains(name) {
                    out.push(name);
                }
            }
        }
        out
    };
    let array = |names: &[&str]| names.iter().map(|n| format!("<string>{n}</string>")).collect::<String>();
    let (phone, pad) = (list(false), list(true));
    let mut out = format!("  <key>UISupportedInterfaceOrientations</key><array>{}</array>\n", array(&phone));
    out.push_str(&format!("  <key>UISupportedInterfaceOrientations~ipad</key><array>{}</array>\n", array(&pad)));
    if pad.len() < 4 {
        out.push_str("  <key>UIRequiresFullScreen</key><true/>\n");
    }
    out
}

/// As orientações próprias dos forms do projeto (a propriedade `orientation` da raiz de cada
/// um; `project` não conta), sem repetir.
pub fn form_orientations(project: &Project) -> Vec<aylis_core::ScreenOrientation> {
    let mut out = Vec::new();
    for entry in &project.forms {
        let Ok(text) = std::fs::read_to_string(project.file(&entry.file)) else { continue };
        let Ok(json) = serde_json::from_str::<serde_json::Value>(&text) else { continue };
        let own = json["root"]["orientation"]
            .as_str()
            .and_then(<aylis_core::FormOrientation as aylis_core::PropEnum>::from_name)
            .and_then(aylis_core::FormOrientation::own);
        if let Some(o) = own.filter(|o| !out.contains(o)) {
            out.push(o);
        }
    }
    out
}

/// O `targetSdk` sem escolha no projeto: o que a Play Store exige de app novo e de atualização
/// (36 desde 31/08/2026). Com 35 ou mais, o Android 15+ põe o app atrás das barras do sistema e
/// a `AylisActivity` devolve o conteúdo à área livre (o `SystemBars` pinta as faixas).
pub const ANDROID_TARGET_SDK: u32 = 36;

pub fn android_manifest_preview(project: &Project) -> Result<String, String> {
    let has_icon = !project.publish.icon.is_empty();
    android_manifest(project, &project.lib_name(), has_icon)
}

/// `package`: o nome da biblioteca (`Project::lib_name`), que a AylisActivity carrega.
fn android_manifest(project: &Project, package: &str, icon: bool) -> Result<String, String> {
    let a = &project.publish.android;
    let version_code: u32 = if a.version_code > 0 {
        a.version_code
    } else {
        // 1.2.3 → 10203 (a parte numérica: a beta 1.2.3-beta.1 também; para mandar as betas à
        // loja com códigos crescentes, `version_code` nas Opções do Android).
        let [x, y, z, _] = aylis_build::version_numbers(project.version()).map(u32::from);
        let x = if aylis_build::version_core(project.version()).is_empty() { 1 } else { x };
        (x * 10000 + y * 100 + z).max(1)
    };
    let (min_sdk, target_sdk) = (if a.min_sdk > 0 { a.min_sdk } else { 26 }, if a.target_sdk > 0 { a.target_sdk } else { ANDROID_TARGET_SDK });
    let mut permissions = String::new();
    let mut declared: Vec<String> = Vec::new();
    for (name, _) in android_required_permissions(project).into_iter().chain(a.permissions.iter().map(|p| (p.clone(), String::new()))) {
        let full = if name.contains('.') { name } else { format!("android.permission.{name}") };
        if !declared.contains(&full) {
            permissions.push_str(&format!("    <uses-permission android:name=\"{full}\" />\n"));
            declared.push(full);
        }
    }
    let forms = project.dir().join("forms");
    let camera = aylis_build::used_classes(&forms).iter().any(|c| c == "CameraView") || declared.iter().any(|d| d == "android.permission.CAMERA");
    let mut features: Vec<(String, bool)> = a.features.clone();
    if camera && !features.iter().any(|(f, _)| f.starts_with("android.hardware.camera")) {
        features.push(("android.hardware.camera.any".into(), false));
    }
    for (name, required) in &features {
        permissions.push_str(&format!("    <uses-feature android:name=\"{}\" android:required=\"{required}\" />\n", xml_escape(name)));
    }
    if a.tablet_only {
        permissions.push_str("    <supports-screens android:smallScreens=\"false\" android:normalScreens=\"false\" android:largeScreens=\"true\" android:xlargeScreens=\"true\" />\n");
    }
    let icon = if icon { "\n        android:icon=\"@mipmap/ic_launcher\"" } else { "" };
    let theme = if a.fullscreen { "@android:style/Theme.DeviceDefault.NoActionBar.Fullscreen" } else { "@android:style/Theme.DeviceDefault.NoActionBar" };
    let orientation = android_screen_orientation(project.orientation()).map_or(String::new(), |o| format!("\n            android:screenOrientation=\"{o}\""));
    let keep_on = if a.keep_screen_on { "\n            android:keepScreenOn=\"true\"" } else { "" };
    // O AppLink: compartilhar arquivos (o provedor deles) e, com o `on_shared` num form, o app
    // na lista de compartilhar dos outros.
    let app_link = aylis_build::used_classes(&forms).iter().any(|c| c == "AppLink");
    let receives_shares = app_link && forms_use_event(&forms, "on_shared");
    let mut provider = if app_link {
        format!(
            "        <provider android:name=\"dev.aylis.AylisActivity$Files\" android:authorities=\"{}.aylis.files\" android:exported=\"false\" android:grantUriPermissions=\"true\" />\n",
            project.identifier()
        )
    } else {
        String::new()
    };
    // O app de telefone: o InCallService (o sistema entrega as chamadas a ele) e o discador
    // (sem o DIAL, o Android não deixa o app virar o discador padrão).
    let mut dialer = String::new();
    if component_flag(&forms, "Phone", "dialer_app") {
        provider.push_str("        <service android:name=\"dev.aylis.AylisActivity$Calls\" android:permission=\"android.permission.BIND_INCALL_SERVICE\" android:exported=\"true\">\n            <meta-data android:name=\"android.telecom.IN_CALL_SERVICE_UI\" android:value=\"true\" />\n            <intent-filter>\n                <action android:name=\"android.telecom.InCallService\" />\n            </intent-filter>\n        </service>\n");
        dialer.push_str("            <intent-filter>\n                <action android:name=\"android.intent.action.DIAL\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n            </intent-filter>\n            <intent-filter>\n                <action android:name=\"android.intent.action.DIAL\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n                <data android:scheme=\"tel\" />\n            </intent-filter>\n");
    }
    // O som dos outros apps (`loopback:Android` no Microphone ou no AudioMixer): o serviço da
    // captura, que o Android 10+ exige rodando enquanto ela dura.
    if uses_android_loopback(&forms) {
        provider.push_str("        <service android:name=\"dev.aylis.AylisActivity$Projection\" android:exported=\"false\" android:foregroundServiceType=\"mediaProjection\" />
");
    }
    // O BackgroundService: o serviço em primeiro plano do tipo dele e, com keep_alive, o boot.
    if let Some((kind, keep_alive)) = background_service(&forms) {
        provider.push_str(&format!("        <service android:name=\"dev.aylis.AylisActivity$Background\" android:exported=\"false\" android:foregroundServiceType=\"{}\" />\n", xml_escape(&kind)));
        if keep_alive {
            provider.push_str("        <receiver android:name=\"dev.aylis.AylisActivity$Boot\" android:exported=\"true\">\n            <intent-filter>\n                <action android:name=\"android.intent.action.BOOT_COMPLETED\" />\n            </intent-filter>\n        </receiver>\n");
        }
    }
    // O push do FCM: o receiver das mensagens (só o Play Services manda, pela permissão
    // SEND) e o Play Services visível ao app (Android 11+, para pedir o token a ele).
    if aylis_build::used_classes(&forms).iter().any(|c| c == "PushNotifications") {
        provider.push_str("        <receiver android:name=\"dev.aylis.AylisActivity$Push\" android:exported=\"true\" android:permission=\"com.google.android.c2dm.permission.SEND\">\n            <intent-filter>\n                <action android:name=\"com.google.android.c2dm.intent.RECEIVE\" />\n            </intent-filter>\n        </receiver>\n");
        permissions.push_str("    <queries>\n        <package android:name=\"com.google.android.gms\" />\n    </queries>\n");
    }
    // As ações do aparelho: o receiver dos botões que respondem sem abrir o app e do fim do
    // tempo (só o próprio app manda).
    if aylis_build::used_classes(&forms).iter().any(|c| c == "WakeAppAction" || c == "NotifyAction") {
        provider.push_str("        <receiver android:name=\"dev.aylis.AylisActivity$Actions\" android:exported=\"false\" />\n");
    }
    // Um link ou um compartilhar chega ao app já aberto (`onNewIntent`), e não numa segunda
    // activity na tarefa do outro app.
    // Os prefixos dos `UrlScheme` ligados nos forms: cada um abre o app como um `deep_links`.
    let schemes = url_schemes(project);
    let single = if receives_shares || !dialer.is_empty() || !schemes.is_empty() || a.deep_links.iter().any(|l| !l.trim().is_empty()) { "\n            android:launchMode=\"singleTask\"" } else { "" };
    let mut links = String::new();
    links.push_str(&dialer);
    if receives_shares {
        links.push_str("            <intent-filter>\n                <action android:name=\"android.intent.action.SEND\" />\n                <action android:name=\"android.intent.action.SEND_MULTIPLE\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n                <data android:mimeType=\"*/*\" />\n            </intent-filter>\n");
    }
    let scheme_links: Vec<String> = schemes.iter().filter(|(s, _)| !a.deep_links.iter().any(|l| l.split("://").next() == Some(s.as_str()))).map(|(s, _)| format!("{s}://")).collect();
    for link in a.deep_links.iter().chain(&scheme_links).filter(|l| !l.trim().is_empty()) {
        let (scheme, rest) = link.split_once("://").unwrap_or((link.as_str(), ""));
        let (host, path) = rest.split_once('/').map_or((rest, String::new()), |(h, p)| (h, format!("/{p}")));
        let mut data = format!("android:scheme=\"{}\"", xml_escape(scheme));
        if !host.is_empty() {
            data.push_str(&format!(" android:host=\"{}\"", xml_escape(host)));
        }
        if !path.is_empty() && path != "/" {
            data.push_str(&format!(" android:pathPrefix=\"{}\"", xml_escape(&path)));
        }
        let verify = if scheme == "https" { " android:autoVerify=\"true\"" } else { "" };
        links.push_str(&format!(
            "            <intent-filter{verify}>\n                <action android:name=\"android.intent.action.VIEW\" />\n                <category android:name=\"android.intent.category.DEFAULT\" />\n                <category android:name=\"android.intent.category.BROWSABLE\" />\n                <data {data} />\n            </intent-filter>\n"
        ));
    }
    let base = format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<!-- Gerado pelo aylis. A AylisActivity (uma NativeActivity com o teclado completo) carrega lib{package}.so e chama android_main. -->
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="{id}"
    android:versionCode="{version_code}"
    android:versionName="{version}">

    <uses-sdk android:minSdkVersion="{min_sdk}" android:targetSdkVersion="{target_sdk}" />
{permissions}
    <application
        android:label="{label}"{icon}
        android:hasCode="true"
        android:theme="{theme}">
        <activity
            android:name="dev.aylis.AylisActivity"
            android:exported="true"{orientation}{keep_on}{single}
            android:configChanges="orientation|screenSize|screenLayout|smallestScreenSize|keyboard|keyboardHidden|navigation|uiMode|density"
            android:windowSoftInputMode="adjustResize|stateAlwaysHidden">
            <meta-data android:name="android.app.lib_name" android:value="{package}" />
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
{links}        </activity>
{provider}    </application>
</manifest>
"#,
        id = project.identifier(),
        version = project.version(),
        label = xml_escape(project.app_name()),
    );
    match std::fs::read_to_string(project.file(ANDROID_MANIFEST_EXTRA)) {
        Ok(extra) => merge_manifest_extra(&base, &extra),
        Err(_) => Ok(base),
    }
}

/// Mescla o XML a mais (`android/manifest-extra.xml`): um `<manifest>` cujos filhos entram no
/// gerado; os de dentro de um `<application>` entram na aplicação. Confere se é XML válido.
pub fn merge_manifest_extra(base: &str, extra: &str) -> Result<String, String> {
    let doc = roxmltree::Document::parse(extra).map_err(|e| format!("{ANDROID_MANIFEST_EXTRA}: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "manifest" {
        return Err(format!("{ANDROID_MANIFEST_EXTRA}: a raiz deve ser <manifest>"));
    }
    let text = |node: roxmltree::Node| extra[node.range()].to_string();
    let (mut top, mut app) = (String::new(), String::new());
    for child in root.children().filter(|c| c.is_element()) {
        if child.tag_name().name() == "application" {
            for inner in child.children().filter(|c| c.is_element()) {
                app.push_str(&format!("        {}\n", text(inner)));
            }
        } else {
            top.push_str(&format!("    {}\n", text(child)));
        }
    }
    let mut out = base.to_string();
    if !app.is_empty() {
        let at = out.rfind("    </application>").ok_or("manifesto sem </application>")?;
        out.insert_str(at, &format!("        <!-- de {ANDROID_MANIFEST_EXTRA} -->\n{app}"));
    }
    if !top.is_empty() {
        let at = out.find("    <application").ok_or("manifesto sem <application>")?;
        out.insert_str(at, &format!("    <!-- de {ANDROID_MANIFEST_EXTRA} -->\n{top}"));
    }
    roxmltree::Document::parse(&out).map_err(|e| format!("o manifesto mesclado não é XML válido: {e}"))?;
    Ok(out)
}

/// O ícone do projeto em `res/`: os 5 tamanhos e o adaptativo (a cor de fundo do
/// `icon_background`, ou a da borda da imagem). `false` se não tiver.
fn android_icon(project: &Project, work: &Path) -> Result<bool, String> {
    if project.publish.icon.is_empty() {
        return Ok(false);
    }
    let icon = crate::icons::Icon::open(&project.file(&project.publish.icon))?;
    let background = Color::from_hex(&project.publish.icon_background).map(|c| [c.r, c.g, c.b]);
    crate::icons::android(&icon, &work.join("res"), background)?;
    Ok(true)
}

/// O AAB (Android App Bundle, o formato da Play Store): os recursos em protobuf
/// (`aapt2 --proto-format`), o módulo `base` montado à mão, o `bundletool` e a assinatura
/// com o `jarsigner`.
#[allow(clippy::too_many_arguments)]
fn android_bundle(
    project: &Project,
    tools: &AndroidTools,
    work: &Path,
    out: &Path,
    has_icon: bool,
    manifest: &Path,
    (keystore, alias, store_pass, key_pass): (&Path, &str, &str, &str),
    developer_key: bool,
    control: &Control,
    sink: Sink,
) -> Result<Published, String> {
    let bundletool = bundletool().ok_or("bundletool não encontrado (Ferramentas → Verificar ambiente baixa)")?;
    sink(Event::Step("Montando o AAB…".into()));
    let aapt2 = tools.build_tools.join(exe("aapt2"));
    let proto = work.join("proto.apk");
    let mut link = Command::new(&aapt2);
    link.arg("link").arg("--proto-format").arg("-o").arg(&proto).arg("--manifest").arg(manifest).arg("-I").arg(&tools.platform_jar);
    if has_icon {
        link.arg("-R").arg(work.join("res.zip")).arg("--auto-add-overlay");
    }
    run_tool(&mut link, control, sink, LineKind::Tool)?;
    // O módulo: manifest/, dex/, lib/, res/ e resources.pb.
    let module = work.join("base");
    std::fs::create_dir_all(&module).map_err(|e| e.to_string())?;
    let jar = tools.java.join(exe("jar"));
    run_tool(Command::new(&jar).arg("--extract").arg("--file").arg(&proto).current_dir(&module), control, sink, LineKind::Tool)?;
    std::fs::create_dir_all(module.join("manifest")).map_err(|e| e.to_string())?;
    std::fs::rename(module.join("AndroidManifest.xml"), module.join("manifest/AndroidManifest.xml")).map_err(|e| format!("manifesto: {e}"))?;
    std::fs::create_dir_all(module.join("dex")).map_err(|e| e.to_string())?;
    std::fs::copy(work.join("dex/classes.dex"), module.join("dex/classes.dex")).map_err(|e| format!("classes.dex: {e}"))?;
    copy_dir(&work.join("lib"), &module.join("lib"))?;
    let base_zip = work.join("base.zip");
    run_tool(Command::new(&jar).arg("--create").arg("--no-manifest").arg("--file").arg(&base_zip).arg("-C").arg(&module).arg("."), control, sink, LineKind::Tool)?;
    let aab = out.join(format!("{}-{}.aab", file_name(project.app_name()), project.version()));
    let _ = std::fs::remove_file(&aab);
    run_tool(
        Command::new(tools.java.join(exe("java")))
            .arg("-jar")
            .arg(&bundletool)
            .arg("build-bundle")
            .arg(format!("--modules={}", base_zip.display()))
            .arg(format!("--output={}", aab.display())),
        control,
        sink,
        LineKind::Tool,
    )?;
    run_tool(
        Command::new(tools.java.join(exe("jarsigner")))
            .args(["-sigalg", "SHA256withRSA", "-digestalg", "SHA-256", "-keystore"])
            .arg(keystore)
            .args(["-storepass:env", "AYLIS_SIGN_STORE", "-keypass:env", "AYLIS_SIGN_KEY"])
            .arg(&aab)
            .arg(alias)
            .env("AYLIS_SIGN_STORE", store_pass)
            .env("AYLIS_SIGN_KEY", key_pass),
        control,
        sink,
        LineKind::Tool,
    )?;
    let _ = std::fs::remove_dir_all(work);
    sink(Event::Line(format!("{} ({})", aab.display(), size(&aab)), LineKind::Tool));
    if !developer_key {
        sink(Event::Line("Assinado com a chave de depuração: a Play Store recusa; configure a chave do desenvolvedor (Projeto → Opções).".into(), LineKind::Tool));
    }
    Ok(Published { main: aab, dir: out.to_path_buf() })
}

/// A chave de depuração do Android (criada na primeira vez, como o Android Studio faz).
fn debug_keystore(tools: &AndroidTools, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from).ok_or("pasta do usuário")?;
    let keystore = home.join(".android/debug.keystore");
    if !keystore.is_file() {
        std::fs::create_dir_all(keystore.parent().expect("tem pai")).map_err(|e| e.to_string())?;
        run_tool(
            Command::new(tools.java.join(exe("keytool")))
                .args(["-genkeypair", "-keystore"])
                .arg(&keystore)
                .args(["-storepass", "android", "-alias", "androiddebugkey", "-keypass", "android", "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000"])
                .args(["-dname", "CN=Android Debug,O=Android,C=US"]),
            control,
            sink,
            LineKind::Tool,
        )?;
    }
    Ok(keystore)
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

// ---------------------------------------------------------------------------
// Web

/// O `Cargo.lock` que vale para o crate em `dir`: o dele ou o do workspace acima.
fn cargo_lock_of(dir: &Path) -> Option<PathBuf> {
    dir.ancestors().map(|d| d.join("Cargo.lock")).find(|p| p.is_file())
}

/// O `wasm-bindgen` da mesma versão que o projeto usou: o formato do `.wasm` muda a cada
/// versão, e um projeto novo resolve a mais recente. A do PATH, se for igual; senão uma
/// instalada pelo aylis (uma vez por versão) na pasta de ferramentas dele.
fn wasm_bindgen_tool(crate_dir: &Path, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let wanted = cargo_lock_of(crate_dir).and_then(|lock| env::lock_version(&lock, "wasm-bindgen"));
    let Some(wanted) = wanted else { return Ok(PathBuf::from("wasm-bindgen")) };
    let installed = Command::new("wasm-bindgen")
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .and_then(|v| v.split_whitespace().nth(1).map(str::to_string));
    if installed.as_deref() == Some(wanted.as_str()) {
        return Ok(PathBuf::from("wasm-bindgen"));
    }
    let root = crate::dap::tools_dir().ok_or("sem pasta de ferramentas (LOCALAPPDATA/HOME)")?.join(format!("wasm-bindgen-{wanted}"));
    let tool = root.join("bin").join(exe("wasm-bindgen"));
    if !tool.is_file() {
        sink(Event::Step(format!("Instalando o wasm-bindgen {wanted}, a versão que o projeto usa (uma vez só)…")));
        run_tool(
            Command::new("cargo").args(["install", "wasm-bindgen-cli", "--version", &wanted, "--locked", "--root"]).arg(&root),
            control,
            sink,
            LineKind::Tool,
        )?;
    }
    if tool.is_file() { Ok(tool) } else { Err(format!("o wasm-bindgen {wanted} não ficou em {}", tool.display())) }
}

/// O perfil de release das compilações para o navegador: o wasm é baixado (no celular, pela
/// rede móvel) e compilado pelo navegador a cada visita nova, então o tamanho pesa mais que
/// alguns por cento de velocidade. LTO com uma unidade só tira o código que nenhum form usa,
/// `opt-level = "s"` otimiza para tamanho e `strip` tira os nomes das funções (a seção `name`,
/// só para depuração: 1,4 MB em cada wasm; a mensagem de um pânico continua com o arquivo e a
/// linha). Medido na família Standard das demonstrações: 6,6 → 3,7 MB (1,91 → 1,35 MB
/// comprimido); veja `medicoes/web_wasm.json`. Pelas variáveis do cargo, valendo também para
/// os projetos de fora (o `Cargo.toml` deles não muda) e sem mexer no release do desktop.
const WEB_RELEASE: [(&str, &str); 4] = [
    ("CARGO_PROFILE_RELEASE_LTO", "fat"),
    ("CARGO_PROFILE_RELEASE_CODEGEN_UNITS", "1"),
    ("CARGO_PROFILE_RELEASE_OPT_LEVEL", "s"),
    ("CARGO_PROFILE_RELEASE_STRIP", "symbols"),
];

/// [`WEB_RELEASE`] no formato do [`cargo`].
fn web_release_env<'a>() -> Vec<(&'a str, &'a Path)> {
    WEB_RELEASE.iter().map(|(k, v)| (*k, Path::new(*v))).collect()
}

/// Copia a pasta `from` (com as subpastas) para `to`; devolve quantos arquivos.
fn copy_tree(from: &Path, to: &Path) -> Result<usize, String> {
    let mut count = 0;
    let Ok(entries) = std::fs::read_dir(from) else { return Ok(0) };
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for e in entries.flatten() {
        let (path, name) = (e.path(), e.file_name());
        if path.is_dir() {
            count += copy_tree(&path, &to.join(&name))?;
        } else {
            std::fs::copy(&path, to.join(&name)).map_err(|e| format!("{}: {e}", path.display()))?;
            count += 1;
        }
    }
    Ok(count)
}

fn web(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    sink(Event::Step("Compilando para WebAssembly…".into()));
    // O `.wasm` e o que o wasm-bindgen gera levam o nome da biblioteca (com `_`).
    let package = project.lib_name();
    let mut args = vec!["rustc", "--lib", "--crate-type", "cdylib", "--target", "wasm32-unknown-unknown"];
    if !options.debug {
        args.push("--release");
    }
    let features = options.features.join(",");
    if !features.is_empty() {
        args.extend(["--features", features.as_str()]);
    }
    let crate_dir = options.crate_dir.clone().unwrap_or_else(|| project.code_dir());
    let envs = if options.debug { Vec::new() } else { web_release_env() };
    let built = cargo("cargo", &args, &crate_dir, &envs, control, sink)?;
    let wasm = built
        .artifacts
        .iter()
        .flat_map(|a| a.filenames.iter())
        .find(|f| f.extension().is_some_and(|e| e == "wasm"))
        .cloned()
        .unwrap_or_else(|| crate::shared_target_dir().join("wasm32-unknown-unknown").join(profile(options)).join(format!("{package}.wasm")));
    let bindgen = wasm_bindgen_tool(&crate_dir, control, sink)?;
    sink(Event::Step("Gerando o pacote web (wasm-bindgen)…".into()));
    run_tool(
        Command::new(&bindgen).args(["--target", "web", "--no-typescript", "--out-dir"]).arg(out.join("pkg")).arg(&wasm),
        control,
        sink,
        LineKind::Tool,
    )?;
    // O ícone da aba (o `.ico` com 16/32/48 e o PNG) e o da tela inicial do celular.
    let mut favicon = String::new();
    if !project.publish.icon.is_empty() {
        let icon = crate::icons::Icon::open(&project.file(&project.publish.icon))?;
        crate::icons::web(&icon, out)?;
        favicon = WEB_ICON_LINKS.into();
    }
    let (js, wasm_file) = cache_web_page(out, &package)?;
    let preload = web_preload(&js, &wasm_file);
    let index = out.join("index.html");
    let html = format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{title}</title>{favicon}{preload}
  <style>
    html, body {{ margin: 0; height: 100%; overflow: hidden; background: #f3f4f6; }}
    @media (prefers-color-scheme: dark) {{ html, body {{ background: #111; }} }}
    /* O form ocupa a janela do navegador (como no celular). */
    canvas {{ display: block; outline: none; width: 100vw !important; height: 100vh !important; }}
  </style>
</head>
<body>
  <!-- Gerado pelo Aylis. Sirva esta pasta com qualquer servidor web (o .wasm não abre direto do disco). -->
  <script type="module">
    import init from "./pkg/{js}";
    const wasm = await init({{ module_or_path: "./pkg/{wasm_file}" }});
    wasm.aylis_start();
    {sw}
  </script>
</body>
</html>
"#,
        title = xml_escape(project.app_name()),
        sw = REGISTER_SERVICE_WORKER,
    );
    std::fs::write(&index, html).map_err(|e| e.to_string())?;
    // As pastas que ficaram fora do wasm (`publish.web_on_demand`): ao lado da página, onde o
    // `Ui::load_asset` do app as procura.
    for folder in aylis_build::web_on_demand(&project.dir()) {
        let (from, to) = (project.file(&folder), out.join(&folder));
        let copied = copy_tree(&from, &to)?;
        sink(Event::Line(format!("{folder}: {copied} arquivo(s) ao lado da página (baixados sob demanda)"), LineKind::Tool));
    }
    let wasm_out = out.join("pkg").join(&wasm_file);
    sink(Event::Line(format!("{} ({} de wasm)", out.display(), size(&wasm_out)), LineKind::Tool));
    Ok(Published { main: index, dir: out.to_path_buf() })
}

/// A IDE lite no navegador (o "Experimentar" da página do aylis): compila o `aylis-ide-web`
/// para WebAssembly e grava em `out` a página que a carrega (`index.html` e `pkg/`).
pub fn ide_web(out: &Path, control: &Control, sink: Sink) -> Result<PathBuf, String> {
    let root = crate::aylis_root();
    let crate_dir = root.join("crates").join("aylis-ide-web");
    sink(Event::Step("Compilando a IDE lite para WebAssembly…".into()));
    let args = ["rustc", "--lib", "--crate-type", "cdylib", "--target", "wasm32-unknown-unknown", "--release"];
    let built = cargo("cargo", &args, &crate_dir, &web_release_env(), control, sink)?;
    let wasm = built
        .artifacts
        .iter()
        .flat_map(|a| a.filenames.iter())
        .find(|f| f.extension().is_some_and(|e| e == "wasm"))
        .cloned()
        .ok_or("o cargo não entregou o .wasm da IDE")?;
    let bindgen = wasm_bindgen_tool(&crate_dir, control, sink)?;
    sink(Event::Step("Gerando o pacote web (wasm-bindgen)…".into()));
    run_tool(Command::new(&bindgen).args(["--target", "web", "--no-typescript", "--out-dir"]).arg(out.join("pkg")).arg(&wasm), control, sink, LineKind::Tool)?;
    let (js, wasm_file) = cache_web_page(out, "aylis_ide_web")?;
    let preload = web_preload(&js, &wasm_file);
    // O ícone da aba: o da IDE de desktop.
    let favicon = match std::fs::copy(root.join("crates").join("aylis-ide").join("resources").join("aylis-ide.ico"), out.join("favicon.ico")) {
        Ok(_) => "\n  <link rel=\"icon\" href=\"favicon.ico\" sizes=\"any\">",
        Err(_) => "",
    };
    let index = out.join("index.html");
    let html = format!(
        r#"<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Aylis — a IDE no navegador</title>{favicon}{preload}
  <style>
    html, body {{ margin: 0; height: 100%; overflow: hidden; background: #1e1f22; color: #c9ccd3; font: 15px system-ui, sans-serif; }}
    canvas {{ display: block; outline: none; width: 100vw !important; height: 100vh !important; }}
    #carregando {{ position: fixed; inset: 0; display: grid; place-items: center; }}
  </style>
</head>
<body>
  <!-- Gerado pelo aylis-tool ide-web. Sirva esta pasta com qualquer servidor web. -->
  <div id="carregando">Carregando a IDE do Aylis…</div>
  <script type="module">
    import init from "./pkg/{js}";
    const wasm = await init({{ module_or_path: "./pkg/{wasm_file}" }});
    document.getElementById("carregando").remove();
    wasm.aylis_ide_start();
    {sw}
  </script>
</body>
</html>
"#,
        sw = REGISTER_SERVICE_WORKER,
    );
    std::fs::write(&index, html).map_err(|e| e.to_string())?;
    let wasm_out = out.join("pkg").join(&wasm_file);
    sink(Event::Line(format!("{} ({} de wasm)", out.display(), size(&wasm_out)), LineKind::Tool));
    Ok(index)
}

/// Uma família das demonstrações: a categoria da paleta, a pasta dela (`demos/<pasta>/`) e as
/// features do `aylis-demos` que as classes dela pedem.
pub struct DemoFamily {
    pub category: String,
    pub folder: String,
    pub features: Vec<&'static str>,
    pub classes: Vec<String>,
}

/// As famílias das demonstrações (as categorias da paleta com alguma classe que roda no
/// navegador), na ordem em que aparecem no `aylis::classes`.
pub fn demo_families() -> Vec<DemoFamily> {
    let facade = std::fs::read_to_string(crate::aylis_root().join("crates").join("aylis").join("src").join("lib.rs")).unwrap_or_default();
    let mut families: Vec<DemoFamily> = Vec::new();
    for (class, category) in aylis_build::class_categories(&facade) {
        if !aylis_build::demo_on_web(class) {
            continue;
        }
        let at = match families.iter().position(|f| f.category == category) {
            Some(i) => i,
            None => {
                families.push(DemoFamily { category: category.to_string(), folder: demo_folder(category), features: Vec::new(), classes: Vec::new() });
                families.len() - 1
            }
        };
        let family = &mut families[at];
        family.classes.push(class.to_string());
        if let Some(f) = aylis_build::demo_feature(class).filter(|f| !family.features.contains(f)) {
            family.features.push(f);
        }
    }
    families
}

/// A pasta de uma família: a categoria em minúsculas, com `-` no lugar dos espaços
/// ("Data Controls" → `data-controls`). A documentação monta o mesmo caminho.
pub fn demo_folder(category: &str) -> String {
    category.trim().to_lowercase().replace(' ', "-")
}

/// Os componentes de verdade da documentação: um wasm por família ([`demo_families`]), cada
/// um em `out/<pasta>/` com a página que o carrega (`index.html?class=Button&theme=dark`).
/// `only`: só as famílias com esses nomes (a categoria ou a pasta).
pub fn demos(out: &Path, only: &[String], control: &Control, sink: Sink) -> Result<Vec<PathBuf>, String> {
    let crate_dir = crate::aylis_root().join("crates").join("aylis-demos");
    let bindgen = wasm_bindgen_tool(&crate_dir, control, sink)?;
    let mut pages = Vec::new();
    let families = demo_families();
    for family in families.iter().filter(|f| only.is_empty() || only.iter().any(|o| o.eq_ignore_ascii_case(&f.category) || *o == f.folder)) {
        sink(Event::Step(format!("Compilando a família {} ({} componentes)…", family.category, family.classes.len())));
        let features = family.features.join(",");
        let mut args = vec!["rustc", "--lib", "--crate-type", "cdylib", "--target", "wasm32-unknown-unknown", "--release"];
        if !features.is_empty() {
            args.extend(["--features", features.as_str()]);
        }
        let mut envs = web_release_env();
        envs.push(("AYLIS_DEMO_FAMILY", Path::new(&family.category)));
        let built = cargo("cargo", &args, &crate_dir, &envs, control, sink)?;
        let wasm = built
            .artifacts
            .iter()
            .flat_map(|a| a.filenames.iter())
            .find(|f| f.extension().is_some_and(|e| e == "wasm"))
            .cloned()
            .ok_or("o cargo não entregou o .wasm das demonstrações")?;
        let dir = out.join(&family.folder);
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        run_tool(Command::new(&bindgen).args(["--target", "web", "--no-typescript", "--out-dir"]).arg(dir.join("pkg")).arg(&wasm), control, sink, LineKind::Tool)?;
        let (js, wasm_file) = cache_web_page(&dir, "aylis_demos")?;
        let preload = web_preload(&js, &wasm_file);
        let html = format!(
            r#"<!doctype html>
<html>
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>Aylis — {category}</title>{preload}
  <style>
    html, body {{ margin: 0; height: 100%; overflow: hidden; background: var(--bg, #f3f4f6); color: #555; font: 14px system-ui, sans-serif; }}
    html.dark, html.dark body {{ background: var(--bg, #1e1f24); color: #9aa0ad; }}
    canvas {{ display: block; outline: none; width: 100vw !important; height: 100vh !important; }}
    /* O skeleton até o componente desenhar: o mesmo do `WebView` com `skeleton` (a barra e o
       bloco, nas mesmas medidas e no mesmo tom), para a troca do canvas para o `<iframe>` não
       aparecer; aqui com um brilho passando (só CSS). */
    #carregando {{ position: fixed; inset: 0; z-index: 1; box-sizing: border-box; padding: clamp(8px, 8vmin, 24px); display: flex; flex-direction: column; gap: 14px; --osso: rgba(17,24,39,.07); --luz: rgba(17,24,39,.13); }}
    html.dark #carregando {{ --osso: rgba(230,232,239,.07); --luz: rgba(230,232,239,.13); }}
    #carregando b, #carregando i {{ display: block; background: linear-gradient(100deg, var(--osso) 30%, var(--luz) 50%, var(--osso) 70%); background-size: 200% 100%; animation: brilho 1.4s linear infinite; }}
    #carregando b {{ width: 45%; height: 14px; border-radius: 7px; }}
    #carregando i {{ flex: 1; border-radius: 10px; }}
    @keyframes brilho {{ from {{ background-position: 100% 0; }} to {{ background-position: -100% 0; }} }}
    @media (prefers-reduced-motion: reduce) {{ #carregando b, #carregando i {{ animation: none; }} }}
  </style>
  <script>
    // O tema e o fundo da página em volta (`bg`), antes do wasm chegar; com `fill=1` (o
    // componente como parte da página, o lingote do topo), o fundo da página.
    const q = new URLSearchParams(location.search);
    if (q.get("theme") !== "light") document.documentElement.classList.add("dark");
    const bg = q.get("bg");
    if (/^[0-9a-fA-F]{{6}}$/.test(bg || "")) document.documentElement.style.setProperty("--bg", '#' + bg);
    if (q.get("fill") === "1") document.documentElement.classList.add("fill");
  </script>
</head>
<body>
  <!-- Gerado pelo aylis-tool demos: a família {category} de componentes de verdade. -->
  <div id="carregando" role="progressbar" aria-label="Carregando"><b></b><i></i></div>
  <script type="module">
    import init from "./pkg/{js}";
    const wasm = await init({{ module_or_path: "./pkg/{wasm_file}" }});
    wasm.aylis_demo_start();
    // Sai depois do primeiro quadro do componente (antes, ficaria um instante só o fundo).
    requestAnimationFrame(() => requestAnimationFrame(() => document.getElementById("carregando").remove()));
    {sw}
  </script>
</body>
</html>
"#,
            category = xml_escape(&family.category),
            sw = REGISTER_SERVICE_WORKER,
        );
        let index = dir.join("index.html");
        std::fs::write(&index, html).map_err(|e| e.to_string())?;
        sink(Event::Line(format!("{} ({} de wasm)", dir.display(), size(&dir.join("pkg").join(&wasm_file))), LineKind::Tool));
        pages.push(index);
    }
    Ok(pages)
}

/// O service worker das páginas web: o `.js` e o `.wasm` (com o hash do conteúdo no nome)
/// saem do cache do navegador, sem perguntar ao servidor; o resto (o `index.html`, pequeno)
/// pergunta primeiro e cai no cache sem rede. Uma publicação nova muda o `index.html`, que
/// aponta para os nomes novos: só eles são baixados. Cada pasta (a página, a `ide/`) tem o
/// seu cache.
///
/// A página, o `.js` e o `.wasm` entram no cache já na instalação (`@FILES@`): a primeira
/// visita carrega tudo antes de o service worker existir, e sem isso a página nunca ia para o
/// cache (sem servidor, o F5 dava `ERR_FAILED`). O cache antigo só sai depois de o novo estar
/// completo, e a navegação acha a página guardada com query (`?class=Button`), com o
/// `index.html` no fim ou sem a barra final.
const SERVICE_WORKER: &str = r#"// Gerado pelo Aylis: guarda a página no navegador para abrir rápido (e sem rede).
const SCOPE = self.registration.scope;
const PREFIX = "aylis:" + SCOPE + ":";
const CACHE = PREFIX + "@VERSION@";
// A página (a pasta, com a barra no fim) e o que ela carrega antes de desenhar.
const PRECACHE = ["./", @FILES@];
// Com o hash no nome: o conteúdo nunca muda.
const IMMUTABLE = /-[0-9a-f]{10}\.(js|wasm)$/;

// A resposta sem a marca de redirecionamento: o navegador recusa uma resposta redirecionada
// para uma navegação (o ERR_FAILED).
async function clean(response) {
  if (!response.redirected) return response;
  return new Response(await response.blob(), { status: response.status, statusText: response.statusText, headers: response.headers });
}

// A chave de uma navegação: sem a query e, na página da pasta, sem o `index.html`.
function pageKey(url) {
  const key = new URL(url.href);
  key.search = "";
  key.hash = "";
  if (key.pathname.endsWith("/index.html")) key.pathname = key.pathname.slice(0, -"index.html".length);
  return key.href;
}

self.addEventListener("install", (event) => {
  // Sem rede (ou com um arquivo faltando) a instalação falha e o service worker anterior,
  // com o cache dele, continua valendo.
  event.waitUntil((async () => {
    const cache = await caches.open(CACHE);
    for (const file of PRECACHE) {
      const url = new URL(file, SCOPE).href;
      const response = await fetch(new Request(url, { cache: "reload" }));
      if (!response.ok) throw new Error(url + ": " + response.status);
      await cache.put(url, await clean(response));
    }
    await self.skipWaiting();
  })());
});

self.addEventListener("activate", (event) => {
  event.waitUntil((async () => {
    const cache = await caches.open(CACHE);
    for (const key of await caches.keys()) {
      if (!key.startsWith(PREFIX) || key === CACHE) continue;
      // O que a página baixou depois (fontes, imagens, outras páginas) passa para o cache
      // novo, para continuar abrindo sem rede; o `.js` e o `.wasm` antigos não servem mais.
      const old = await caches.open(key);
      for (const request of await old.keys()) {
        if (IMMUTABLE.test(new URL(request.url).pathname) || (await cache.match(request))) continue;
        const response = await old.match(request);
        if (response) await cache.put(request, response);
      }
      await caches.delete(key);
    }
    await self.clients.claim();
  })());
});

self.addEventListener("fetch", (event) => {
  const request = event.request;
  const url = new URL(request.url);
  if (request.method !== "GET" || url.origin !== location.origin) return;
  const navigate = request.mode === "navigate";
  const key = navigate ? pageKey(url) : request;
  event.respondWith((async () => {
    const cache = await caches.open(CACHE);
    if (IMMUTABLE.test(url.pathname)) {
      const hit = await cache.match(request);
      if (hit) return hit;
    }
    try {
      const response = await fetch(request);
      if (response.ok && response.type === "basic") {
        const copy = await clean(response.clone());
        event.waitUntil(cache.put(key, copy));
      }
      return response;
    } catch (error) {
      // Sem rede: a cópia guardada (deste cache ou, na troca de versão, de outro).
      const hit = (await cache.match(key)) || (await caches.match(key)) || (await caches.match(request, { ignoreSearch: true }));
      if (hit) return hit;
      // `/ide` sem a barra: o servidor redirecionaria para `/ide/`; sem ele, quem redireciona
      // é aqui, se a pasta estiver guardada.
      if (navigate && !url.pathname.endsWith("/") && !url.pathname.split("/").pop().includes(".")) {
        const folder = new URL(url.href);
        folder.pathname += "/";
        if (await caches.match(pageKey(folder))) return Response.redirect(folder.href, 302);
      }
      throw error;
    }
  })());
});

// Web Push (o componente PushNotifications): a mensagem vira uma linha para a página
// ("message\tid\ttítulo\ttexto\tdados JSON"). Com a página na frente, quem decide mostrar é
// ela; senão, a notificação aparece aqui (o navegador exige).
const field = (text) => String(text ?? "").replace(/[\t\r\n]/g, " ");
function pushLine(payload) {
  let p = {};
  try { p = JSON.parse(payload); } catch (_) { p = { body: payload }; }
  if (typeof p !== "object" || p === null) p = { body: String(payload) };
  const n = p.notification || {};
  const data = p.data && typeof p.data === "object" ? p.data : {};
  return [field(p.id), field(p.title ?? n.title), field(p.body ?? n.body), JSON.stringify(data)].join("\t");
}

self.addEventListener("push", (event) => {
  const line = pushLine(event.data ? event.data.text() : "");
  event.waitUntil((async () => {
    const windows = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
    for (const w of windows) w.postMessage({ aylis_push: "message\t" + line });
    if (windows.some((w) => w.focused || w.visibilityState === "visible")) return;
    const [, title, body] = line.split("\t");
    await self.registration.showNotification(title || self.registration.scope, { body, data: { aylis_push: line } });
  })());
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const line = (event.notification.data && event.notification.data.aylis_push) || "";
  event.waitUntil((async () => {
    const windows = await self.clients.matchAll({ type: "window", includeUncontrolled: true });
    if (windows.length) {
      const w = windows[0];
      w.postMessage({ aylis_push: "opened\t" + line });
      if ("focus" in w) await w.focus();
    } else {
      await self.clients.openWindow(self.registration.scope + "?aylis_push=" + encodeURIComponent(line));
    }
  })());
});
"#;

/// Deixa a página web rápida de abrir de novo: põe o hash do conteúdo no nome do `.js` e do
/// `.wasm` (só mudam de nome quando mudam), apaga os de publicações anteriores e grava o
/// `sw.js` ([`SERVICE_WORKER`]). Devolve os nomes novos (em `pkg/`).
fn cache_web_page(out: &Path, package: &str) -> Result<(String, String), String> {
    use sha2::{Digest, Sha256};
    let pkg = out.join("pkg");
    let (js, wasm) = (pkg.join(format!("{package}.js")), pkg.join(format!("{package}_bg.wasm")));
    let mut hasher = Sha256::new();
    hasher.update(std::fs::read(&wasm).map_err(|e| format!("{}: {e}", wasm.display()))?);
    hasher.update(std::fs::read(&js).map_err(|e| format!("{}: {e}", js.display()))?);
    let hash: String = hasher.finalize().iter().take(5).map(|b| format!("{b:02x}")).collect();
    let (js_name, wasm_name) = (format!("{package}-{hash}.js"), format!("{package}_bg-{hash}.wasm"));
    if let Ok(entries) = std::fs::read_dir(&pkg) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let old = (name.starts_with(&format!("{package}-")) && name.ends_with(".js")) || (name.starts_with(&format!("{package}_bg-")) && name.ends_with(".wasm"));
            if old {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    std::fs::rename(&js, pkg.join(&js_name)).map_err(|e| e.to_string())?;
    std::fs::rename(&wasm, pkg.join(&wasm_name)).map_err(|e| e.to_string())?;
    std::fs::write(out.join("sw.js"), service_worker(&hash, &js_name, &wasm_name)).map_err(|e| e.to_string())?;
    Ok((js_name, wasm_name))
}

/// O texto do `sw.js` desta publicação: a versão do cache e o que entra nele na instalação.
fn service_worker(hash: &str, js: &str, wasm: &str) -> String {
    SERVICE_WORKER.replace("@VERSION@", hash).replace("@FILES@", &format!("\"./pkg/{js}\", \"./pkg/{wasm}\""))
}

/// O ícone da aba do navegador e o da tela inicial do celular ([`crate::icons::web`]).
const WEB_ICON_LINKS: &str = "\n  <link rel=\"icon\" href=\"favicon.ico\" sizes=\"any\">\n  <link rel=\"icon\" type=\"image/png\" href=\"icon.png\">\n  <link rel=\"apple-touch-icon\" href=\"icon-192.png\">";

/// As linhas do `<head>` que começam a baixar o `.js` e o `.wasm` junto com a página.
fn web_preload(js: &str, wasm: &str) -> String {
    format!("\n  <link rel=\"modulepreload\" href=\"./pkg/{js}\">\n  <link rel=\"preload\" href=\"./pkg/{wasm}\" as=\"fetch\" type=\"application/wasm\" crossorigin>")
}

/// Liga o service worker (só em https ou no localhost; fora deles, o navegador ignora).
const REGISTER_SERVICE_WORKER: &str = r#"if ("serviceWorker" in navigator) navigator.serviceWorker.register("sw.js").catch(() => {});"#;

// ---------------------------------------------------------------------------
// iOS

fn ios(project: &Project, options: &Options, out: &Path, control: &Control, sink: Sink) -> Result<Published, String> {
    if !cfg!(target_os = "macos") {
        return Err("o app de iOS só é gerado num Mac (o Xcode é obrigatório)".into());
    }
    let device = options.ios_device;
    let push = aylis_build::used_classes(&project.dir().join("forms")).iter().any(|c| c == "PushNotifications");
    // O iPhone: o certificado e o perfil antes de compilar (sem eles, não adianta esperar). Com
    // `--no-sign` (`unsigned`), o `.ipa` sai sem a assinatura da Apple, para outra ferramenta
    // assinar com o Apple ID de quem instala (o Sideloadly; a máquina macOS do GitHub, que não
    // tem o certificado de ninguém).
    let unsigned = device && options.unsigned;
    let signing = if device && !unsigned {
        let s = crate::ios_device::signing(&project.identifier(), options.ios_udid.as_deref(), push)?;
        sink(Event::Line(format!("Assinatura: {} · perfil {} (vence em {})", s.identity.name, s.profile.name, s.profile.expires), LineKind::Tool));
        Some(s)
    } else {
        None
    };
    let triple = if device {
        "aarch64-apple-ios"
    } else if std::env::consts::ARCH == "aarch64" {
        "aarch64-apple-ios-sim"
    } else {
        "x86_64-apple-ios"
    };
    sink(Event::Step(format!("Compilando para iOS ({triple})…")));
    let package = project.bin_name();
    let mut args = vec!["build", "--bin", package.as_str(), "--target", triple];
    if !options.debug {
        args.push("--release");
    }
    let minimum = Path::new(crate::ios_device::MINIMUM_IOS);
    let built = cargo("cargo", &args, &project.code_dir(), &[("IPHONEOS_DEPLOYMENT_TARGET", minimum)], control, sink)?;
    let bin = built.artifacts.iter().find_map(|a| a.executable.clone()).ok_or("o cargo não informou o executável")?;
    let app = out.join(format!("{}.app", file_name(project.app_name())));
    // Sem restos de uma publicação anterior (a assinatura cobre tudo o que está no `.app`).
    let _ = std::fs::remove_dir_all(&app);
    std::fs::create_dir_all(&app).map_err(|e| e.to_string())?;
    std::fs::copy(&bin, app.join(&package)).map_err(|e| e.to_string())?;
    let icon = !project.publish.icon.is_empty();
    let plist = ios_info_plist(project, &package, device, icon, push);
    std::fs::write(app.join("Info.plist"), plist).map_err(|e| e.to_string())?;
    // O ícone: o catálogo do Xcode, compilado pelo `actool` para dentro do `.app` (o
    // `Assets.car`). Falhando, o app sai com o ícone padrão, e não sem app.
    if icon {
        let icon = crate::icons::Icon::open(&project.file(&project.publish.icon))?;
        let assets = out.join("Assets.xcassets");
        crate::icons::ios(&icon, &assets)?;
        let mut actool = Command::new("xcrun");
        actool
            .arg("actool")
            .arg(&assets)
            .arg("--compile")
            .arg(&app)
            .args(["--platform", if device { "iphoneos" } else { "iphonesimulator" }])
            .args(["--minimum-deployment-target", crate::ios_device::MINIMUM_IOS, "--app-icon", "AppIcon", "--target-device", "iphone", "--target-device", "ipad"])
            .arg("--output-partial-info-plist")
            .arg(out.join("actool-info.plist"));
        if let Err(e) = run_tool(&mut actool, control, sink, LineKind::Tool) {
            sink(Event::Line(format!("o ícone não foi compilado ({e}); o app fica com o ícone padrão"), LineKind::Tool));
        }
    }
    if unsigned {
        // Só a assinatura "ad hoc" (o selo do conteúdo): quem instala troca pela dele, com os
        // direitos do perfil dele.
        run_tool(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&app), control, sink, LineKind::Tool)?;
        let ipa = out.join(format!("{}.ipa", file_name(project.app_name())));
        crate::ios_device::write_ipa(&app, &package, &ipa)?;
        sink(Event::Line(format!("{} ({}; sem a assinatura da Apple: assine e instale com o Sideloadly e um Apple ID)", ipa.display(), size(&ipa)), LineKind::Tool));
        return Ok(Published { main: ipa, dir: out.to_path_buf() });
    }
    let Some(signing) = signing else {
        // O simulador aceita assinatura "ad hoc". O push (o `PushNotifications`): o direito
        // `aps-environment`, sem o qual o iOS recusa o registro.
        let mut sign = Command::new("codesign");
        sign.args(["--force", "--sign", "-"]);
        if push {
            let entitlements = out.join("entitlements.plist");
            std::fs::write(&entitlements, IOS_PUSH_ENTITLEMENTS).map_err(|e| e.to_string())?;
            sign.arg("--entitlements").arg(&entitlements);
        }
        run_tool(sign.arg(&app), control, sink, LineKind::Tool)?;
        sink(Event::Line(format!("{} (para o simulador; para o iPhone, publique com --device)", app.display()), LineKind::Tool));
        return Ok(Published { main: app, dir: out.to_path_buf() });
    };
    // O iPhone: o perfil dentro do `.app`, os direitos tirados dele e o certificado da máquina.
    sink(Event::Step("Assinando para o iPhone…".into()));
    std::fs::copy(&signing.profile.path, app.join("embedded.mobileprovision")).map_err(|e| e.to_string())?;
    let entitlements = out.join("entitlements.plist");
    std::fs::write(&entitlements, crate::ios_device::entitlements(&signing.profile, &project.identifier(), push)).map_err(|e| e.to_string())?;
    let mut sign = Command::new("codesign");
    sign.args(["--force", "--timestamp=none", "--generate-entitlement-der", "--sign", &signing.identity.sha1]).arg("--entitlements").arg(&entitlements).arg(&app);
    run_tool(&mut sign, control, sink, LineKind::Tool)?;
    let ipa = out.join(format!("{}.ipa", file_name(project.app_name())));
    crate::ios_device::write_ipa(&app, &package, &ipa)?;
    sink(Event::Line(format!("{} ({})", ipa.display(), size(&ipa)), LineKind::Tool));
    Ok(Published { main: app, dir: out.to_path_buf() })
}

/// O `Info.plist` do app de iOS: o simulador ou o iPhone (`device`), com o ícone do catálogo,
/// as orientações, as permissões e o push.
fn ios_info_plist(project: &Project, package: &str, device: bool, icon: bool, push: bool) -> String {
    let forms = project.dir().join("forms");
    let mut extra = ios_orientation_plist(project.orientation(), &form_orientations(project));
    extra += &ios_usage_plist(&device_needs(&forms), aylis_build::used_classes(&forms).iter().any(|c| c == "SaveDialog"));
    if push {
        extra += "  <key>UIBackgroundModes</key><array><string>remote-notification</string></array>\n";
    }
    // Os direitos do projeto (`publish.copyright`), como no `.exe`.
    if !project.publish.copyright.trim().is_empty() {
        extra += &format!("  <key>NSHumanReadableCopyright</key><string>{}</string>\n", xml_escape(project.publish.copyright.trim()));
    }
    if icon {
        extra += "  <key>CFBundleIconName</key><string>AppIcon</string>\n  <key>CFBundleIcons</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconName</key><string>AppIcon</string></dict></dict>\n  <key>CFBundleIcons~ipad</key><dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconName</key><string>AppIcon</string></dict></dict>\n";
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleExecutable</key><string>{package}</string>
  <key>CFBundleIdentifier</key><string>{id}</string>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundleDisplayName</key><string>{name}</string>
  <key>CFBundleShortVersionString</key><string>{version}</string>
  <key>CFBundleVersion</key><string>{version}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleSupportedPlatforms</key><array><string>{platform}</string></array>
  <key>MinimumOSVersion</key><string>{minimum}</string>
  <key>LSRequiresIPhoneOS</key><true/>
  <key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
  <key>UILaunchScreen</key><dict/>
  <key>UIRequiredDeviceCapabilities</key><array><string>arm64</string></array>
{extra}</dict>
</plist>
"#,
        id = project.identifier(),
        name = xml_escape(project.app_name()),
        // O iOS aceita só números na versão (a beta vai como a parte de antes do `-`).
        version = aylis_build::version_core(project.version()),
        platform = if device { "iPhoneOS" } else { "iPhoneSimulator" },
        minimum = crate::ios_device::MINIMUM_IOS,
    )
}

/// Os direitos do app de iOS com o `PushNotifications` (o APNs de desenvolvimento).
const IOS_PUSH_ENTITLEMENTS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>aps-environment</key><string>development</string>
</dict>
</plist>
"#;

// ---------------------------------------------------------------------------

/// Tamanho de um arquivo para mostrar (`3,4 MB`).
pub fn size(path: &Path) -> String {
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) as f64;
    if bytes >= 1024.0 * 1024.0 {
        format!("{:.1} MB", bytes / 1024.0 / 1024.0).replace('.', ",")
    } else {
        format!("{:.0} KB", bytes / 1024.0)
    }
}

/// Algum form do projeto liga o traçado de raios do 3D (`"ray_traced": true`).
pub fn uses_ray_tracing(project: &Project) -> bool {
    project.forms.iter().any(|f| {
        std::fs::read_to_string(project.dir().join(&f.file)).is_ok_and(|text| {
            let compact: String = text.chars().filter(|c| !c.is_whitespace()).collect();
            compact.contains("\"ray_traced\":true")
        })
    })
}

/// O compilador DXC (`dxcompiler.dll` e, se estiver junto, o `dxil.dll`) que o traçado de
/// raios do 3D precisa no Direct3D 12: o de `AYLIS_DXC`, o do Vulkan SDK ou o do Windows SDK
/// (o mais novo), na mesma ordem em que o 3D procura.
pub fn dxc_files() -> Vec<PathBuf> {
    const FILE: &str = "dxcompiler.dll";
    let env = std::env::var_os("AYLIS_DXC").map(PathBuf::from);
    let tools = crate::dap::tools_dir().map(|d| d.join("dxc/bin/x64").join(FILE));
    let vulkan = std::env::var_os("VULKAN_SDK").map(|d| PathBuf::from(d).join("Bin").join(FILE));
    let kits = std::env::var_os("ProgramFiles(x86)").and_then(|p| {
        let mut found: Vec<PathBuf> = std::fs::read_dir(PathBuf::from(p).join("Windows Kits/10/bin")).ok()?.flatten().map(|e| e.path().join("x64").join(FILE)).filter(|p| p.is_file()).collect();
        found.sort();
        found.pop()
    });
    let Some(dxc) = [env, tools, vulkan, kits].into_iter().flatten().find(|p| p.is_file()) else { return Vec::new() };
    let dxil = dxc.with_file_name("dxil.dll");
    if dxil.is_file() { vec![dxc, dxil] } else { vec![dxc] }
}

/// Converte os `.ts` de `dir` em `.js` (sem os tipos; os imports `./x.ts` viram `./x.js`) e marca
/// a pasta como módulo ES, com o Node 22.6+ desta máquina (`stripTypeScriptTypes`). Sem ele, o
/// erro, e o publicar mantém os `.ts`.
fn strip_typescript(dir: &Path, control: &Control, sink: Sink) -> Result<(), String> {
    const SCRIPT: &str = r#"import { stripTypeScriptTypes } from "node:module";
import fs from "node:fs";
import path from "node:path";
const walk = (d) => {
  for (const e of fs.readdirSync(d, { withFileTypes: true })) {
    const p = path.join(d, e.name);
    if (e.isDirectory()) walk(p);
    else if (p.endsWith(".ts") && !p.endsWith(".d.ts")) {
      let js = stripTypeScriptTypes(fs.readFileSync(p, "utf8"), { mode: "strip" });
      js = js.replace(/((?:from|import)\s*\(?\s*["'])(\.{1,2}\/[^"']+?)\.ts(["'])/g, "$1$2.js$3");
      fs.writeFileSync(p.slice(0, -3) + ".js", js);
      fs.unlinkSync(p);
    }
  }
};
walk(process.argv[1]);
fs.writeFileSync(path.join(process.argv[1], "package.json"), '{ "type": "module" }\n');
"#;
    let (node, _) = crate::hostlang::node()?;
    sink(Event::Step("Convertendo o TypeScript em JavaScript…".into()));
    let mut command = Command::new(node);
    command.args(["--no-warnings", "--input-type=module", "-e", SCRIPT]).arg(dir);
    crate::process::run_tool(&mut command, control, sink, LineKind::Tool)
}

/// O pacote do Linux do app (`crate::app_linux`, no formato de `publish.linux.installer`), com
/// a linha de como instalar nas mensagens.
fn linux_package(project: &Project, files: &[(String, PathBuf)], main: &str, out: &Path, sink: Sink) -> Result<PathBuf, String> {
    use aylis_project::LinuxInstaller;
    let kind = project.publish.linux.kind();
    let what = match kind {
        LinuxInstaller::Deb => ".deb",
        LinuxInstaller::Rpm => ".rpm",
        LinuxInstaller::AppImage => "AppImage",
        LinuxInstaller::Flatpak => "Flatpak",
    };
    sink(Event::Step(format!("Montando o pacote {what}…")));
    let package = crate::app_linux::build(project, files, main, out)?;
    let file = package.file_name().unwrap_or_default().to_string_lossy().to_string();
    let how = match kind {
        LinuxInstaller::Deb => format!("instale com: sudo apt install ./{file}"),
        LinuxInstaller::Rpm => format!("instale com: sudo dnf install ./{file}"),
        LinuxInstaller::AppImage => format!("rode com: chmod +x {file} && ./{file}"),
        LinuxInstaller::Flatpak => format!("instale com: flatpak install --user {file}"),
    };
    sink(Event::Line(format!("{} ({}; {how})", package.display(), size(&package)), LineKind::Tool));
    Ok(package)
}

/// Publicar sem instalador no Linux, com `publish.linux.menu_shortcut`: o atalho no menu deste
/// usuário apontando para o executável publicado. Uma falha só avisa (o app já foi publicado).
fn linux_menu_shortcut(project: &Project, exe: &Path, sink: Sink) {
    if !cfg!(target_os = "linux") || !project.publish.linux.menu_shortcut {
        return;
    }
    match crate::app_linux::user_shortcut(project, exe) {
        Ok(path) => sink(Event::Line(format!("Atalho no menu: {}", path.display()), LineKind::Tool)),
        Err(e) => sink(Event::Line(format!("⚠ o atalho no menu não foi gravado: {e}"), LineKind::Tool)),
    }
}

/// O cliente do protocolo no lugar do arquivo do projeto que só aponta para ele (o
/// `aylis_client.py` e o `aylis.ts` do `src` carregam `../../.aylis/sdk/clients/...`, que não
/// existe na pasta publicada): o app publicado em Python e em TypeScript terminava ao abrir,
/// em qualquer máquina (achado num Windows limpo em 20/11). `client`: o caminho em `clients/`.
fn bundle_client(project: &Project, client: &str, dest: &Path) -> Result<(), String> {
    let from = [project.dir().join(".aylis").join("sdk"), PathBuf::from(aylis_project::codegen::aylis_root())]
        .into_iter()
        .map(|root| root.join("clients").join(client))
        .find(|p| p.is_file())
        .ok_or_else(|| format!("o cliente do Aylis ({client}) não foi achado em <projeto>/.aylis/sdk/clients nem na instalação"))?;
    std::fs::copy(&from, dest).map(|_| ()).map_err(|e| format!("{}: {e}", from.display()))
}

/// O `+crt-static` (`publish.windows.static_crt`) com o Skia no Windows: o rust-skia não publica
/// o Skia já compilado com o runtime estático (nenhum `skia-binaries-*-static` na 0.153.3), então
/// o `skia-bindings` compila o Skia do código-fonte, o que pede o LLVM e demora. Sem o LLVM, a
/// publicação para antes de compilar, com o motivo e o que fazer; o Direct2D não tem isso.
pub fn static_crt_renderer(project: &Project) -> Result<(), String> {
    use aylis_project::render::{Platform, RenderChoice};
    if !cfg!(windows) || !project.publish.windows.static_crt || project.render().get(Platform::Windows) == RenderChoice::D2d {
        return Ok(());
    }
    let llvm = std::env::var_os("LIBCLANG_PATH").map(PathBuf::from).into_iter().chain([PathBuf::from("C:/Program Files/LLVM/bin")]).any(|d| d.join("clang-cl.exe").is_file() || d.join("libclang.dll").is_file());
    if llvm {
        return Ok(());
    }
    Err("o runtime do Visual C++ dentro do .exe (Projeto → Windows) com o Skia obriga a compilar o Skia do código-fonte, \
         porque não há o Skia pronto com o runtime estático, e isso pede o LLVM (clang-cl), que não foi achado. \
         Use o Direct2D no Windows (Projeto → Opções → Renderizador), instale o LLVM (demora na primeira compilação) \
         ou desligue a opção."
        .into())
}

/// O pacote de ferramenta com o runtime de versão fixa do WebView2 (o `.cab` da Microsoft,
/// x64), com versão e SHA-256 fixos no `resources/packages.lock.json`.
pub const WEBVIEW2_FIXED_PACKAGE: &str = "webview2-fixed";

/// Com `publish.windows.webview2 = fixed`, o runtime de versão fixa do WebView2 na pasta
/// `WebView2` ao lado do executável (o pacote [`WEBVIEW2_FIXED_PACKAGE`], instalado na primeira
/// vez); o app aponta o WebView2 para ela ao abrir. Devolve a pasta, que os instaladores levam
/// inteira. Com o do Windows (o padrão), nada.
fn webview2_fixed_runtime(project: &Project, dir: &Path, control: &Control, sink: Sink) -> Result<Option<PathBuf>, String> {
    if !cfg!(windows) || project.publish.windows.webview2_runtime() != aylis_project::WebView2Runtime::Fixed {
        return Ok(None);
    }
    let runtime = match crate::toolpacks::installed_dir(WEBVIEW2_FIXED_PACKAGE) {
        Some(found) => found,
        // O pacote entra no manifesto com o SHA-256 fixado; até lá, quem quer a versão fixa
        // extrai o `.cab` da Microsoft na pasta ao lado do executável.
        None if crate::toolpacks::Manifest::embedded().package(WEBVIEW2_FIXED_PACKAGE).is_none() => {
            return Err(format!(
                "o runtime de versão fixa do WebView2 ainda não está nos pacotes de ferramentas desta versão do Aylis. Use o do Windows \
                 (Projeto → Windows → WebView2) ou extraia o .cab da Microsoft (expand <arquivo.cab> -F:* <pasta>) na pasta {} ao lado do executável: o app usa a que estiver lá.",
                aylis_project::WEBVIEW2_FIXED_DIR
            ));
        }
        None => {
            sink(Event::Step("Instalando o runtime de versão fixa do WebView2…".into()));
            env::install_package(WEBVIEW2_FIXED_PACKAGE, control, sink)?;
            crate::toolpacks::installed_dir(WEBVIEW2_FIXED_PACKAGE).ok_or("o runtime de versão fixa do WebView2 não ficou instalado")?
        }
    };
    if !runtime.join("msedgewebview2.exe").is_file() {
        return Err(format!("o pacote {WEBVIEW2_FIXED_PACKAGE} não tem o msedgewebview2.exe ({})", runtime.display()));
    }
    let dest = dir.join(aylis_project::WEBVIEW2_FIXED_DIR);
    let _ = std::fs::remove_dir_all(&dest);
    crate::copy_dir(&runtime, &dest)?;
    sink(Event::Line(
        format!("O runtime de versão fixa do WebView2 ao lado do executável ({}): o app usa este, e atualizá-lo é republicar.", aylis_project::WEBVIEW2_FIXED_DIR),
        LineKind::Tool,
    ));
    Ok(Some(dest))
}

/// No Windows, o runtime do Visual C++ ao lado do executável: sem ele, o app não abre numa
/// máquina que não tem o Visual Studio nem o redistribuível (testado num Windows limpo em 20/11).
/// Com `publish.windows.static_crt`, o runtime já vai dentro do `.exe` e nada é copiado.
fn visual_cpp_runtime(project: &Project, dir: &Path, sink: Sink) -> Result<Vec<PathBuf>, String> {
    visual_cpp_runtime_for(project, dir, if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" }, sink)
}

/// O [`visual_cpp_runtime`] da arquitetura `arch` (`x64`, `arm64`: o Windows ARM64).
fn visual_cpp_runtime_for(project: &Project, dir: &Path, arch: &str, sink: Sink) -> Result<Vec<PathBuf>, String> {
    if project.publish.windows.static_crt {
        sink(Event::Line("O runtime do Visual C++ vai dentro do executável (+crt-static): nenhuma DLL ao lado.".into(), LineKind::Tool));
        return Ok(Vec::new());
    }
    let copied = crate::vcruntime::copy_beside_for(dir, arch)?;
    if copied.is_empty() {
        sink(Event::Line(
            format!("O runtime do Visual C++ ({}) não foi achado: o app só abre onde o redistribuível do Visual C++ estiver instalado.", crate::vcruntime::DLLS.join(", ")),
            LineKind::Tool,
        ));
    } else {
        sink(Event::Line(format!("O runtime do Visual C++ ao lado do executável ({})", crate::vcruntime::DLLS.join(", ")), LineKind::Tool));
    }
    Ok(copied)
}

/// No Windows, com o traçado de raios ligado em algum form: o DXC vai ao lado do
/// executável (sem ele, o app desenha o 3D sem raios). Devolve os arquivos copiados.
fn ray_tracing_dlls(project: &Project, dir: &Path, sink: Sink) -> Result<Vec<PathBuf>, String> {
    if !cfg!(windows) || !uses_ray_tracing(project) {
        return Ok(Vec::new());
    }
    let files = dxc_files();
    if files.is_empty() {
        sink(Event::Line("Traçado de raios: o compilador DXC (dxcompiler.dll) não foi achado; o app publicado desenha o 3D sem raios. Instale o Vulkan SDK ou o Windows SDK, ou aponte AYLIS_DXC para ele.".into(), LineKind::Tool));
        return Ok(Vec::new());
    }
    let mut copied = Vec::new();
    for f in files {
        let dest = dir.join(f.file_name().unwrap_or_default());
        std::fs::copy(&f, &dest).map_err(|e| format!("{}: {e}", f.display()))?;
        sink(Event::Line(format!("{} (traçado de raios, {})", dest.display(), size(&dest)), LineKind::Tool));
        copied.push(dest);
    }
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As arquiteturas do APK: as padrão, as do projeto (com a de 32 bits) e as do publicar, que
    /// valem sobre as do projeto (relatório do RTSPlayer de 13/11, item 5).
    /// O backend publicado em Python e em TypeScript leva o cliente de verdade, não o arquivo do
    /// projeto que só aponta para `.aylis/sdk` (que não vai na pasta publicada; 20/11).
    #[test]
    fn the_published_backend_gets_the_real_client() {
        let dir = std::env::temp_dir().join(format!("aylis_bundle_client_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = aylis_project::create(&dir, "Cliente", Language::Python).unwrap();
        let py = dir.join("aylis_client.py");
        bundle_client(&project, "python/aylis_client.py", &py).unwrap();
        assert!(std::fs::read_to_string(&py).unwrap().contains("class Aylis"));
        let ts = dir.join("aylis.ts");
        bundle_client(&project, "typescript/aylis.ts", &ts).unwrap();
        assert!(!std::fs::read_to_string(&ts).unwrap().contains(".aylis/sdk"), "o cliente, não o que aponta para ele");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn android_abis_come_from_the_publish_then_the_project() {
        let base = std::env::temp_dir().join(format!("aylis_abis_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Abis", Language::Rust).unwrap();
        let mut options = Options::new(Target::Android);
        let names = |p: &Project, o: &Options| android_abis(p, o).map(|v| v.iter().map(|(a, _)| *a).collect::<Vec<_>>());
        assert_eq!(names(&project, &options).unwrap(), ["arm64-v8a", "x86_64"]);
        project.publish.android.abis = vec!["arm64-v8a".into(), "armeabi-v7a".into()];
        assert_eq!(names(&project, &options).unwrap(), ["arm64-v8a", "armeabi-v7a"]);
        options.abis = vec!["x86_64".into()];
        assert_eq!(names(&project, &options).unwrap(), ["x86_64"], "o publicar (o Executar: a do aparelho) manda");
        options.abis = vec!["mips".into()];
        assert!(names(&project, &options).unwrap_err().contains("armeabi-v7a"), "a mensagem diz as aceitas");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Sem servidor, a página abria nos primeiros F5 e depois dava `ERR_FAILED` (conferência de
    /// 08/11): ela nunca ia para o cache. Agora entra na instalação, e o cache antigo só sai na
    /// ativação, com o novo pronto.
    #[test]
    fn the_service_worker_keeps_the_page_for_offline_use() {
        let sw = service_worker("0123456789", "app-0123456789.js", "app_bg-0123456789.wasm");
        assert!(!sw.contains('@'), "nada sem substituir: {sw}");
        assert!(sw.contains(r#"const PRECACHE = ["./", "./pkg/app-0123456789.js", "./pkg/app_bg-0123456789.wasm"];"#));
        let install = &sw[sw.find("\"install\"").unwrap()..sw.find("\"activate\"").unwrap()];
        assert!(install.contains("event.waitUntil") && install.contains("cache.put") && !install.contains("caches.delete"), "a instalação guarda e não apaga");
        assert!(sw[sw.find("\"activate\"").unwrap()..].contains("caches.delete"), "o antigo sai na ativação");
        // A navegação acha a página com query, com `index.html` e sem a barra final.
        assert!(sw.contains("key.search = \"\"") && sw.contains("/index.html") && sw.contains("Response.redirect"));
        assert!(sw.contains("response.redirected"), "resposta redirecionada não serve para navegação");
        // O JavaScript tem de ser válido (com o Node instalado).
        let file = std::env::temp_dir().join(format!("aylis_sw_{}.js", std::process::id()));
        std::fs::write(&file, &sw).unwrap();
        if let Ok(out) = Command::new("node").arg("--check").arg(&file).output() {
            assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
        }
        let _ = std::fs::remove_file(&file);
    }

    /// A orientação do projeto (14/11) no manifesto do Android, com cada valor; `any` (ou vazio)
    /// sai sem o atributo.
    #[test]
    fn the_project_orientation_goes_to_the_android_manifest() {
        let base = std::env::temp_dir().join(format!("aylis_orientation_android_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Gira", Language::Rust).unwrap();
        for (value, attribute) in [
            ("", None),
            ("any", None),
            ("portrait", Some("portrait")),
            ("landscape", Some("landscape")),
            ("sensor_portrait", Some("sensorPortrait")),
            ("sensor_landscape", Some("sensorLandscape")),
        ] {
            project.orientation = value.into();
            let manifest = android_manifest_preview(&project).unwrap();
            match attribute {
                Some(a) => assert!(manifest.contains(&format!("android:screenOrientation=\"{a}\"")), "{value}: {manifest}"),
                None => assert!(!manifest.contains("screenOrientation"), "{value}: {manifest}"),
            }
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `targetSdk` sem escolha é o 36 (o que a Play Store exige desde 31/08/2026); o projeto
    /// ainda escolhe outro, e o `minSdk` fica no 26.
    #[test]
    fn the_android_manifest_targets_sdk_36_by_default() {
        let base = std::env::temp_dir().join(format!("aylis_target_sdk_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Alvo", Language::Rust).unwrap();
        assert_eq!(ANDROID_TARGET_SDK, 36);
        let manifest = android_manifest_preview(&project).unwrap();
        assert!(manifest.contains(r#"<uses-sdk android:minSdkVersion="26" android:targetSdkVersion="36" />"#), "{manifest}");
        project.publish.android.target_sdk = 34;
        project.publish.android.min_sdk = 28;
        let manifest = android_manifest_preview(&project).unwrap();
        assert!(manifest.contains(r#"<uses-sdk android:minSdkVersion="28" android:targetSdkVersion="34" />"#), "{manifest}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `Info.plist` do iPhone tem o que a instalação num aparelho confere (a plataforma, a
    /// versão mínima, a família) e o ícone do catálogo; o do simulador diz o simulador.
    #[test]
    fn the_ios_plist_of_the_device_and_of_the_simulator() {
        let dir = std::env::temp_dir().join(format!("aylis-ios-plist-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = aylis_project::create_at(&dir, "Meu App", Language::Rust).unwrap();
        let device = crate::ios_device::parse_plist(&ios_info_plist(&project, "meu_app", true, true, false)).unwrap();
        assert_eq!(device["CFBundleExecutable"], "meu_app");
        assert_eq!(device["CFBundleIdentifier"], project.identifier().as_str());
        assert_eq!(device["CFBundleSupportedPlatforms"][0], "iPhoneOS");
        assert_eq!(device["MinimumOSVersion"], crate::ios_device::MINIMUM_IOS);
        assert_eq!(device["UIDeviceFamily"], serde_json::json!([1, 2]));
        assert_eq!(device["CFBundleIcons"]["CFBundlePrimaryIcon"]["CFBundleIconName"], "AppIcon");
        let sim = crate::ios_device::parse_plist(&ios_info_plist(&project, "meu_app", false, false, true)).unwrap();
        assert_eq!(sim["CFBundleSupportedPlatforms"][0], "iPhoneSimulator");
        assert!(sim.get("CFBundleIconName").is_none());
        assert_eq!(sim["UIBackgroundModes"][0], "remote-notification");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// O `Info.plist` do iOS: as orientações do projeto e as dos forms com orientação própria
    /// (o iOS só gira para as declaradas), no iPhone e no iPad.
    #[test]
    fn the_project_and_form_orientations_go_to_the_ios_plist() {
        use aylis_core::ScreenOrientation as O;
        let keys = |plist: &str, key: &str| -> Vec<String> {
            let start = plist.find(&format!("<key>{key}</key><array>")).unwrap_or_else(|| panic!("sem {key}: {plist}")) + key.len() + 18;
            let end = start + plist[start..].find("</array>").unwrap();
            plist[start..end].split("</string>").filter_map(|s| s.strip_prefix("<string>UIInterfaceOrientation")).map(str::to_string).collect()
        };
        let phone = |p: &str| keys(p, "UISupportedInterfaceOrientations");
        let pad = |p: &str| keys(p, "UISupportedInterfaceOrientations~ipad");
        let plist = ios_orientation_plist(O::Any, &[]);
        assert_eq!(phone(&plist), ["Portrait", "LandscapeLeft", "LandscapeRight"]);
        assert_eq!(pad(&plist), ["Portrait", "PortraitUpsideDown", "LandscapeLeft", "LandscapeRight"]);
        assert!(!plist.contains("UIRequiresFullScreen"), "com todas, o iPad divide a tela");
        let plist = ios_orientation_plist(O::Portrait, &[]);
        assert_eq!((phone(&plist), pad(&plist)), (vec!["Portrait".to_string()], vec!["Portrait".to_string()]));
        assert!(plist.contains("<key>UIRequiresFullScreen</key><true/>"));
        assert_eq!(phone(&ios_orientation_plist(O::Landscape, &[])), ["LandscapeRight"]);
        assert_eq!(phone(&ios_orientation_plist(O::SensorPortrait, &[])), ["Portrait", "PortraitUpsideDown"]);
        assert_eq!(phone(&ios_orientation_plist(O::SensorLandscape, &[])), ["LandscapeLeft", "LandscapeRight"]);
        // Um app em pé com um form deitado: o do projeto primeiro, o do form junto.
        assert_eq!(phone(&ios_orientation_plist(O::Portrait, &[O::SensorLandscape])), ["Portrait", "LandscapeLeft", "LandscapeRight"]);

        // As orientações próprias vêm dos forms (o `project` não conta).
        let base = std::env::temp_dir().join(format!("aylis_orientation_ios_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Video", Language::Rust).unwrap();
        project.add_form("frmVideo", "Vídeo").unwrap();
        let entry = project.forms.iter().find(|f| f.name == "frmVideo").unwrap().file.clone();
        std::fs::write(project.file(&entry), r#"{ "aylis": 1, "root": { "class": "Form", "name": "frmVideo", "orientation": "sensor_landscape" } }"#).unwrap();
        assert_eq!(form_orientations(&project), [O::SensorLandscape]);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O pacote com hífen (o RTSPlayer, item 24): o Android carrega a biblioteca que o cargo
    /// gravou, `librtsplayer_app.so`, e não `librtsplayer-app.so`.
    #[test]
    fn the_android_manifest_loads_the_library_with_an_underscore() {
        let base = std::env::temp_dir().join(format!("aylis_hyphen_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base, "RTSPlayer", Language::Rust).unwrap();
        let cargo = project.code_dir_of(Language::Rust).join("Cargo.toml");
        let old = format!("name = \"{}\"", project.package_name());
        std::fs::write(&cargo, std::fs::read_to_string(&cargo).unwrap().replace(&old, "name = \"rtsplayer-app\"")).unwrap();
        let manifest = android_manifest_preview(&project).unwrap();
        assert!(manifest.contains("android:name=\"android.app.lib_name\" android:value=\"rtsplayer_app\""), "{manifest}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn device_components_declare_permissions_and_usage_texts() {
        let base = std::env::temp_dir().join(format!("aylis_device_needs_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create(&base, "Fotos", Language::Rust).unwrap();
        let dir = project.dir().join("forms");
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(
            dir.join("principal.json"),
            r#"{ "root": { "class": "Form", "children": [
                { "class": "Permissions", "permissions": "camera;location", "reasons": [{ "permission": "camera", "reason": "Para a foto & o perfil" }] },
                { "class": "CameraView" } ] } }"#,
        )
        .unwrap();
        std::fs::write(dir.join("sub/outro.json"), r#"{ "root": { "class": "Biometrics", "reason": "Entrar no app" } }"#).unwrap();
        let needs = device_needs(&dir);
        project.publish.android.permissions = vec!["CALL_PHONE".into(), "android.permission.CAMERA".into()];
        project.publish.android.deep_links = vec!["https://loja.com/pedido".into(), "fotos://".into()];
        project.orientation = "portrait".into();
        std::fs::create_dir_all(project.dir().join("android")).unwrap();
        std::fs::write(project.file(ANDROID_MANIFEST_EXTRA), r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android"><queries><package android:name="com.whatsapp" /></queries><application><meta-data android:name="x" android:value="1" /></application></manifest>"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("CALL_PHONE") && manifest.contains("screenOrientation=\"portrait\""), "{manifest}");
        assert!(manifest.contains("android:host=\"loja.com\"") && manifest.contains("android:scheme=\"fotos\"") && manifest.contains("autoVerify"));
        // Um `UrlScheme` ligado vira mais um prefixo que abre o app (o mesmo dos `deep_links`
        // não repete).
        std::fs::write(dir.join("links.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "UrlScheme", "scheme": "pedidos", "active": true }, { "class": "UrlScheme", "scheme": "fotos", "active": true } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("android:scheme=\"pedidos\""), "{manifest}");
        assert_eq!(manifest.matches("android:scheme=\"fotos\"").count(), 1, "{manifest}");
        assert!(manifest.contains("<queries>") && manifest.contains("android:name=\"x\""), "o XML a mais entra");
        assert!(merge_manifest_extra(&manifest, "<manifest><queries>").is_err(), "XML quebrado dá erro");
        assert_eq!(manifest.matches("android.permission.CAMERA").count(), 1, "sem repetir: {manifest}");
        assert!(manifest.contains("ACCESS_FINE_LOCATION") && manifest.contains("ACCESS_COARSE_LOCATION"));
        assert!(manifest.contains("USE_BIOMETRIC"));
        assert!(manifest.contains("android.hardware.camera.any"));
        // Com os deep links, o link chega ao app aberto; sem AppLink, nem provedor nem SEND.
        assert!(manifest.contains("launchMode=\"singleTask\"") && !manifest.contains("aylis.files") && !manifest.contains("action.SEND"));
        // O AppLink com on_shared: o provedor dos arquivos e o app na lista de compartilhar.
        std::fs::write(dir.join("links.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "AppLink", "name": "lnk", "on_shared": "recebido" } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("AylisActivity$Files") && manifest.contains("android:authorities=\"dev.aylis.fotos.aylis.files\""), "{manifest}");
        assert!(manifest.contains("action.SEND\"") && manifest.contains("action.SEND_MULTIPLE"));
        // O BackgroundService: o serviço do tipo, as permissões e o boot (keep_alive).
        std::fs::write(dir.join("servico.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "BackgroundService", "name": "svc", "kind": "location", "keep_alive": true } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("AylisActivity$Background") && manifest.contains("foregroundServiceType=\"location\""), "{manifest}");
        assert!(manifest.contains("FOREGROUND_SERVICE_LOCATION") && manifest.contains("RECEIVE_BOOT_COMPLETED") && manifest.contains("AylisActivity$Boot"));
        // O Phone de app de telefone e a notificação de tela cheia.
        std::fs::write(dir.join("fone.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "Phone", "name": "fone", "dialer_app": true }, { "class": "Notification", "name": "n", "full_screen": true } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("AylisActivity$Calls") && manifest.contains("android.intent.action.DIAL") && manifest.contains("READ_CALL_LOG"), "{manifest}");
        assert!(manifest.contains("USE_FULL_SCREEN_INTENT") && manifest.contains("CALL_PHONE"));
        // O push do FCM: o receiver das mensagens, a permissão do c2dm e o Play Services visível.
        assert!(!manifest.contains("AylisActivity$Push"));
        std::fs::write(dir.join("push.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "PushNotifications", "name": "push" } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("AylisActivity$Push") && manifest.contains("com.google.android.c2dm.intent.RECEIVE") && manifest.contains("c2dm.permission.SEND"), "{manifest}");
        assert!(manifest.contains("com.google.android.c2dm.permission.RECEIVE") && manifest.contains("<package android:name=\"com.google.android.gms\" />"));
        assert!(manifest.contains("POST_NOTIFICATIONS"));
        // As ações: o receiver dos botões e a tela cheia do WakeAppAction.
        assert!(!manifest.contains("AylisActivity$Actions"));
        std::fs::write(dir.join("acoes.json"), r#"{ "root": { "class": "Form", "children": [ { "class": "PushTrigger", "name": "t" }, { "class": "WakeAppAction", "name": "w" } ] } }"#).unwrap();
        let manifest = android_manifest(&project, "fotos", true).unwrap();
        assert!(manifest.contains("AylisActivity$Actions") && manifest.contains("android.permission.VIBRATE"), "{manifest}");
        let plist = ios_usage_plist(&needs, true);
        assert!(plist.contains("<key>NSCameraUsageDescription</key><string>Para a foto &amp; o perfil</string>"), "{plist}");
        assert!(plist.contains("NSLocationWhenInUseUsageDescription"), "sem texto: um genérico");
        assert!(plist.contains("<key>NSFaceIDUsageDescription</key><string>Entrar no app</string>"));
        assert!(plist.contains("UIFileSharingEnabled"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `.wxs` com o WebView2 de versão fixa (as `CustomAction` do `icacls`) e o `backend/`
    /// compila no `wix build` de verdade; sem o WiX na máquina, pula. Que a permissão é dada de
    /// fato só se confere instalando num Windows 10 (testes-em-dispositivos).
    #[test]
    fn the_msi_with_the_fixed_webview2_builds_with_wix() {
        let Some(wix) = wix() else {
            eprintln!("sem o WiX: pulado");
            return;
        };
        let base = std::env::temp_dir().join(format!("aylis_wix_build_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let project = aylis_project::create(&base.join("proj"), "Loja", aylis_project::Language::Go).unwrap();
        let app = base.join("Loja");
        std::fs::create_dir_all(app.join("backend")).unwrap();
        std::fs::create_dir_all(app.join(aylis_project::WEBVIEW2_FIXED_DIR)).unwrap();
        std::fs::write(app.join("Loja.exe"), b"MZ").unwrap();
        std::fs::write(app.join("backend").join("app.exe"), b"MZ").unwrap();
        std::fs::write(app.join(aylis_project::WEBVIEW2_FIXED_DIR).join("msedgewebview2.exe"), b"MZ").unwrap();
        let exe = app.join("Loja.exe");
        let extra = beside_exe(&app, &exe).unwrap();
        let wxs = wix_source(&project, &exe, &extra);
        assert!(wxs.contains("icacls"), "o teste é do .wxs com o WebView2 fixo");
        let wxs_path = base.join("instalador.wxs");
        std::fs::write(&wxs_path, &wxs).unwrap();
        let msi = base.join("Loja.msi");
        let run = wix_command(&wix).unwrap().arg("build").arg(&wxs_path).arg("-arch").arg("x64").arg("-o").arg(&msi).output().unwrap();
        let log = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
        assert!(run.status.success(), "{log}
{wxs}");
        assert!(msi.is_file(), "o .msi: {log}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// O `.msi` de um serviço registra, inicia, para e tira o serviço (o `ServiceInstall` e o
    /// `ServiceControl` do WiX, com o `--service` que o SCM chama), sem atalho no menu; compila
    /// no `wix build` de verdade (sem o WiX, só o texto). Instalar de fato pede administrador
    /// (testes-em-dispositivos).
    #[test]
    fn the_service_msi_registers_the_service() {
        let base = std::env::temp_dir().join(format!("aylis_wix_service_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let mut project = aylis_project::create_kind(&base.join("proj"), "Coletor", aylis_project::Language::Rust, aylis_project::ProjectKind::Service).unwrap();
        project.service.description = "Coleta as leituras & grava".into();
        let exe = base.join("coletor.exe");
        std::fs::write(&exe, b"MZ").unwrap();
        let wxs = wix_source(&project, &exe, &[]);
        let name = project.service_name();
        assert!(wxs.contains(&format!(r#"<ServiceInstall Id="AylisService" Name="{name}" DisplayName="Coletor" Description="Coleta as leituras &amp; grava" Type="ownProcess" Start="auto" ErrorControl="normal" Arguments="--service""#)), "{wxs}");
        assert!(wxs.contains(&format!(r#"<ServiceControl Id="AylisServiceControl" Name="{name}" Start="install" Stop="both" Remove="uninstall" Wait="yes" />"#)), "{wxs}");
        assert!(!wxs.contains("StartMenu") && !wxs.contains("<Shortcut"), "sem atalho: {wxs}");
        // Início manual: registra sem iniciar.
        project.service.start = aylis_project::ServiceStart::Manual;
        let manual = wix_source(&project, &exe, &[]);
        assert!(manual.contains(r#"Start="demand""#) && !manual.contains(r#"Start="install""#), "{manual}");
        project.service.start = aylis_project::ServiceStart::Auto;
        if let Some(wix) = wix() {
            // Com o runtime do Visual C++ ao lado (DLLs com versão, um componente cada: juntas no
            // do executável, o WiX recusava com o WIX0368).
            let extra = crate::vcruntime::copy_beside_for(&base, "x64").unwrap_or_default();
            let wxs = wix_source(&project, &exe, &extra);
            assert_eq!(wxs.matches("<Component Id=\"Extra").count(), extra.len(), "{wxs}");
            let wxs_path = base.join("instalador.wxs");
            std::fs::write(&wxs_path, &wxs).unwrap();
            let msi = base.join("Coletor.msi");
            let run = wix_command(&wix).unwrap().arg("build").arg(&wxs_path).arg("-arch").arg("x64").arg("-o").arg(&msi).output().unwrap();
            let log = format!("{}{}", String::from_utf8_lossy(&run.stdout), String::from_utf8_lossy(&run.stderr));
            assert!(run.status.success(), "{log}\n{wxs}");
            assert!(msi.is_file(), "o .msi: {log}");
        } else {
            eprintln!("sem o WiX: só o texto do .wxs");
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
