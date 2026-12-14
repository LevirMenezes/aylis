//! # aylis-build
//!
//! O `build.rs` de um projeto do aylis (gerado pela IDE) é só:
//!
//! ```text
//! fn main() {
//!     aylis_build::project();
//! }
//! ```
//!
//! Isso faz três coisas:
//!
//! 1. **Empacota o projeto** (`.aylisproj`, `forms/`, `themes/`, `assets/`, `locales/`) num arquivo que
//!    o executável inclui (`aylis::include_project!()`). O app publicado é um arquivo só,
//!    em qualquer plataforma (no Android e na web não há pasta do projeto para ler).
//! 2. **No Windows, põe o ícone e os dados de versão no .exe** (o `publish.icon` do
//!    `.aylisproj`; a empresa, o produto e a versão em [`VersionInfo`]), sem precisar do
//!    `rc.exe`: o arquivo de recursos (`.res`) é escrito aqui e entregue ao linker.
//! 3. **Registra só as classes usadas** (app enxuto): lê os forms, junta as classes que
//!    aparecem neles e gera `aylis_classes.rs` em `OUT_DIR`, com uma função que registra
//!    só essas classes (`aylis::classes::Button(ui)`...). O `include_project!()` liga essa
//!    função ao app publicado. Como só os tipos usados são citados, o linker descarta o
//!    código dos outros componentes: um app com 4 tipos de componente leva só esses 4.
//! 4. **Os ícones citados só no código** (`"material:info"` num `set_icon`): o app leva só o
//!    subconjunto de cada pacote (`assets/icons/<pacote>.txt`, que o "Gerar código" da IDE
//!    refaz); compilado sem a IDE (`cargo build`), o pacote embutido ganha aqui os ícones que
//!    o código cita e o subconjunto ainda não tem ([`code_icons`]), sem mexer no projeto.
//!
//! O formato do pacote é simples ([`pack`] e [`unpack`]): o `aylis-project` lê com
//! [`unpack`].

use std::path::{Path, PathBuf};

/// Pastas do projeto que vão para o pacote.
pub const PACKED_DIRS: [&str; 5] = ["forms", "themes", "assets", "locales", "packages"];

/// Nome do pacote dentro de `OUT_DIR`.
pub const BUNDLE_FILE: &str = "project.aylispkg";

/// Nome do registro das classes usadas, dentro de `OUT_DIR`.
pub const CLASSES_FILE: &str = "aylis_classes.rs";

/// As classes do aylis que podem aparecer num form, com a feature do crate `aylis` que as
/// traz ("" = sempre presente). Cada uma tem uma função de mesmo nome em `aylis::classes`.
pub const CLASSES: &[(&str, &str)] = &[
    ("Form", ""),
    ("Label", ""),
    ("Button", ""),
    ("Edit", ""),
    ("CheckBox", ""),
    ("RadioButton", ""),
    ("Switch", ""),
    ("ProgressBar", ""),
    ("Panel", ""),
    ("Layout", ""),
    ("Frame", ""),
    ("Rectangle", ""),
    ("ComboBox", ""),
    ("ScrollBox", ""),
    ("Splitter", ""),
    ("Image", ""),
    ("MainMenu", ""),
    ("PopupMenu", ""),
    ("MenuItem", ""),
    ("Memo", ""),
    ("BlockEditor", ""),
    ("CodeEditor", ""),
    ("TabStrip", ""),
    ("NumberBox", ""),
    ("TrackBar", ""),
    ("ListBox", ""),
    ("RadioGroup", ""),
    ("GroupBox", ""),
    ("DateEdit", ""),
    ("TimeEdit", ""),
    ("DateTimeEdit", ""),
    ("Popover", ""),
    ("Calendar", ""),
    ("ListView", ""),
    ("TreeView", ""),
    ("Chart", ""),
    ("ChartSync", ""),
    ("TabControl", ""),
    ("TabItem", ""),
    ("Expander", ""),
    ("StatusBar", ""),
    ("ToolBar", ""),
    ("Timer", ""),
    ("FrameTimer", ""),
    ("DragImage", ""),
    ("ApplicationEvents", ""),
    ("ServiceEvents", ""),
    ("EventInterceptor", ""),
    ("RenderSettings", ""),
    ("WindowSettings", ""),
    ("BusyWatcher", ""),
    ("OpenDialog", ""),
    ("SaveDialog", ""),
    ("Clipboard", ""),
    ("Permissions", ""),
    ("Biometrics", ""),
    ("LocalStorage", ""),
    ("AppLink", ""),
    ("UrlScheme", ""),
    ("KeyboardCapture", ""),
    ("SystemBars", ""),
    ("Location", ""),
    ("Battery", ""),
    ("Network", ""),
    ("MotionSensor", ""),
    ("Compass", ""),
    ("ProximitySensor", ""),
    ("LightSensor", ""),
    ("Vibration", ""),
    ("Gamepad", ""),
    ("Screen", ""),
    ("BackgroundService", ""),
    ("Phone", ""),
    ("LockScreen", ""),
    ("Nfc", "nfc"),
    ("Bluetooth", "bluetooth"),
    ("PushNotifications", ""),
    ("PushTrigger", ""),
    // O `aylis-media` dá o toque (`ringtone`) no desktop.
    ("WakeAppAction", "media"),
    ("NotifyAction", ""),
    ("AnimatedText", ""),
    ("FloatAnimation", ""),
    ("ColorAnimation", ""),
    ("Icon", ""),
    ("Badge", ""),
    ("Banner", ""),
    ("Avatar", ""),
    ("SegmentedControl", ""),
    ("ActivityIndicator", ""),
    ("Breadcrumb", ""),
    ("PropertyInspector", ""),
    ("HotkeyEdit", ""),
    ("DirectionPad", ""),
    ("Joystick", ""),
    ("LevelMeter", ""),
    ("RecordButton", ""),
    ("ScreenLayout", ""),
    ("MediaCard", ""),
    ("FrameView", ""),
    ("CropBox", ""),
    ("SeekBar", ""),
    ("PaintCanvas", ""),
    ("NodeGraph", ""),
    ("ChatView", ""),
    ("Waveform", ""),
    ("Card", ""),
    ("Knob", ""),
    ("InnerLoading", ""),
    ("MarkupTable", ""),
    ("SlideItem", ""),
    ("Parallax", ""),
    ("Uploader", ""),
    ("PopupEdit", ""),
    ("OptionGroup", ""),
    ("AjaxBar", ""),
    ("ChatBubble", ""),
    ("RichEditor", ""),
    ("GridLayout", ""),
    ("FlowLayout", ""),
    ("Divider", ""),
    ("NavigationDrawer", ""),
    ("BottomNavigation", ""),
    ("BottomSheet", ""),
    ("Carousel", ""),
    ("Chip", ""),
    ("ChipGroup", ""),
    ("Rating", ""),
    ("RangeSlider", ""),
    ("OtpInput", ""),
    ("SplitButton", ""),
    ("ColorPicker", ""),
    ("ColorEdit", ""),
    ("FileInput", ""),
    ("FileDropZone", ""),
    ("Snackbar", ""),
    ("SkeletonLoader", ""),
    ("ProgressCircle", ""),
    ("EmptyState", ""),
    ("ToastStack", ""),
    ("Pagination", ""),
    ("Stepper", ""),
    ("Timeline", ""),
    ("SpeedDial", ""),
    ("AvatarGroup", ""),
    ("EventCalendar", ""),
    ("CommandPalette", ""),
    ("TimePicker", ""),
    ("AppBar", ""),
    ("NavigationRail", ""),
    ("SideSheet", ""),
    ("PageControl", ""),
    ("UpDown", ""),
    ("WheelPicker", ""),
    ("ButtonGroup", ""),
    ("Gauge", ""),
    ("Manometer", ""),
    ("Thermometer", ""),
    ("TankLevel", ""),
    ("FlowMeter", ""),
    ("SevenSegment", ""),
    ("SignalLight", ""),
    ("Valve", ""),
    ("Motor", ""),
    ("Pump", ""),
    ("Conveyor", ""),
    ("Fan", ""),
    ("Silo", ""),
    ("EmergencyStop", ""),
    ("SelectorSwitch", ""),
    ("PushButtons", ""),
    ("Pipe", ""),
    ("Wire", ""),
    ("ElectricalSymbol", ""),
    ("ActivityRings", ""),
    ("LoadingIndicator", ""),
    ("AngleDial", ""),
    ("ShadowEditor", ""),
    ("EasingEditor", ""),
    ("TimingEditor", ""),
    ("EmojiPicker", ""),
    ("MapView", ""),
    ("FpsMeter", ""),
    ("TitleBar", ""),
    ("Notification", ""),
    ("MessageDialog", ""),
    ("EventRecorder", ""),
    ("Analytics", ""),
    ("Taskbar", ""),
    ("DataModule", ""),
    ("Ellipse", ""),
    ("Circle", ""),
    ("Line", ""),
    ("Polygon", ""),
    ("Star", ""),
    ("Pie", ""),
    ("Arc", ""),
    ("Path", ""),
    ("VirtualList", ""),
    ("ListHeader", ""),
    ("ImageList", ""),
    ("KpiCard", ""),
    ("PivotTable", ""),
    ("Slicer", ""),
    ("ChoroplethMap", ""),
    ("CandleChart", ""),
    ("OrderBook", ""),
    ("DepthChart", ""),
    ("TickerTape", ""),
    ("Watchlist", ""),
    ("TimeAndSales", ""),
    ("ClientDataSet", "data"),
    ("Field", "data"),
    ("DataSource", "data"),
    ("DataNavigator", "dbcontrols"),
    ("DataGrid", "dbcontrols"),
    ("Column", "dbcontrols"),
    ("DBImage", "dbcontrols"),
    ("DataRepeater", "dbcontrols"),
    ("DBChart", "dbcontrols"),
    ("Report", "pdf"),
    ("ReportBand", "dbcontrols"),
    ("ReportPreview", "pdf"),
    ("Barcode", "providers"),
    ("Export", "providers"),
    ("AylisBarcodeProvider", "providers"),
    ("CsvProvider", "providers"),
    ("XlsxProvider", "providers"),
    ("KrillaPdfProvider", "pdf"),
    ("TileServerProvider", "providers"),
    ("OleObject", "providers"),
    ("WmiQuery", "providers"),
    ("OfficeConverter", "providers"),
    ("SystemSpellChecker", "providers"),
    ("WordListSpellChecker", "providers"),
    ("HunspellSpellChecker", "hunspell"),
    ("MediaPlayer", "media"),
    ("VideoPlayer", "media"),
    ("Microphone", "media"),
    ("AudioOutput", "media"),
    ("Sound", "media"),
    ("AudioMixer", "media"),
    ("CameraView", "media"),
    ("MediaInfo", "media"),
    ("SymphoniaTagsProvider", "media"),
    ("Playlist", "media"),
    ("AudioSpectrum", "media"),
    ("VideoScope", "media"),
    ("MediaSession", "media"),
    ("LoftyTagsProvider", "media-tags"),
    ("Lottie", "vector"),
    ("Svg", "vector"),
    ("Markdown", "markdown"),
    ("DocViewer", "docview"),
    ("HayroPdf", "docview"),
    ("CalamineSheets", "docview"),
    ("OfficeText", "docview"),
    ("TrayIcon", "tray"),
    ("WebView", "webview"),
    ("Model3D", "3d"),
    ("McpServer", "mcp"),
    ("McpTool", "mcp"),
    ("McpResource", "mcp"),
    ("McpPrompt", "mcp"),
    ("HttpClient", "http"),
    ("AylisHttpProvider", "http"),
    ("WebSocketClient", "websocket"),
    ("AylisWebSocketProvider", "websocket"),
    ("Updater", "update"),
];

/// Onde funcionam as classes que dependem da plataforma (a paleta da IDE mostra os ícones).
/// As que não estão aqui funcionam em todas: Windows, macOS, Linux, Android, iOS e web.
pub const CLASS_PLATFORMS: &[(&str, &[Platform])] = {
    use Platform::*;
    &[
        ("TrayIcon", &[Windows, MacOs, Linux]),
        ("WindowSettings", &[Windows, MacOs, Linux]),
        ("Taskbar", &[Windows]),
        ("TitleBar", &[Windows, MacOs, Linux]),
        ("WebView", &[Windows, MacOs, Linux, Android, Ios]),
        ("CameraView", &[Windows, Linux, Android, Web]),
        ("Microphone", &[Windows, MacOs, Linux, Android, Ios]),
        // No iOS ainda não (o Core NFC e o Core Bluetooth pedem um Mac para compilar e testar).
        ("Nfc", &[Windows, MacOs, Linux, Android, Web]),
        ("Bluetooth", &[Windows, MacOs, Linux, Android, Web]),
        // Um servidor em 127.0.0.1: só onde o agente roda na mesma máquina.
        // A automação OLE (COM) só existe no Windows.
        ("OleObject", &[Windows]),
        // O WMI é do Windows.
        ("WmiQuery", &[Windows]),
        // O LibreOffice instalado (um processo): só no desktop.
        ("OfficeConverter", &[Windows, MacOs, Linux]),
        // A troca do `.exe`: só o Windows (os outros se atualizam pelo pacote ou pela loja).
        ("Updater", &[Windows]),
        // As barras do sistema do celular (e a `theme-color` do navegador).
        ("SystemBars", &[Android, Ios, Web]),
        // As teclas do sistema: o gancho do Windows, o `XGrabKeyboard` e o inibidor do Wayland.
        ("KeyboardCapture", &[Windows, Linux]),
        ("McpServer", &[Windows, MacOs, Linux]),
        ("McpTool", &[Windows, MacOs, Linux]),
        ("McpResource", &[Windows, MacOs, Linux]),
        ("McpPrompt", &[Windows, MacOs, Linux]),
        // O ciclo de serviço do sistema (o serviço do Windows, o systemd, o launchd).
        ("ServiceEvents", &[Windows, MacOs, Linux]),
    ]
};

/// Uma plataforma de destino.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    MacOs,
    Linux,
    Android,
    Ios,
    Web,
}

impl Platform {
    pub const ALL: [Platform; 6] = [Platform::Windows, Platform::MacOs, Platform::Linux, Platform::Android, Platform::Ios, Platform::Web];

    pub fn name(self) -> &'static str {
        match self {
            Platform::Windows => "Windows",
            Platform::MacOs => "macOS",
            Platform::Linux => "Linux",
            Platform::Android => "Android",
            Platform::Ios => "iOS",
            Platform::Web => "Web",
        }
    }
}

/// As plataformas onde a classe funciona; `None`: todas.
pub fn class_platforms(class: &str) -> Option<&'static [Platform]> {
    let base = class.split('.').next().unwrap_or(class);
    CLASS_PLATFORMS.iter().find(|(c, _)| *c == base).map(|(_, p)| *p)
}

const MAGIC: &[u8; 8] = b"AYLISPK1";

/// Para o `build.rs`: empacota o projeto da pasta do crate e, no Windows, embute o ícone.
///
/// # Panics
///
/// Quando não acha o `.aylisproj` ou não consegue gravar em `OUT_DIR` (o build para com a
/// mensagem).
pub fn project() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("rode pelo cargo (build.rs)"));
    // A pasta do projeto dita no `Cargo.toml` (o crate noutro lugar que o `.aylisproj`; B06 do
    // Tabernáculo), ou a do crate, ou a de cima.
    let declared = std::fs::read_to_string(manifest.join("Cargo.toml")).ok().and_then(|t| metadata_project(&t)).map(|p| manifest.join(p));
    println!("cargo:rerun-if-changed=Cargo.toml");
    project_at(&declared.or_else(|| project_root(&manifest)).unwrap_or(manifest));
}

/// O `project = "..."` da seção `[package.metadata.aylis]` de um `Cargo.toml`: a pasta do
/// `.aylisproj`, relativa ao crate.
pub fn metadata_project(cargo: &str) -> Option<String> {
    let mut inside = false;
    for line in cargo.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            inside = t == "[package.metadata.aylis]";
            continue;
        }
        if inside {
            if let Some(rest) = t.strip_prefix("project") {
                let value = rest.trim_start().strip_prefix('=')?.trim();
                return Some(value.trim_matches('"').to_string()).filter(|v| !v.is_empty());
            }
        }
    }
    None
}

/// O canal de desenvolvimento embutido, dentro de `OUT_DIR` (vazio fora da feature `dev`).
pub const DEV_FILE: &str = "aylis_dev.json";

/// Onde a IDE grava, antes de compilar o crate em `crate_dir` com a feature `dev`, o endereço
/// dela, a chave pública e o segredo do projeto (fora do projeto e do git:
/// `%LOCALAPPDATA%\aylis\dev\<crate>.json`). O `build.rs` embute no app.
pub fn dev_target_path(crate_dir: &Path) -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("AppData").join("Local")))?.join("aylis")
    } else {
        PathBuf::from(std::env::var_os("HOME")?).join(".local/share/aylis")
    };
    let dir = crate_dir.canonicalize().unwrap_or_else(|_| crate_dir.to_path_buf());
    let key = dir.to_string_lossy().trim_start_matches(r"\\?\").replace('\\', "/").to_lowercase();
    // FNV-1a: um nome de arquivo estável por pasta.
    let hash = key.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    Some(base.join("dev").join(format!("{hash:016x}.json")))
}

/// A pasta do projeto de um crate: a dele ou a de cima (o código de cada linguagem fica
/// numa subpasta do projeto, como `rust/`).
pub fn project_root(crate_dir: &Path) -> Option<PathBuf> {
    std::iter::once(crate_dir).chain(crate_dir.parent()).find(|d| find_project(d).is_some()).map(Path::to_path_buf)
}

/// Como [`project`], com o projeto em outra pasta (o app casca de um projeto em outra
/// linguagem, gerado em `.aylis/shell`).
pub fn project_at(dir: &Path) {
    let dir = dir.to_path_buf();
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("rode pelo cargo (build.rs)"));
    let project = find_project(&dir).unwrap_or_else(|| panic!("nenhum .aylisproj em {}", dir.display()));
    // O cargo refaz o build quando algo nestas pastas (ou no .aylisproj) muda.
    println!("cargo:rerun-if-changed={}", project.display());
    for sub in PACKED_DIRS {
        let path = dir.join(sub);
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    let src = std::env::var("CARGO_MANIFEST_DIR").ok().map(|m| Path::new(&m).join("src")).filter(|s| s.exists());
    // Os ícones que só o código cita, se o subconjunto do projeto ainda não os tem.
    let mut icons = src.as_deref().map(|src| code_icon_packs(&dir, src)).unwrap_or_default();
    // A versão da última tag do git, quando o projeto pede (`publish.version_from_git_tag`): vai
    // no `.aylisproj` embutido (o app lê em execução) e nos dados de versão do `.exe`.
    let tagged = tagged_project(&project);
    if let (Some(value), Some(name)) = (&tagged, project.file_name().and_then(|n| n.to_str())) {
        icons.insert(name.to_string(), serde_json::to_vec_pretty(value).expect("o JSON do projeto"));
    }
    let bundle = pack_with(&dir, &icons).unwrap_or_else(|e| panic!("não consegui empacotar o projeto: {e}"));
    std::fs::write(out.join(BUNDLE_FILE), bundle).expect("gravar o pacote do projeto");
    let mut used = used_classes(&dir.join("forms"));
    // As classes dos forms dos pacotes de componente (`packages/`).
    for class in used_classes(&dir.join("packages")) {
        if !used.contains(&class) {
            used.push(class);
        }
    }
    // As classes que o código cria pelo nome (`ui.create("MediaCard", ...)`) também:
    // sem elas, o release (que só registra as usadas) criaria nada em silêncio.
    if let Some(src) = &src {
        println!("cargo:rerun-if-changed={}", src.display());
        for class in code_classes(src) {
            if !used.contains(&class) {
                used.push(class);
            }
        }
    }
    std::fs::write(out.join(CLASSES_FILE), classes_source(&used)).expect("gravar o registro das classes");

    // O canal de desenvolvimento: só com a feature `dev` do app (a IDE liga ao executar; a
    // publicação nunca). Sem ela, o app publicado não leva endereço nem chave nenhuma.
    let dev = match (std::env::var_os("CARGO_FEATURE_DEV"), std::env::var("CARGO_MANIFEST_DIR")) {
        (Some(_), Ok(manifest)) => match dev_target_path(Path::new(&manifest)) {
            Some(path) => {
                println!("cargo:rerun-if-changed={}", path.display());
                std::fs::read_to_string(&path).unwrap_or_default()
            }
            None => String::new(),
        },
        _ => String::new(),
    };
    std::fs::write(out.join(DEV_FILE), dev).expect("gravar o canal de desenvolvimento");

    let windows = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if windows && msvc {
        let mut res = Vec::new();
        if let Some(icon) = icon_of(&project) {
            let png = dir.join(&icon);
            println!("cargo:rerun-if-changed={}", png.display());
            // O `.ico` com todos os tamanhos que a IDE gera do ícone (PNG grande ou SVG); sem
            // ele, o PNG direto (até 256×256).
            let generated = dir.join(APP_ICON);
            println!("cargo:rerun-if-changed={}", generated.display());
            let icon_res = match std::fs::read(&generated) {
                Ok(ico) => ico_res(&ico),
                Err(_) => std::fs::read(&png).map_err(|e| e.to_string()).and_then(|png| icon_res(&png)),
            };
            match icon_res {
                Ok(icon_res) => res = icon_res,
                Err(e) => println!("cargo:warning=ícone {icon} ignorado: {e}"),
            }
        }
        // Os dados de versão (empresa, produto, versão): sem eles, o Cortex XDR, o Defender e
        // o SmartScreen tratam o executável como de origem desconhecida com mais rigor.
        if let Some(info) = tagged.as_ref().map(VersionInfo::of_value).or_else(|| VersionInfo::of_project(&project)) {
            add_version(&mut res, &info);
        }
        if !res.is_empty() {
            let path = out.join("app.res");
            std::fs::write(&path, res).expect("gravar app.res");
            // O link.exe aceita .res direto (converte sozinho). Os testes e os exemplos do app
            // também levam (o executável deles passa pelo mesmo antivírus); a biblioteca, não.
            let crate_dir = std::env::var("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_else(|_| dir.clone());
            for line in res_link_lines(&path, &crate_dir) {
                println!("{line}");
            }
        }
    }
}

/// As classes do aylis citadas no código Rust da pasta (e subpastas): todo texto entre
/// aspas que é o nome exato de uma classe conhecida (`"MediaCard"`, `"CheckBox"`). Pode
/// sobrar alguma (registrar a mais só custa tamanho); não falta a que o código cria.
///
/// Uma classe que liga uma feature (`Bluetooth`, `Nfc`...) só conta criada de fato
/// (`create("Bluetooth"`, `"class": "Bluetooth"`): a mais, ela traria dependências pesadas
/// para o app, e o nome aparece em outros textos (o nome de um fone "Bluetooth").
pub fn code_classes(src: &Path) -> Vec<String> {
    fn files(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                files(&p, out);
            } else if p.extension().is_some_and(|x| x == "rs") {
                out.push(p);
            }
        }
    }
    let mut list = Vec::new();
    files(src, &mut list);
    let mut set = std::collections::BTreeSet::new();
    for f in list {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        // Uma leitura por arquivo: procurar cada uma das ~200 classes no texto inteiro
        // custava ~370 ms num projeto de 140 fontes, a cada "Gerar código" (e F12).
        let (quoted, created) = quoted_names(&text);
        for (name, feature) in CLASSES {
            let found = if feature.is_empty() { quoted.contains(name) } else { created.contains(name) };
            if found {
                set.insert(name.to_string());
            }
        }
    }
    set.into_iter().collect()
}

/// Os nomes entre aspas do texto (`"MediaCard"`: letras, números e `_`, com aspas dos dois
/// lados, em qualquer lugar) e os criados (`create("Bluetooth"` e `"class": "Bluetooth"`,
/// com ou sem espaços).
fn quoted_names(text: &str) -> (std::collections::HashSet<&str>, std::collections::HashSet<&str>) {
    let bytes = text.as_bytes();
    let ident = |at: usize| -> Option<(&str, usize)> {
        // `at` é a aspa de abertura: o nome e a posição depois da aspa de fechamento.
        let start = at + 1;
        let len = bytes[start..].iter().take_while(|b| b.is_ascii_alphanumeric() || **b == b'_').count();
        (len > 0 && bytes.get(start + len) == Some(&b'"')).then(|| (&text[start..start + len], start + len + 1))
    };
    let skip_ws = |mut i: usize| {
        while bytes.get(i).is_some_and(|b| b.is_ascii_whitespace()) {
            i += 1;
        }
        i
    };
    let mut quoted = std::collections::HashSet::new();
    let mut created = std::collections::HashSet::new();
    for (i, _) in text.match_indices('"') {
        let Some((name, after)) = ident(i) else { continue };
        quoted.insert(name);
        // `"class": "X"`.
        if name == "class" {
            let j = skip_ws(after);
            if bytes.get(j) == Some(&b':') {
                let k = skip_ws(j + 1);
                if bytes.get(k) == Some(&b'"') {
                    if let Some((target, _)) = ident(k) {
                        created.insert(target);
                    }
                }
            }
        }
    }
    // `create("X"` (com espaços depois do parêntese, se houver).
    for (i, m) in text.match_indices("create(") {
        let k = skip_ws(i + m.len());
        if bytes.get(k) == Some(&b'"') {
            if let Some((target, _)) = ident(k) {
                created.insert(target);
            }
        }
    }
    (quoted, created)
}

/// A pasta dos pacotes de ícones completos do Aylis (`resources/icons`): o projeto usa o
/// `aylis-build` pela pasta do Aylis (o repositório ou a instalação da IDE), e os pacotes
/// ficam dois níveis acima deste crate.
pub fn icon_packs_dir() -> Option<PathBuf> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/icons");
    dir.is_dir().then_some(dir)
}

/// Os ícones de pacote citados no código Rust da pasta (e subpastas), para os pacotes dados:
/// `"material:info"` → `material` → `{info}`. A mesma regra do "Gerar código" da IDE: o
/// prefixo começa uma palavra, e o nome são letras, números, `-` e `_`.
pub fn code_icons(src: &Path, packs: &[String]) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    let mut used: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    let mut list = Vec::new();
    rust_files(src, &mut list);
    for f in list {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        for pack in packs {
            let needle = format!("{pack}:");
            for (i, _) in text.match_indices(&needle) {
                let before = text[..i].chars().last();
                let name: String = text[i + needle.len()..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
                if !name.is_empty() && before.is_none_or(|c| !c.is_ascii_alphanumeric() && c != '-' && c != '_') {
                    used.entry(pack.clone()).or_default().insert(name);
                }
            }
        }
    }
    used
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// Os nomes dos ícones de um pacote (`nome<TAB>caminho`, as linhas sem `#`).
fn pack_icon_names(text: &str) -> std::collections::BTreeSet<&str> {
    text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).map(|(n, _)| n).collect()
}

/// O pacote do app (`subset`; sem ele, o cabeçalho e a licença de `full`) com os ícones
/// `names` tirados do pacote completo. Devolve o texto e os nomes que nem o completo tem.
pub fn add_icons(subset: Option<&str>, full: &str, names: &[&str]) -> (String, Vec<String>) {
    let mut out: String = match subset {
        Some(s) => s.to_string(),
        None => full.lines().take_while(|l| l.starts_with('#')).map(|l| format!("{l}\n")).collect(),
    };
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
    let have = subset.map(pack_icon_names).unwrap_or_default();
    let mut found = std::collections::BTreeSet::new();
    for line in full.lines().filter(|l| !l.starts_with('#')) {
        if let Some((n, _)) = line.split_once('\t') {
            if names.contains(&n) && !have.contains(n) && found.insert(n) {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    let absent = names.iter().filter(|n| !found.contains(**n) && !have.contains(**n)).map(|n| n.to_string()).collect();
    (out, absent)
}

/// Os pacotes de ícones do projeto (`assets/icons/<pacote>.txt`) que precisam de ícones citados
/// no código de `src` e ainda fora deles, já com esses ícones: o nome no pacote → o texto. O
/// ícone que nenhum pacote tem vira um aviso do cargo.
fn code_icon_packs(dir: &Path, src: &Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    let assets = dir.join("assets/icons");
    let full_dir = icon_packs_dir();
    let names_in = |d: &Path| -> Vec<String> {
        std::fs::read_dir(d).map(|e| e.flatten().filter_map(|e| e.file_name().to_string_lossy().strip_suffix(".txt").map(str::to_string)).collect()).unwrap_or_default()
    };
    let mut packs: Vec<String> = names_in(&assets);
    for p in full_dir.as_deref().map(names_in).unwrap_or_default() {
        if !packs.contains(&p) {
            packs.push(p);
        }
    }
    let mut out = std::collections::BTreeMap::new();
    for (pack, names) in code_icons(src, &packs) {
        let subset = std::fs::read_to_string(assets.join(format!("{pack}.txt"))).ok();
        let have = subset.as_deref().map(pack_icon_names).unwrap_or_default();
        let missing: Vec<&str> = names.iter().map(String::as_str).filter(|n| !have.contains(n)).collect();
        if missing.is_empty() {
            continue;
        }
        let Some(full) = full_dir.as_ref().and_then(|d| std::fs::read_to_string(d.join(format!("{pack}.txt"))).ok()) else {
            for n in missing {
                println!("cargo:warning=o ícone {pack}:{n} é citado no código e não está em assets/icons/{pack}.txt");
            }
            continue;
        };
        let (text, absent) = add_icons(subset.as_deref(), &full, &missing);
        for n in absent {
            println!("cargo:warning=o pacote de ícones {pack} não tem o ícone {n} (citado no código)");
        }
        out.insert(format!("assets/icons/{pack}.txt"), text.into_bytes());
    }
    out
}

/// O pacote do projeto como o `build.rs` embute: [`pack`] com os ícones que só o código de
/// `src` cita (veja [`code_icons`]). Compilando para o navegador, sem as pastas do
/// `publish.web_on_demand` (a publicação as põe ao lado da página).
pub fn pack_for_build(dir: &Path, src: &Path) -> Result<Vec<u8>, String> {
    pack_for_target(dir, src, std::env::var("CARGO_CFG_TARGET_ARCH").is_ok_and(|a| a == "wasm32"))
}

/// O [`pack_for_build`] com o alvo dito: `web`, sem as pastas do `publish.web_on_demand`.
pub fn pack_for_target(dir: &Path, src: &Path, web: bool) -> Result<Vec<u8>, String> {
    let skip = if web { web_on_demand(dir) } else { Vec::new() };
    pack_filtered(dir, &code_icon_packs(dir, src), &skip)
}

/// As pastas do `publish.web_on_demand` do `.aylisproj` de `dir` (`assets/docs-i18n`), sem a
/// barra do fim.
pub fn web_on_demand(dir: &Path) -> Vec<String> {
    let Some(value) = find_project(dir).and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else {
        return Vec::new();
    };
    value["publish"]["web_on_demand"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str()).map(|s| s.trim().trim_matches('/').replace('\\', "/")).filter(|s| !s.is_empty() && !s.split('/').any(|p| p == "..")).collect())
        .unwrap_or_default()
}

/// As classes que aparecem nos forms da pasta (e subpastas), sem repetir, em ordem. Um
/// subtipo (`"Button.icon"`) conta como a classe (`"Button"`). O `Form` sempre entra.
pub fn used_classes(forms: &Path) -> Vec<String> {
    fn walk(value: &serde_json::Value, out: &mut std::collections::BTreeSet<String>) {
        match value {
            serde_json::Value::Object(map) => {
                if let Some(class) = map.get("class").and_then(|c| c.as_str()) {
                    let base = class.split('.').next().unwrap_or(class);
                    out.insert(base.to_string());
                }
                for v in map.values() {
                    walk(v, out);
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|v| walk(v, out)),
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
    let mut set = std::collections::BTreeSet::new();
    set.insert("Form".to_string());
    let mut list = Vec::new();
    files(forms, &mut list);
    for f in list {
        if let Ok(Ok(value)) = std::fs::read_to_string(&f).map(|t| serde_json::from_str::<serde_json::Value>(t.trim_start_matches('\u{feff}'))) {
            walk(&value, &mut set);
        }
    }
    set.into_iter().collect()
}

/// O código Rust do registro das classes usadas (o `aylis_classes.rs`). Classes que não são
/// do aylis (do próprio app) ficam num comentário: o app as registra.
pub fn classes_source(used: &[String]) -> String {
    let mut known = Vec::new();
    let mut custom = Vec::new();
    for class in used {
        match CLASSES.iter().find(|(name, _)| name == class) {
            Some((name, _)) => known.push(*name),
            None => custom.push(class.as_str()),
        }
    }
    // Uma expressão (bloco que define a função e a devolve), para o `include!` dentro do
    // `include_project!()`.
    let mut out = String::from(
        "// Gerado pelo aylis-build: registra só as classes usadas pelos forms do projeto.\n\
         {\n\
         fn aylis_register_used(ui: &mut ::aylis::core::Ui) {\n",
    );
    for name in &known {
        out.push_str(&format!("    ::aylis::classes::{name}(ui);\n"));
    }
    if !custom.is_empty() {
        out.push_str(&format!("    // classes do app (registradas pelo próprio app): {}\n", custom.join(", ")));
    }
    out.push_str("}\naylis_register_used\n}\n");
    out
}

/// A feature do crate `aylis` que uma classe exige ("" = nenhuma); `None` = não é do aylis.
pub fn feature_of(class: &str) -> Option<&'static str> {
    CLASSES.iter().find(|(name, _)| *name == class).map(|(_, f)| *f)
}

/// O `.aylisproj` da pasta (o primeiro em ordem alfabética, se houver mais de um).
pub fn find_project(dir: &Path) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "aylisproj"))
        .collect();
    found.sort();
    found.into_iter().next()
}

/// As linhas do `build.rs` que ligam o `.res` (ícone e dados de versão) aos executáveis do
/// crate: os programas, os testes e os exemplos. Nunca o `rustc-link-arg` geral, que iria
/// também para a biblioteca e para o `cdylib`. O cargo recusa o `-tests` e o `-examples` num
/// pacote sem esse tipo de alvo, então eles só vão quando a pasta do crate tem testes
/// (`tests/` ou `[[test]]`) ou exemplos (`examples/` ou `[[example]]`). O projeto de biblioteca
/// (`cdylib` sem programa) leva o `.res` na própria DLL (o `rustc-cdylib-link-arg`): o cargo
/// recusa o `-bins` sem programa.
pub fn res_link_lines(res: &Path, crate_dir: &Path) -> Vec<String> {
    let manifest = std::fs::read_to_string(crate_dir.join("Cargo.toml")).unwrap_or_default();
    let has = |dir: &str, table: &str| crate_dir.join(dir).is_dir() || manifest.contains(table);
    let library_only = manifest.contains("\"cdylib\"") && !crate_dir.join("src/main.rs").is_file() && !has("src/bin", "[[bin]]");
    let mut lines = Vec::new();
    if library_only {
        lines.push(format!("cargo:rustc-cdylib-link-arg={}", res.display()));
    } else {
        lines.push(format!("cargo:rustc-link-arg-bins={}", res.display()));
    }
    if has("tests", "[[test]]") {
        lines.push(format!("cargo:rustc-link-arg-tests={}", res.display()));
    }
    if has("examples", "[[example]]") {
        lines.push(format!("cargo:rustc-link-arg-examples={}", res.display()));
    }
    lines
}

/// A versão do pacote de um `Cargo.toml` pelo `cargo metadata` (o `version.workspace = true` já
/// vem resolvido); num workspace sem pacote, a do `[workspace.package]`. O `cargo` roda como
/// processo, com os argumentos separados (nunca por shell), sem rede (`--offline`, sem
/// dependências).
pub fn cargo_version(manifest: &Path) -> Result<String, String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let mut command = std::process::Command::new(cargo);
    command.args(["metadata", "--format-version", "1", "--no-deps", "--offline", "--manifest-path"]).arg(manifest).stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().map_err(|e| format!("cargo: {e}"))?;
    if !output.status.success() {
        let text = String::from_utf8_lossy(&output.stderr);
        return Err(text.lines().find(|l| l.contains("error")).unwrap_or(text.trim()).trim().to_string());
    }
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let wanted = manifest.canonicalize().unwrap_or_else(|_| manifest.to_path_buf());
    let same = |p: &str| Path::new(p).canonicalize().is_ok_and(|p| p == wanted);
    let packages = value["packages"].as_array().cloned().unwrap_or_default();
    let version = packages
        .iter()
        .find(|p| p["manifest_path"].as_str().is_some_and(same))
        .and_then(|p| p["version"].as_str().map(str::to_string))
        .or_else(|| std::fs::read_to_string(manifest).ok().and_then(|t| workspace_package_version(&t)))
        .ok_or_else(|| format!("{} não tem versão de pacote nem [workspace.package]", manifest.display()))?;
    if !is_valid_version(&version) {
        return Err(format!("a versão {version} do Cargo.toml não é uma versão (1.2.0, 1.2.0-beta.1)"));
    }
    Ok(version)
}

/// O `version` da seção `[workspace.package]` de um `Cargo.toml`.
pub fn workspace_package_version(cargo: &str) -> Option<String> {
    let mut inside = false;
    for line in cargo.lines() {
        let t = line.trim();
        if t.starts_with('[') {
            inside = t == "[workspace.package]";
            continue;
        }
        if let Some(rest) = t.strip_prefix("version").filter(|_| inside) {
            let value = rest.trim_start().strip_prefix('=')?.trim();
            return Some(value.trim_matches('"').to_string()).filter(|v| !v.is_empty());
        }
    }
    None
}

/// O `Cargo.toml` do app de um projeto: o da pasta `rust/` ou o da própria pasta.
fn project_manifest(dir: &Path) -> Option<PathBuf> {
    [dir.join("rust").join("Cargo.toml"), dir.join("Cargo.toml")].into_iter().find(|p| p.is_file())
}

/// O `.ico` do Windows que a IDE gera do ícone do projeto (todos os tamanhos).
pub const APP_ICON: &str = ".aylis/app-icon.ico";

/// O `.aylisproj` com a `publish.version` trocada pela última tag do git, quando o projeto
/// pede (`publish.version_from_git_tag`). `None`: a versão é a escrita no projeto. Sem git ou
/// sem tag, o build segue com a do projeto e avisa; quem para é a publicação (o `aylis-tool`
/// confere antes de compilar).
pub fn tagged_project(project: &Path) -> Option<serde_json::Value> {
    let text = std::fs::read_to_string(project).ok()?;
    let mut value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let dir = project.parent().unwrap_or(Path::new("."));
    if value["publish"]["version_from_git_tag"] != serde_json::Value::Bool(true) {
        // A versão do `Cargo.toml` (`publish.version_from_cargo`).
        if value["publish"]["version_from_cargo"] != serde_json::Value::Bool(true) {
            return None;
        }
        let manifest = project_manifest(dir)?;
        println!("cargo:rerun-if-changed={}", manifest.display());
        return match cargo_version(&manifest) {
            Ok(version) => {
                value["publish"]["version"] = serde_json::Value::String(version);
                Some(value)
            }
            Err(e) => {
                println!("cargo:warning=a versão do projeto, e não a do Cargo.toml: {e}");
                None
            }
        };
    }
    let series = TagSeries::of_value(&value);
    // Refaz o build quando uma tag nasce ou o HEAD muda de ramo (com o `-dev`, também a cada
    // commit).
    for watched in git_watched(dir, series.dev_after_tag) {
        println!("cargo:rerun-if-changed={}", watched.display());
    }
    match git_version(dir, &series) {
        Ok(version) => {
            value["publish"]["version"] = serde_json::Value::String(version);
            Some(value)
        }
        Err(e) => {
            println!("cargo:warning=a versão do projeto, e não a da tag do git: {e}");
            None
        }
    }
}

/// Por que a última tag do git não deu uma versão ([`git_tag`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitTagError {
    /// O `git` não está instalado (ou não está no PATH).
    NoGit,
    /// A pasta do projeto não está num repositório do git.
    NotRepository,
    /// O repositório não tem tag nenhuma antes do commit atual.
    NoTag,
    /// A tag não é uma versão ([`is_valid_version`]); vem o nome dela.
    Invalid(String),
}

impl std::fmt::Display for GitTagError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GitTagError::NoGit => f.write_str("o git não foi encontrado"),
            GitTagError::NotRepository => f.write_str("a pasta do projeto não está num repositório do git"),
            GitTagError::NoTag => f.write_str("o repositório não tem tag"),
            GitTagError::Invalid(tag) => write!(f, "a tag {tag} não é uma versão (1.2.0, v1.2.0-beta.1)"),
        }
    }
}

/// De que tags sai a versão: a série (`publish.tag_prefix`) e o número de desenvolvimento fora
/// de uma tag limpa (`publish.dev_version_after_tag`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagSeries {
    /// O começo das tags da série (`Client-v`, num repositório que também tem `Server-v*`),
    /// tirado da versão. Vazio: qualquer tag, sem o `v` do começo.
    pub prefix: String,
    /// Fora de uma tag limpa (commits depois dela, ou alteração pendente), o número seguinte
    /// com `-dev` ([`next_dev_version`]).
    pub dev_after_tag: bool,
}

impl TagSeries {
    /// Do JSON do `.aylisproj` (`publish.tag_prefix` e `publish.dev_version_after_tag`).
    pub fn of_value(value: &serde_json::Value) -> TagSeries {
        TagSeries {
            prefix: value["publish"]["tag_prefix"].as_str().unwrap_or("").trim().to_string(),
            dev_after_tag: value["publish"]["dev_version_after_tag"] == serde_json::Value::Bool(true),
        }
    }
}

/// A versão da última tag do git alcançável do commit atual (`git describe --tags --abbrev=0`),
/// sem o `v` do começo (`v1.4.0` → `1.4.0`). O `git` roda como processo, com os argumentos
/// separados (nunca por shell).
pub fn git_tag(dir: &Path) -> Result<String, GitTagError> {
    git_version(dir, &TagSeries::default())
}

/// A versão da última tag da série alcançável do commit atual (`git describe --tags --long
/// --match "<prefixo>*"`), sem o prefixo (`Client-v1.0.0.28` → `1.0.0.28`; sem prefixo, sem o
/// `v` do começo). Com `dev_after_tag`, fora de uma tag limpa (commits depois dela, ou
/// alteração pendente nos arquivos do git), o número seguinte com `-dev`: o build de
/// desenvolvimento nunca se passa pela versão publicada.
pub fn git_version(dir: &Path, series: &TagSeries) -> Result<String, GitTagError> {
    let pattern = format!("{}*", series.prefix);
    let mut args = vec!["describe", "--tags", "--long"];
    if !series.prefix.is_empty() {
        args.extend(["--match", pattern.as_str()]);
    }
    if series.dev_after_tag {
        args.push("--dirty");
    }
    let output = git(dir, &args).map_err(|_| GitTagError::NoGit)?;
    if !output.status.success() {
        // O `rev-parse` separa "sem repositório" de "sem tag" sem ler o texto do git (que muda
        // com o idioma).
        let inside = git(dir, &["rev-parse", "--is-inside-work-tree"]).is_ok_and(|o| o.status.success());
        return Err(if inside { GitTagError::NoTag } else { GitTagError::NotRepository });
    }
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    // `<tag>-<commits depois dela>-g<hash>[-dirty]`: a tag pode ter `-` (`v2.0.0-beta.1`), então
    // se corta pelo fim.
    let (described, dirty) = match text.strip_suffix("-dirty") {
        Some(rest) => (rest, true),
        None => (text.as_str(), false),
    };
    let mut parts = described.rsplitn(3, '-');
    let (_hash, after, tag) = (parts.next(), parts.next().and_then(|n| n.parse::<u32>().ok()), parts.next());
    let (Some(after), Some(tag)) = (after, tag) else { return Err(GitTagError::Invalid(text)) };
    let version = match series.prefix.as_str() {
        "" => tag.strip_prefix(['v', 'V']).unwrap_or(tag),
        prefix => tag.strip_prefix(prefix).unwrap_or(tag),
    };
    if !is_valid_version(version) {
        return Err(GitTagError::Invalid(tag.to_string()));
    }
    Ok(if series.dev_after_tag && (after > 0 || dirty) { next_dev_version(version) } else { version.to_string() })
}

/// O número de desenvolvimento depois de uma versão: o último número da parte numérica + 1, sem
/// a pré-release, e `-dev` no texto (`1.0.0.28` → `1.0.0.29-dev`, `2.0.0-beta.1` →
/// `2.0.1-dev`). Os dados de versão do `.exe` levam só os números ([`version_numbers`]).
pub fn next_dev_version(version: &str) -> String {
    let mut parts: Vec<u32> = version_core(version).split('.').map(|p| p.parse().unwrap_or(0)).collect();
    if let Some(last) = parts.last_mut() {
        *last = (*last + 1).min(65535);
    }
    format!("{}-dev", parts.iter().map(u32::to_string).collect::<Vec<_>>().join("."))
}

/// Os arquivos do git que mudam quando a última tag pode mudar: o `HEAD` (troca de ramo), as
/// tags soltas e as empacotadas; com `commits`, o registro do `HEAD` (cada commit, para o
/// `-dev`). Só os que existem (o cargo refaria o build sempre por um que não existe).
fn git_watched(dir: &Path, commits: bool) -> Vec<PathBuf> {
    let Ok(output) = git(dir, &["rev-parse", "--absolute-git-dir", "--git-common-dir"]) else { return Vec::new() };
    if !output.status.success() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&output.stdout).to_string();
    let mut lines = text.lines().map(|l| dir.join(l.trim()));
    let (Some(git_dir), Some(common)) = (lines.next(), lines.next()) else { return Vec::new() };
    let log = commits.then(|| git_dir.join("logs").join("HEAD"));
    [git_dir.join("HEAD"), common.join("refs").join("tags"), common.join("packed-refs")].into_iter().chain(log).filter(|p| p.exists()).collect()
}

/// O `git` na pasta, sem janela de console no Windows (a IDE chama pela publicação).
fn git(dir: &Path, args: &[&str]) -> std::io::Result<std::process::Output> {
    let mut command = std::process::Command::new("git");
    command.arg("-C").arg(dir).args(args).stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command.output()
}

/// Uma versão de app que a publicação aceita: números separados por ponto (`1.2.0`) e,
/// opcional, a pré-release depois do `-` (`1.2.0-beta.1`, `2.0.0-rc.2`) e o build depois do
/// `+`, com letras, números, `.` e `-`, como no versionamento semântico (pedido do autor em
/// 17/11: o NoOBS usa `x.y.z-beta`). Onde o sistema só aceita números (o `.msi`, o iOS, os
/// dados de versão do `.exe`), vai a parte de antes do `-`.
pub fn is_valid_version(version: &str) -> bool {
    let (rest, build) = match version.split_once('+') {
        Some((r, b)) => (r, Some(b)),
        None => (version, None),
    };
    let (core, pre) = match rest.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (rest, None),
    };
    let label = |s: &str| !s.is_empty() && s.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    !core.is_empty() && core.split('.').count() <= 4 && core.split('.').all(|p| !p.is_empty() && p.len() <= 5 && p.chars().all(|c| c.is_ascii_digit())) && pre.is_none_or(label) && build.is_none_or(label)
}

/// O ícone declarado no `.aylisproj` (`publish.icon`).
fn icon_of(project: &Path) -> Option<String> {
    let text = std::fs::read_to_string(project).ok()?;
    let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    value["publish"]["icon"].as_str().filter(|s| !s.is_empty()).map(str::to_string)
}

// ---------------------------------------------------------------------------
// Pacote

/// Empacota o `.aylisproj` e as pastas [`PACKED_DIRS`] de `dir`. Os nomes ficam relativos
/// à pasta, com `/` (`forms/clientes.json`); o `.aylisproj` vai como está.
pub fn pack(dir: &Path) -> Result<Vec<u8>, String> {
    pack_with(dir, &std::collections::BTreeMap::new())
}

/// Como [`pack`], com alguns arquivos trocados (ou acrescentados) por `replaced`: o nome no
/// pacote (`assets/icons/material.txt`) → o conteúdo.
pub fn pack_with(dir: &Path, replaced: &std::collections::BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>, String> {
    pack_filtered(dir, replaced, &[])
}

/// Como [`pack_with`], sem o que está nas pastas `skip` (`assets/docs-i18n`).
fn pack_filtered(dir: &Path, replaced: &std::collections::BTreeMap<String, Vec<u8>>, skip: &[String]) -> Result<Vec<u8>, String> {
    let mut files = Vec::new();
    if let Some(project) = find_project(dir) {
        let name = project.file_name().and_then(|n| n.to_str()).ok_or("nome do .aylisproj")?.to_string();
        files.push((name, project));
    }
    for sub in PACKED_DIRS {
        collect(&dir.join(sub), sub, &mut files)?;
    }
    files.retain(|(name, _)| !skip.iter().any(|s| name.starts_with(&format!("{s}/"))));
    let added: Vec<String> = replaced.keys().filter(|n| !files.iter().any(|(f, _)| f == *n)).cloned().collect();
    files.extend(added.into_iter().map(|name| (name, PathBuf::new())));
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = Vec::from(&MAGIC[..]);
    out.extend_from_slice(&(files.len() as u32).to_le_bytes());
    for (name, path) in files {
        let data = match replaced.get(&name) {
            Some(data) => data.clone(),
            None => std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?,
        };
        out.extend_from_slice(&(name.len() as u32).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&(data.len() as u64).to_le_bytes());
        out.extend_from_slice(&data);
    }
    Ok(out)
}

fn collect(dir: &Path, prefix: &str, files: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Ok(()) };
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        // Arquivos ocultos e temporários de editores ficam de fora.
        if name.starts_with('.') || name.ends_with('~') {
            continue;
        }
        let relative = format!("{prefix}/{name}");
        // O crate de um pacote de código (`packages/<Nome>/crate`) é compilado no app, não
        // embutido (só o `package.json` dele vai).
        if path.is_dir() && name == "crate" && prefix.starts_with("packages/") && prefix.matches('/').count() == 1 {
            continue;
        }
        if path.is_dir() {
            collect(&path, &relative, files)?;
        } else {
            files.push((relative, path));
        }
    }
    Ok(())
}

/// Lê um pacote feito por [`pack`]: (nome, conteúdo) de cada arquivo.
pub fn unpack(bytes: &[u8]) -> Result<Vec<(String, &[u8])>, String> {
    let bad = || "pacote do projeto inválido".to_string();
    let rest = bytes.strip_prefix(&MAGIC[..]).ok_or_else(bad)?;
    let (count, mut rest) = take_u32(rest).ok_or_else(bad)?;
    let mut files = Vec::with_capacity(count as usize);
    for _ in 0..count {
        let (len, r) = take_u32(rest).ok_or_else(bad)?;
        let (name, r) = r.split_at_checked(len as usize).ok_or_else(bad)?;
        let name = std::str::from_utf8(name).map_err(|_| bad())?.to_string();
        let (len, r) = r.split_at_checked(8).ok_or_else(bad)?;
        let len = u64::from_le_bytes(len.try_into().expect("8 bytes")) as usize;
        let (data, r) = r.split_at_checked(len).ok_or_else(bad)?;
        files.push((name, data));
        rest = r;
    }
    Ok(files)
}

fn take_u32(bytes: &[u8]) -> Option<(u32, &[u8])> {
    let (n, rest) = bytes.split_at_checked(4)?;
    Some((u32::from_le_bytes(n.try_into().ok()?), rest))
}

// ---------------------------------------------------------------------------
// Ícone do Windows

/// Tamanho de um PNG (do cabeçalho IHDR).
pub fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    if png.len() < 24 || &png[..8] != b"\x89PNG\r\n\x1a\n" || &png[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(png[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(png[20..24].try_into().ok()?);
    Some((w, h))
}

/// Um arquivo `.ico` com o PNG dentro (o Windows aceita PNG em ícones desde o Vista).
pub fn ico(png: &[u8]) -> Result<Vec<u8>, String> {
    let (w, h) = check_icon(png)?;
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0, 1, 0]); // ICONDIR: reservado, tipo 1 (ícone), 1 imagem
    out.extend_from_slice(&[dim(w), dim(h), 0, 0]);
    out.extend_from_slice(&1u16.to_le_bytes()); // planos
    out.extend_from_slice(&32u16.to_le_bytes()); // bits por pixel
    out.extend_from_slice(&(png.len() as u32).to_le_bytes());
    out.extend_from_slice(&22u32.to_le_bytes()); // a imagem começa depois dos 6 + 16 bytes
    out.extend_from_slice(png);
    Ok(out)
}

fn check_icon(png: &[u8]) -> Result<(u32, u32), String> {
    let (w, h) = png_size(png).ok_or("não é um PNG")?;
    if w > 256 || h > 256 {
        return Err(format!("o ícone tem {w}×{h}; o Windows aceita até 256×256"));
    }
    Ok((w, h))
}

/// Largura ou altura no formato do ícone (256 vira 0).
fn dim(n: u32) -> u8 {
    if n >= 256 { 0 } else { n as u8 }
}

/// Um arquivo de recursos (`.res`) com o ícone do aplicativo: `RT_ICON` 1 e `RT_GROUP_ICON`
/// 1 (o primeiro grupo é o ícone que o Explorer mostra).
pub fn icon_res(png: &[u8]) -> Result<Vec<u8>, String> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    let (w, h) = check_icon(png)?;
    let mut group = Vec::new();
    group.extend_from_slice(&[0, 0, 1, 0, 1, 0]); // GRPICONDIR
    group.extend_from_slice(&[dim(w), dim(h), 0, 0]);
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&32u16.to_le_bytes());
    group.extend_from_slice(&(png.len() as u32).to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes()); // id do RT_ICON
    let mut out = Vec::new();
    // Todo .res começa com uma entrada vazia (assim o linker reconhece o formato de 32 bits).
    resource(&mut out, 0, 0, 0, &[]);
    resource(&mut out, RT_ICON, 1, 0x1010, png);
    resource(&mut out, RT_GROUP_ICON, 1, 0x1030, &group);
    Ok(out)
}

/// As imagens de um arquivo `.ico`: (largura, altura, bytes da imagem — PNG ou BMP).
pub fn ico_images(ico: &[u8]) -> Result<Vec<(u32, u32, &[u8])>, String> {
    let u16_at = |i: usize| ico.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |i: usize| ico.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    if u16_at(0) != Some(0) || u16_at(2) != Some(1) {
        return Err("não é um arquivo .ico".into());
    }
    let count = u16_at(4).unwrap_or(0) as usize;
    (0..count)
        .map(|i| {
            let entry = 6 + 16 * i;
            let size = |b: u8| if b == 0 { 256 } else { b as u32 };
            let (w, h) = (size(*ico.get(entry).ok_or("ícone truncado")?), size(*ico.get(entry + 1).ok_or("ícone truncado")?));
            let len = u32_at(entry + 8).ok_or("ícone truncado")? as usize;
            let offset = u32_at(entry + 12).ok_or("ícone truncado")? as usize;
            let data = ico.get(offset..offset + len).ok_or("ícone truncado")?;
            Ok((w, h, data))
        })
        .collect()
}

/// A maior imagem PNG de um `.ico` (o ícone da janela, que pede PNG).
pub fn ico_largest_png(ico: &[u8]) -> Option<&[u8]> {
    ico_images(ico).ok()?.into_iter().filter(|(_, _, d)| png_size(d).is_some()).max_by_key(|(w, h, _)| w * h).map(|(_, _, d)| d)
}

/// O `.res` de um `.ico` com todos os tamanhos (o Explorer escolhe o de cada lugar).
pub fn ico_res(ico: &[u8]) -> Result<Vec<u8>, String> {
    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    let images = ico_images(ico)?;
    let mut group = Vec::new();
    group.extend_from_slice(&[0, 0, 1, 0]); // GRPICONDIR: reservado, tipo 1
    group.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut out = Vec::new();
    resource(&mut out, 0, 0, 0, &[]);
    for (i, (w, h, data)) in images.iter().enumerate() {
        let id = i as u16 + 1;
        let entry = 6 + 16 * i;
        // A entrada do grupo é a do .ico (14 bytes) com o id no lugar do deslocamento.
        group.extend_from_slice(&[dim(*w), dim(*h)]);
        group.extend_from_slice(&ico[entry + 2..entry + 12]);
        group.extend_from_slice(&id.to_le_bytes());
        resource(&mut out, RT_ICON, id, 0x1010, data);
    }
    resource(&mut out, RT_GROUP_ICON, 1, 0x1030, &group);
    Ok(out)
}

/// Uma entrada do `.res` com tipo e nome numéricos.
fn resource(out: &mut Vec<u8>, kind: u16, name: u16, flags: u16, data: &[u8]) {
    resource_in(out, kind, name, flags, 0, data);
}

/// Como [`resource`], com o idioma (`0x0416`; 0 é o neutro).
fn resource_in(out: &mut Vec<u8>, kind: u16, name: u16, flags: u16, language: u16, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes()); // DataSize
    out.extend_from_slice(&32u32.to_le_bytes()); // HeaderSize
    for id in [kind, name] {
        out.extend_from_slice(&0xFFFFu16.to_le_bytes());
        out.extend_from_slice(&id.to_le_bytes());
    }
    out.extend_from_slice(&0u32.to_le_bytes()); // DataVersion
    out.extend_from_slice(&flags.to_le_bytes()); // MemoryFlags
    out.extend_from_slice(&language.to_le_bytes()); // LanguageId
    out.extend_from_slice(&0u32.to_le_bytes()); // Version
    out.extend_from_slice(&0u32.to_le_bytes()); // Characteristics
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

/// As entradas de um `.res` com tipo e nome numéricos: (tipo, nome, idioma, dados). Para
/// conferir o que [`icon_res`], [`ico_res`] e [`add_version`] gravam.
pub fn res_entries(res: &[u8]) -> Result<Vec<(u16, u16, u16, &[u8])>, String> {
    let bad = || "arquivo .res inválido".to_string();
    let u16_at = |i: usize| res.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |i: usize| res.get(i..i + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let mut entries = Vec::new();
    let mut at = 0;
    while at < res.len() {
        let size = u32_at(at).ok_or_else(bad)? as usize;
        let header = u32_at(at + 4).ok_or_else(bad)? as usize;
        if header != 32 || u16_at(at + 8) != Some(0xFFFF) || u16_at(at + 12) != Some(0xFFFF) {
            return Err("entrada do .res com nome em texto (não esperada aqui)".into());
        }
        let kind = u16_at(at + 10).ok_or_else(bad)?;
        let name = u16_at(at + 14).ok_or_else(bad)?;
        let language = u16_at(at + 22).ok_or_else(bad)?;
        let data = res.get(at + header..at + header + size).ok_or_else(bad)?;
        entries.push((kind, name, language, data));
        at += (header + size).next_multiple_of(4);
    }
    Ok(entries)
}

// ---------------------------------------------------------------------------
// Dados de versão do Windows (VERSIONINFO)

/// Os dados de versão do `.exe` (Propriedades → Detalhes no Explorer). Antivírus e o
/// SmartScreen olham para eles: executável sem empresa nem produto parece mais suspeito.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VersionInfo {
    pub company: String,
    pub description: String,
    /// A versão como o projeto escreve (`1.2.0-beta`); vai assim nos textos e com 4 números
    /// ([`version4`]) na parte fixa.
    pub version: String,
    pub product: String,
    pub copyright: String,
    /// O nome do `.exe` publicado (`Vendas.exe`).
    pub original_filename: String,
    pub internal_name: String,
    /// O idioma dos textos: `0x0416` (português do Brasil) ou `0x0409` (inglês).
    pub language: u16,
}

impl VersionInfo {
    /// Do `.aylisproj` (o nome do app, a versão, o `publish.publisher`, a `publish.description`
    /// e o `publish.copyright`), como o instalador: sem fabricante, o nome do app. `None` se o projeto não puder ser lido.
    pub fn of_project(project: &Path) -> Option<VersionInfo> {
        let text = std::fs::read_to_string(project).ok()?;
        let value: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
        Some(Self::of_value(&value))
    }

    /// Como [`VersionInfo::of_project`], do JSON já lido.
    pub fn of_value(value: &serde_json::Value) -> VersionInfo {
        let text = |v: &serde_json::Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
        let app = text(&value["publish"]["app_name"]).or_else(|| text(&value["name"])).unwrap_or_else(|| "app".into());
        let version = text(&value["publish"]["version"]).unwrap_or_else(|| "1.0.0".into());
        let company = text(&value["publish"]["publisher"]).unwrap_or_else(|| app.clone());
        let locale = value["locale"].as_str().unwrap_or("");
        let language = if locale.is_empty() || locale.to_ascii_lowercase().starts_with("pt") { 0x0416 } else { 0x0409 };
        let exe = format!("{}.exe", file_name(&app));
        // A descrição e os direitos do projeto; sem eles, o nome do app e "© empresa".
        let description = text(&value["publish"]["description"]).unwrap_or_else(|| app.clone());
        let copyright = text(&value["publish"]["copyright"]).unwrap_or_else(|| format!("© {company}"));
        // O produto pode ser outro que o nome do `.exe` (`publish.product_name`).
        let product = text(&value["publish"]["product_name"]).unwrap_or(app);
        VersionInfo {
            copyright,
            company,
            description,
            version,
            product,
            original_filename: exe.clone(),
            internal_name: exe,
            language,
        }
    }

    /// Os textos do StringFileInfo, na ordem gravada (os vazios ficam de fora).
    pub fn strings(&self) -> Vec<(&'static str, &str)> {
        [
            ("CompanyName", self.company.as_str()),
            ("FileDescription", &self.description),
            ("FileVersion", &self.version),
            ("InternalName", &self.internal_name),
            ("LegalCopyright", &self.copyright),
            ("OriginalFilename", &self.original_filename),
            ("ProductName", &self.product),
            ("ProductVersion", &self.version),
        ]
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .collect()
    }
}

/// Nome de arquivo seguro para o nome do aplicativo (`Vendas: 2024` → `Vendas 2024`): o do
/// `.exe` publicado.
pub fn file_name(name: &str) -> String {
    let clean: String = name.chars().filter(|c| !r#"<>:"/\|?*"#.contains(*c) && !c.is_control()).collect();
    let clean = clean.trim().trim_end_matches('.').to_string();
    if clean.is_empty() { "app".into() } else { clean }
}

/// A parte numérica da versão, sem a pré-release nem o build (`1.2.0-beta.1+42` → `1.2.0`):
/// a que o Windows, o `.msi` e o iOS aceitam e comparam.
pub fn version_core(version: &str) -> &str {
    version.split(['-', '+']).next().unwrap_or("").trim()
}

/// Os 4 números da versão (`0.52.7-beta.1` → `[0, 52, 7, 0]`), como os dados de versão pedem
/// (cada um até 65535). Só a parte de antes do `-`: o número da beta não pode entrar como a
/// quarta parte, senão a beta (`1.2.0.1`) passaria a final (`1.2.0.0`).
pub fn version_numbers(version: &str) -> [u16; 4] {
    let mut parts = [0u16; 4];
    for (slot, p) in parts.iter_mut().zip(version_core(version).split('.')) {
        *slot = p.chars().take_while(char::is_ascii_digit).collect::<String>().parse::<u32>().unwrap_or(0).min(65535) as u16;
    }
    parts
}

/// A versão com 4 partes numéricas (`0.52.7-beta` → `0.52.7.0`).
pub fn version4(version: &str) -> String {
    version_numbers(version).map(|n| n.to_string()).join(".")
}

/// Acrescenta o `RT_VERSION` 1 a um `.res` (o do ícone ou um vazio).
pub fn add_version(res: &mut Vec<u8>, info: &VersionInfo) {
    const RT_VERSION: u16 = 16;
    if res.is_empty() {
        resource(res, 0, 0, 0, &[]);
    }
    resource_in(res, RT_VERSION, 1, 0x0030, info.language, &version_data(info));
}

/// Um `.res` só com os dados de versão.
pub fn version_res(info: &VersionInfo) -> Vec<u8> {
    let mut res = Vec::new();
    add_version(&mut res, info);
    res
}

/// O texto em UTF-16 com o zero do fim.
fn utf16z(text: &str) -> Vec<u8> {
    text.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}

/// Um bloco do VERSIONINFO: `wLength`, `wValueLength`, `wType`, a chave, o valor e os filhos,
/// cada parte começando em múltiplo de 4 (contado do início do bloco, que também está
/// alinhado).
fn version_block(key: &str, value: &[u8], value_len: u16, text: bool, children: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0, 0];
    out.extend_from_slice(&value_len.to_le_bytes());
    out.extend_from_slice(&u16::from(text).to_le_bytes());
    out.extend_from_slice(&utf16z(key));
    let pad = |out: &mut Vec<u8>| out.resize(out.len().next_multiple_of(4), 0);
    pad(&mut out);
    out.extend_from_slice(value);
    for child in children {
        pad(&mut out);
        out.extend_from_slice(child);
    }
    let len = out.len() as u16;
    out[..2].copy_from_slice(&len.to_le_bytes());
    out
}

/// Os dados do `RT_VERSION` (VS_VERSIONINFO com VS_FIXEDFILEINFO, StringFileInfo e
/// VarFileInfo), como o `rc.exe` grava.
pub fn version_data(info: &VersionInfo) -> Vec<u8> {
    let [a, b, c, d] = version_numbers(&info.version).map(u32::from);
    let mut fixed = Vec::with_capacity(52);
    for n in [
        0xFEEF04BD,      // dwSignature
        0x0001_0000,     // dwStrucVersion
        a << 16 | b,     // dwFileVersionMS
        c << 16 | d,     // dwFileVersionLS
        a << 16 | b,     // dwProductVersionMS
        c << 16 | d,     // dwProductVersionLS
        0x3F,            // dwFileFlagsMask
        0,               // dwFileFlags
        0x0004_0004,     // dwFileOS: VOS_NT_WINDOWS32
        1,               // dwFileType: VFT_APP
        0,               // dwFileSubtype
        0,               // dwFileDateMS
        0,               // dwFileDateLS
    ] {
        fixed.extend_from_slice(&u32::to_le_bytes(n));
    }
    const UNICODE: u16 = 1200; // a página de código dos textos (UTF-16)
    let strings: Vec<Vec<u8>> = info
        .strings()
        .into_iter()
        .map(|(key, value)| version_block(key, &utf16z(value), value.encode_utf16().count() as u16 + 1, true, &[]))
        .collect();
    let table = version_block(&format!("{:04X}{UNICODE:04X}", info.language), &[], 0, true, &strings);
    let string_info = version_block("StringFileInfo", &[], 0, true, &[table]);
    let mut translation = info.language.to_le_bytes().to_vec();
    translation.extend_from_slice(&UNICODE.to_le_bytes());
    let var = version_block("Translation", &translation, 4, false, &[]);
    let var_info = version_block("VarFileInfo", &[], 0, true, &[var]);
    version_block("VS_VERSION_INFO", &fixed, 52, false, &[string_info, var_info])
}

/// Lê os dados do `RT_VERSION`: a versão fixa (4 números) e os textos (chave, valor) de todas
/// as tabelas. Para os testes e para conferir um `.exe` publicado.
pub fn read_version_data(data: &[u8]) -> Result<([u16; 4], Vec<(String, String)>), String> {
    let bad = || "VERSIONINFO inválido".to_string();
    let u16_at = |d: &[u8], i: usize| d.get(i..i + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    // A chave de um bloco e onde começa o que vem depois dela (alinhado em 4).
    fn key_of(block: &[u8]) -> Option<(String, usize)> {
        let mut units = Vec::new();
        let mut i = 6;
        loop {
            let u = u16::from_le_bytes([*block.get(i)?, *block.get(i + 1)?]);
            i += 2;
            if u == 0 {
                break;
            }
            units.push(u);
        }
        Some((String::from_utf16_lossy(&units), i.next_multiple_of(4)))
    }
    let split = |d: &'_ [u8]| -> Option<Vec<std::ops::Range<usize>>> {
        let mut out = Vec::new();
        let mut at = 0;
        while at + 6 <= d.len() {
            let len = u16_at(d, at)? as usize;
            if len == 0 {
                break;
            }
            out.push(at..(at + len).min(d.len()));
            at = (at + len).next_multiple_of(4);
        }
        Some(out)
    };
    let len = u16_at(data, 0).ok_or_else(bad)? as usize;
    let root = data.get(..len).ok_or_else(bad)?;
    let (key, at) = key_of(root).ok_or_else(bad)?;
    if key != "VS_VERSION_INFO" || u16_at(root, 2) != Some(52) {
        return Err(bad());
    }
    let fixed = root.get(at..at + 52).ok_or_else(bad)?;
    let dword = |i: usize| u32::from_le_bytes([fixed[i], fixed[i + 1], fixed[i + 2], fixed[i + 3]]);
    if dword(0) != 0xFEEF04BD {
        return Err(bad());
    }
    let numbers = [(dword(8) >> 16) as u16, dword(8) as u16, (dword(12) >> 16) as u16, dword(12) as u16];
    let mut strings = Vec::new();
    let children = &root[(at + 52).next_multiple_of(4).min(root.len())..];
    for r in split(children).ok_or_else(bad)? {
        let block = &children[r];
        let (key, at) = key_of(block).ok_or_else(bad)?;
        if key != "StringFileInfo" {
            continue;
        }
        let tables = &block[at.min(block.len())..];
        for r in split(tables).ok_or_else(bad)? {
            let table = &tables[r];
            let (_, at) = key_of(table).ok_or_else(bad)?;
            let items = &table[at.min(table.len())..];
            for r in split(items).ok_or_else(bad)? {
                let item = &items[r];
                let (key, at) = key_of(item).ok_or_else(bad)?;
                let units: Vec<u16> = item[at.min(item.len())..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
                strings.push((key, String::from_utf16_lossy(&units)));
            }
        }
    }
    Ok((numbers, strings))
}

/// As classes do `classes! { ... }` do crate `aylis` (o texto de `crates/aylis/src/lib.rs`) com a
/// categoria da paleta de cada uma, na ordem (uma por linha:
/// `Button: aylis_controls::Button => "Standard",`). As demonstrações da documentação
/// (`aylis-demos`) fazem um wasm por categoria.
pub fn class_categories(facade: &str) -> Vec<(&str, &str)> {
    let body = facade.split_once("classes! {\n").map_or("", |(_, b)| b);
    let mut out: Vec<(&str, &str)> = body
        .lines()
        .take_while(|l| l.trim() != "}")
        .filter_map(|line| {
            let line = line.trim();
            let line = if line.starts_with("#[") { line.split_once("] ").map_or(line, |(_, rest)| rest) } else { line };
            let (name, rest) = line.split_once(':')?;
            let category = rest.split_once("=> \"")?.1.split('"').next()?;
            Some((name.trim(), category))
        })
        .collect();
    // As que têm função própria depois da lista (com subtipos, como o `ElectricalSymbol`):
    // `pub fn Nome(ui: &mut Ui) {` e, na linha de baixo, `ui.register_class::<...>("Categoria")`.
    let mut lines = body.lines().skip_while(|l| l.trim() != "}").peekable();
    while let Some(line) = lines.next() {
        let Some(name) = line.trim().strip_prefix("pub fn ").and_then(|r| r.strip_suffix("(ui: &mut Ui) {")) else { continue };
        let category = lines.peek().and_then(|next| next.split_once(">(\"")).and_then(|(_, r)| r.split('"').next());
        if let Some(category) = category {
            out.push((name, category));
        }
    }
    out
}

/// Para o `build.rs` de uma página com a documentação ao vivo (a Landing): grava em
/// `OUT_DIR/demo_classes.rs` a função `register(ui)` com as classes das famílias `categories`
/// (as categorias da paleta) que rodam no navegador e não pedem feature do `aylis`. A página
/// as mostra no próprio wasm, sem baixar o wasm da família (o núcleo viria de novo); as outras
/// famílias continuam no `aylis-demos`. `facade` é o `crates/aylis/src/lib.rs`.
pub fn demo_classes(facade: &Path, categories: &[&str]) {
    println!("cargo:rerun-if-changed={}", facade.display());
    let text = std::fs::read_to_string(facade).unwrap_or_else(|e| panic!("ler {}: {e}", facade.display()));
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("rode pelo cargo (build.rs)"));
    std::fs::write(out.join("demo_classes.rs"), demo_classes_source(&text, categories)).expect("gravar demo_classes.rs");
}

/// O código de [`demo_classes`].
pub fn demo_classes_source(facade: &str, categories: &[&str]) -> String {
    let mut out = String::from("// Gerado pelo aylis-build: as classes das famílias da documentação ao vivo.\npub fn register(ui: &mut ::aylis::core::Ui) {\n    let _ = &ui;\n");
    for (class, category) in class_categories(facade) {
        if categories.contains(&category) && feature_of(class) == Some("") && demo_on_web(class) {
            out.push_str(&format!("    ::aylis::classes::{class}(ui);\n"));
        }
    }
    out.push_str("}\n");
    out
}

/// A feature do `aylis-demos` que liga o que a classe pede no `aylis` (`None`: nenhuma).
pub fn demo_feature(class: &str) -> Option<&'static str> {
    match CLASSES.iter().find(|(c, _)| *c == class).map_or("", |(_, f)| *f) {
        "data" | "dbcontrols" | "providers" => Some("data"),
        // Só a família do relatório leva o krilla no wasm dela.
        "pdf" => Some("pdf"),
        "media" => Some("media"),
        "vector" => Some("vector"),
        "markdown" => Some("markdown"),
        "docview" => Some("docview"),
        "3d" => Some("3d"),
        _ => None,
    }
}

/// A classe pode ser mostrada nas demonstrações do navegador: roda na web e não depende de uma
/// feature do `aylis` que não existe lá (bandeja, MCP, NFC e Bluetooth do desktop, WebView).
pub fn demo_on_web(class: &str) -> bool {
    let feature = CLASSES.iter().find(|(c, _)| *c == class).map_or("", |(_, f)| *f);
    let web = class_platforms(class).is_none_or(|p| p.contains(&Platform::Web));
    web && (feature.is_empty() || demo_feature(class).is_some())
}

#[cfg(test)]
mod metadata_tests {
    #[test]
    fn the_project_folder_comes_from_the_cargo_metadata() {
        let cargo = "[package]\nname = \"console\"\n\n[package.metadata.aylis]\nproject = \"../app\"\n\n[dependencies]\nproject = \"x\"\n";
        assert_eq!(super::metadata_project(cargo).as_deref(), Some("../app"));
        assert_eq!(super::metadata_project("[package]\nname = \"a\"\n"), None);
    }
}
