//! `aylis-tool`: o Executar e o Publicar da IDE na linha de comando.
//!
//! ```text
//! aylis-tool check [--python] [--target desktop|linux|windows-arm64|android|web|ios]...
//! aylis-tool run <projeto.aylisproj> [--target ...] [--language go] [--device] [--serial s] [--coverage]
//! aylis-tool publish <projeto.aylisproj> [--target ...] [--out pasta] [--debug] [--features a,b] [--abis arm64-v8a,armeabi-v7a]
//! aylis-tool clean [--days 7] [--target pasta] [--project projeto.aylisproj]
//! aylis-tool installer-ide [--out pasta] [--skip-build] [--with-packages nome,...|all]
//! aylis-tool stop-installed --dir pasta [--started-before filetime]   o instalador encerra a IDE e o MCP
//! aylis-tool translations [--apply tabela.tsv] [--templates] [--messages] [--unused]
//! aylis-tool new <pasta> <nome> [linguagem] [--kind app|console|service|library]
//! aylis-tool load-library <biblioteca> [função]
//! aylis-tool generate <projeto.aylisproj>
//! aylis-tool rename-project <projeto.aylisproj> <nome novo> [--new-identifier]
//! aylis-tool script <projeto.aylisproj> <roteiro.json> [--language go] [--output estado.json] [--profile]
//! aylis-tool setup <linguagem>... | --all  instala o compilador, o depurador e o servidor de linguagem
//! aylis-tool ibge <pasta> [--offline]     os dados do exemplo do IBGE (examples/IBGE/assets/dados)
//! aylis-tool packages list|install|remove|sources|pack|update|env   os pacotes de ferramentas
//! aylis-tool lint [--all] [--update-baseline]   as diretrizes do CLAUDE.md checáveis por programa
//! aylis-tool coverage-check lcov.info --platform linux [--update] [--summary arquivo.md]
//! aylis-tool recording-to-test sessao.aylisrec [--out roteiro.json] [--no-waits]
//! aylis-tool ide-script roteiro.json [--headless]  ferramentas do MCP da IDE em sequência
//! aylis-tool handler-times <base.json> <estado.json>... [--update] [--summary arquivo.md]
//! aylis-tool test-all [--all] [--jobs n] [-p pacote]... [--report arquivo.json] [--timeout minutos]  a bateria sem repetir o que não mudou
//! aylis-tool browser-test <testes.wasm> [filtro...]  os testes de um .wasm no Edge ou no Chrome sem janela (runner do cargo)
//! ```

use std::path::PathBuf;
use std::process::ExitCode;

use aylis_project::{Language, Project};
use aylis_tools::env::{self, Status};
use aylis_tools::process::{Event, Level};
use aylis_tools::{Control, Target, publish, run};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // Os comandos que compilam ou rodam ferramentas veem as dos pacotes do Aylis (o Rust de
    // `~/.aylis/tools`), como a IDE: sem isso, o `aylis-tool build` não achava o `cargo` que o
    // `aylis-tool setup rust` acabou de instalar (testado no Fedora em 20/11).
    if matches!(args.first().map(String::as_str), Some("check" | "build" | "run" | "publish" | "test" | "debug-android" | "agent-run" | "ci-ios")) {
        aylis_tools::setup::refresh_path();
    }
    // A versão, para relatar problemas (antes imprimia o uso inteiro, como erro).
    if matches!(args.first().map(String::as_str), Some("--version" | "-V" | "version")) {
        println!("aylis-tool {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let result = match args.first().map(String::as_str) {
        Some("check") => check(&args[1..]),
        // Os textos da IDE e as mensagens do núcleo sem tradução; com --apply, acrescenta as da
        // tabela; com --unused, as chaves da IDE que nenhum fonte usa.
        Some("translations") => {
            let root = aylis_tools::aylis_root();
            let flag = |f: &str| args.iter().any(|a| a == f);
            match value_of(&args[1..], "--apply") {
                Some(table) => std::fs::read_to_string(&table)
                    .map_err(|e| format!("{table}: {e}"))
                    .and_then(|t| aylis_tools::translations::apply(&root, &t))
                    .map(|n| println!("{} textos acrescentados na IDE, {} nas mensagens do núcleo", n.ide, n.messages)),
                None if flag("--unused") => {
                    // Só a lista, para a revisão antes da release (há falsos positivos).
                    let u = aylis_tools::translations::unused(&root);
                    for s in &u.keys {
                        println!("{s}");
                    }
                    if !u.elsewhere.is_empty() {
                        println!("# sem literal na IDE, mas com literal em outro crate (provavelmente em uso):");
                        for (s, file) in &u.elsewhere {
                            println!("# {s}\t{}", file.display());
                        }
                    }
                    eprintln!("{} chaves sem literal nos fontes da IDE; {} só em outro crate", u.keys.len(), u.elsewhere.len());
                    Ok(())
                }
                None => {
                    let messages_only = flag("--messages");
                    let list = if flag("--templates") {
                        aylis_tools::translations::missing_templates(&root)
                    } else if messages_only {
                        Vec::new()
                    } else {
                        aylis_tools::translations::missing(&root)
                    };
                    for s in list {
                        println!("{s}");
                    }
                    // As mensagens do núcleo (`messages::t("…")` do workspace) que faltam nos
                    // `crates/aylis-core/resources/messages/*.json`; o `#` do cabeçalho faz o
                    // `--apply` ignorar a linha, se a lista virar tabela.
                    if !flag("--templates") {
                        let messages = aylis_tools::translations::missing_messages(&root);
                        if !messages.is_empty() {
                            if !messages_only {
                                println!("# mensagens do núcleo (crates/aylis-core/resources/messages):");
                            }
                            for (s, _) in messages {
                                println!("{s}");
                            }
                        }
                    }
                    Ok(())
                }
            }
        }
        // As diretrizes do CLAUDE.md que dá para checar por programa (aylis_tools::lint): uma
        // linha por achado e código de saída 1 se houver.
        Some("lint") => {
            let root = PathBuf::from(aylis_project::codegen::aylis_root());
            if args.iter().any(|a| a == "--update-baseline") {
                aylis_tools::lint::update_baseline(&root).map(|n| println!("{n} achados na base ({})", aylis_tools::lint::BASELINE))
            } else {
                let found = aylis_tools::lint::run(&root, args.iter().any(|a| a == "--all"));
                for f in &found {
                    println!("{f}");
                }
                if found.is_empty() { Ok(()) } else { Err(format!("{} achado(s) do lint", found.len())) }
            }
        }
        // A cobertura por crate contra medicoes/cobertura.json (cair mais de 1 ponto reprova).
        // aylis-tool coverage-check lcov.info --platform linux [--update] [--summary arquivo.md]
        Some("coverage-check") => match args.get(1).filter(|a| !a.starts_with("--")) {
            Some(lcov) => {
                let root = PathBuf::from(aylis_project::codegen::aylis_root());
                let platform = value_of(&args, "--platform").unwrap_or_else(|| std::env::consts::OS.into());
                let result = aylis_tools::coverage::check(&root, std::path::Path::new(lcov), &platform, args.iter().any(|a| a == "--update"));
                let text = match &result {
                    Ok(t) | Err(t) => t.clone(),
                };
                println!("{text}");
                // --summary: acrescenta a tabela num arquivo (o $GITHUB_STEP_SUMMARY da CI).
                if let Some(summary) = value_of(&args, "--summary") {
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&summary) {
                        let _ = writeln!(f, "{text}");
                    }
                }
                result.map(|_| ()).map_err(|_| "a cobertura caiu".into())
            }
            None => Err("uso: aylis-tool coverage-check lcov.info --platform linux|windows [--update] [--summary arquivo.md]".into()),
        },
        // Uma gravação de uso (.aylisrec) vira roteiro de teste (o do `aylis-tool script`).
        Some("recording-to-test") => match args.get(1).filter(|a| !a.starts_with("--")) {
            Some(file) => {
                let options = aylis_tools::recording_test::Options { waits: !args.iter().any(|a| a == "--no-waits") };
                let out = value_of(&args, "--out").map(PathBuf::from);
                aylis_tools::recording_test::convert(std::path::Path::new(file), out.as_deref(), options).map(|p| println!("pronto: {}", p.display()))
            }
            None => Err("uso: aylis-tool recording-to-test arquivo.aylisrec [--out roteiro.json] [--no-waits]".into()),
        },
        // Uma lista de ferramentas do MCP da IDE, tocada pela ponte (aylis_tools::ide_script).
        // --headless: na IDE sem janela (`aylis-ide --headless --mcp-stdio`, ao lado deste
        // executável), como na CI; sem: pela ponte, na IDE aberta (ou que ela abre).
        Some("ide-script") => match args.get(1).filter(|a| !a.starts_with("--")) {
            Some(script) => std::env::current_exe().map_err(|e| e.to_string()).and_then(|exe| {
                let mut server = if args.iter().any(|a| a == "--headless") {
                    let ide = exe.with_file_name(aylis_tools::env::exe("aylis-ide"));
                    let mut c = std::process::Command::new(ide);
                    c.args(["--headless", "--mcp-stdio"]);
                    c
                } else {
                    let mut c = std::process::Command::new(&exe);
                    c.arg("mcp");
                    c
                };
                aylis_tools::ide_script::run(std::path::Path::new(script), &mut server, args.iter().any(|a| a == "--headless"), &mut |l| println!("{l}"))
            }),
            None => Err("uso: aylis-tool ide-script roteiro.json [--headless]".into()),
        },
        // Os tempos dos handlers dos exemplos contra medicoes/handler_times.json: só avisa.
        Some("handler-times") => {
            let paths: Vec<&String> = args[1..].iter().take_while(|a| !a.starts_with("--")).collect();
            match paths.split_first() {
                Some((base, files)) if !files.is_empty() => {
                    let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
                    aylis_tools::handler_times::check(std::path::Path::new(base), &files, args.iter().any(|a| a == "--update")).map(|(text, warnings)| {
                        println!("{text}");
                        for w in warnings {
                            println!("{w}");
                        }
                        if let Some(summary) = value_of(&args, "--summary") {
                            use std::io::Write;
                            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&summary) {
                                let _ = writeln!(f, "{text}");
                            }
                        }
                    })
                }
                _ => Err("uso: aylis-tool handler-times <base.json> <app.handlers.json>... [--update] [--summary arquivo.md]".into()),
            }
        }
        // A IDE lite no navegador (o "Experimentar" da página do aylis).
        Some("ide-web") => {
            let out = PathBuf::from(value_of(&args[1..], "--out").unwrap_or_else(|| "dist/ide-web".into()));
            std::fs::create_dir_all(&out)
                .map_err(|e| e.to_string())
                .and_then(|_| aylis_tools::publish::ide_web(&out, &Control::default(), &mut print))
                .map(|index| println!("pronto: {}", index.display()))
        }
        // Os componentes de verdade da documentação: um wasm por família da paleta.
        Some("demos") => {
            let out = PathBuf::from(value_of(&args[1..], "--out").unwrap_or_else(|| "dist/demos".into()));
            let only: Vec<String> = value_of(&args[1..], "--family").map(|f| f.split(',').map(str::to_string).collect()).unwrap_or_default();
            std::fs::create_dir_all(&out)
                .map_err(|e| e.to_string())
                .and_then(|_| aylis_tools::publish::demos(&out, &only, &Control::default(), &mut print))
                .map(|pages| println!("pronto: {} famílias em {}", pages.len(), out.display()))
        }
        // Serve uma pasta publicada para a web (http://127.0.0.1:8080, só nesta máquina).
        Some("serve") => match args.get(1) {
            Some(dir) => aylis_tools::serve::serve(&PathBuf::from(dir), false, &Control::default(), &mut |e| {
                if let Event::Step(s) = e {
                    println!("{s}");
                }
            }),
            None => Err("uso: aylis-tool serve <pasta publicada para a web>".into()),
        },
        // Um pacote de código (tipo B): o crate assinado com a chave do autor.
        Some("pack-code") => match (args.get(1), value_of(&args[1..], "--name"), value_of(&args[1..], "--component")) {
            (Some(dir), Some(name), Some(component)) => {
                let manifest = aylis_project::packages::Manifest {
                    name: name.clone(),
                    version: value_of(&args[1..], "--version").unwrap_or_else(|| "1.0.0".into()),
                    author: value_of(&args[1..], "--author").unwrap_or_default(),
                    description: value_of(&args[1..], "--description").unwrap_or_default(),
                    category: value_of(&args[1..], "--category").unwrap_or_else(|| "Pacotes".into()),
                    component,
                    ..Default::default()
                };
                let out = PathBuf::from(value_of(&args[1..], "--out").unwrap_or_else(|| format!("{name}.aylispkg")));
                aylis_tools::packages::author_key()
                    .and_then(|key| aylis_tools::packages::pack_code(&out, &manifest, &PathBuf::from(dir), &key))
                    .map(|_| println!("ok: {}", out.display()))
            }
            _ => Err("uso: aylis-tool pack-code <pasta do crate> --name Medidor --component PressureDial [--version 1.0.0] [--author nome] [--category aba] [--out arquivo.aylispkg]".into()),
        },
        // O Skia do Android de 32 bits, que o projeto do Skia não publica pronto: compila uma vez,
        // guarda no cache de downloads e grava o SHA-256 no manifesto (o pacote skia-android-armv7).
        Some("skia-android") => (|| -> Result<(), String> {
            use aylis_tools::skia_android;
            let tools = skia_android::Tools::find(value_of(&args, "--libclang").map(PathBuf::from), value_of(&args, "--ninja").map(PathBuf::from))?;
            let work = value_of(&args, "--work").map(PathBuf::from).or_else(|| aylis_tools::toolpacks::Paths::user().map(|p| p.tools.parent().unwrap_or(&p.tools).join("skia-build"))).ok_or("informe --work")?;
            let built = skia_android::build(&work, &tools, &Control::new(), &mut print)?;
            skia_android::update_lock(&aylis_tools::aylis_root(), &built)?;
            println!("{} ({} bytes, SHA-256 {}); o manifesto foi atualizado. Ponha o arquivo na pasta de pacotes (aylis-tool packages pack) e no espelho.", built.archive.display(), built.size, built.sha256);
            Ok(())
        })(),
        // O Free Pascal do Windows, que só tem instalador: tira os arquivos com o innoextract
        // (sem executar o instalador), monta o zip no cache e grava o SHA-256 (o pacote fpc).
        Some("fpc-package") => (|| -> Result<(), String> {
            use aylis_tools::fpc_package;
            let installer = value_of(&args, "--installer").map(PathBuf::from).ok_or(format!("informe --installer {}", fpc_package::INSTALLER))?;
            let innoextract = value_of(&args, "--innoextract").map(PathBuf::from).ok_or("informe --innoextract innoextract.exe")?;
            let cache = aylis_tools::toolpacks::Paths::user().map(|p| p.cache).ok_or("sem a pasta do usuário")?;
            let built = fpc_package::build(&installer, &innoextract, &cache, &Control::new(), &mut print)?;
            fpc_package::update_lock(&aylis_tools::aylis_root(), &built)?;
            println!("{} ({} bytes, SHA-256 {}); o manifesto foi atualizado. Ponha o arquivo na pasta de pacotes (aylis-tool packages pack) e no espelho.", built.archive.display(), built.size, built.sha256);
            Ok(())
        })(),
        // Os documentos de teste do aylis-docview (PDF, XLSX, DOCX montados à mão).
        Some("test-docs") => {
            let dir = aylis_tools::aylis_root().join("crates").join("aylis-docview").join("tests").join("data");
            aylis_tools::testdocs::generate(&dir).map(|_| println!("ok: {}", dir.display()))
        }
        // A lista do seletor de emoji (crates/aylis-controls-base/data/emoji.tsv) a partir das listas do Unicode e do CLDR.
        Some("emoji") => match args.get(1) {
            Some(folder) => {
                let dest = aylis_tools::aylis_root().join("crates").join("aylis-controls-base").join("data").join("emoji.tsv");
                aylis_tools::emoji::generate(std::path::Path::new(folder), &dest).map(|n| println!("{n} emojis em {}", dest.display()))
            }
            None => Err("uso: aylis-tool emoji <pasta com emoji-test.txt, pt.json e pt-derived.json>".into()),
        },
        // A bateria do workspace sem repetir o que não mudou (`aylis_tools::test_all`).
        // Os testes de um `.wasm` no navegador instalado, pelo CDP (`aylis_tools::browser_tests`);
        // como runner do cargo: CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER="aylis-tool browser-test".
        Some("browser-test") => (|| -> Result<(), String> {
            use aylis_tools::browser_tests::{self, Finished};
            let wasm = args.get(1).filter(|a| !a.starts_with("--")).ok_or("uso: aylis-tool browser-test <testes.wasm> [filtro...]")?;
            let (runner, browser) = browser_tests::ready(&aylis_tools::aylis_root())?;
            let finished = browser_tests::run(&runner, &browser, std::path::Path::new(wasm), &args[2..], aylis_tools::test_all::DEFAULT_TIMEOUT)?;
            match finished {
                Finished::Done(text) => {
                    print!("{text}");
                    match aylis_tools::test_all::parse_output(&text) {
                        Some(o) if o.ok() => Ok(()),
                        _ => Err("os testes do navegador falharam".into()),
                    }
                }
                Finished::TimedOut(text) => {
                    print!("{text}");
                    Err("a página parou antes do fim dos testes".into())
                }
            }
        })(),
        Some("test-all") => {
            let packages: Vec<String> = args.iter().enumerate().filter(|(_, a)| *a == "-p" || *a == "--package").filter_map(|(i, _)| args.get(i + 1).cloned()).collect();
            let opts = aylis_tools::test_all::Options {
                all: args.iter().any(|a| a == "--all"),
                jobs: value_of(&args, "--jobs").and_then(|j| j.parse().ok()).unwrap_or(0),
                packages,
                report: value_of(&args, "--report").map(PathBuf::from),
                timeout: value_of(&args, "--timeout").and_then(|m| m.parse::<u64>().ok()).map(|m| std::time::Duration::from_secs(m * 60)).unwrap_or_default(),
            };
            aylis_tools::test_all::run(&aylis_tools::aylis_root(), &opts)
        }
        // Mede o tempo de quadro dos exemplos (compilados em release) e grava um JSON.
        Some("bench") => match args.get(1).filter(|a| !a.starts_with("--")) {
            Some(dest) => {
                let renderers: Vec<String> = value_of(&args, "--renderers").map_or_else(|| aylis_tools::bench::RENDERERS.map(String::from).to_vec(), |r| r.split(',').map(str::to_string).collect());
                let compare = value_of(&args, "--compare").map(PathBuf::from);
                aylis_tools::bench::run(&aylis_tools::aylis_root(), std::path::Path::new(dest), &renderers, compare.as_deref())
            }
            None => Err("uso: aylis-tool bench <saída.json> [--compare base.json] [--renderers d2d,gpu]".into()),
        },
        // Os quadros de câmera e vídeo no Direct2D, com e sem reaproveitar o bitmap: a sugestão
        // do `frame_reuse_kb` para a placa desta máquina.
        Some("bench-frames") => (|| -> Result<(), String> {
            use aylis_tools::bench_frames;
            if !cfg!(windows) {
                return Err("bench-frames mede o Direct2D: só no Windows".into());
            }
            let num = |flag: &str, default: u32| value_of(&args, flag).and_then(|v| v.parse().ok()).unwrap_or(default);
            let (frames, width, height) = (num("--frames", 600), num("--width", 1920), num("--height", 1080));
            let cameras: Vec<u32> = value_of(&args, "--cameras").map_or_else(|| bench_frames::CAMERAS.to_vec(), |v| v.split(',').filter_map(|n| n.trim().parse().ok()).collect());
            let exe = bench_frames::build(&aylis_tools::aylis_root(), &Control::new(), &mut print)?;
            println!("{frames} quadros numa tela {width}x{height}, {} rodadas de cada (feche as compilações: a medida é de tempo)", bench_frames::ROUNDS);
            let cases = bench_frames::measure(&exe, frames, width, height, &cameras, &mut |c| {
                println!(
                    "{:3} câmera(s) de {:4}x{:<4} ({:5} KB): criando {:7.3} ms  reaproveitando {:7.3} ms",
                    c.cameras, c.width, c.height, c.frame_kb(), c.create_ms, c.reuse_ms
                );
            })?;
            let kb = bench_frames::suggest(&cases);
            println!("Sugestão para o projeto: \"image_cache\": {{\"frame_reuse_kb\": {kb}}} (Opções do projeto → Memória → Reaproveitar quadros; padrão {})", aylis_core::image_cache::DEFAULT_FRAME_REUSE_KB);
            if let Some(path) = value_of(&args, "--json") {
                std::fs::write(&path, serde_json::to_string_pretty(&bench_frames::to_json(&cases, frames)).map_err(|e| e.to_string())? + "\n").map_err(|e| format!("{path}: {e}"))?;
                println!("ok: {path}");
            }
            Ok(())
        })(),
        // A pasta resources/: ícones, fontes e emojis animados livres, baixados.
        Some("resources") => {
            let root = aylis_tools::aylis_root().join("resources");
            let all = !args.iter().any(|a| matches!(a.as_str(), "--icons" | "--fonts" | "--lottie"));
            let has = |flag: &str| all || args.iter().any(|a| a == flag);
            (|| -> Result<(), String> {
                if has("--icons") {
                    aylis_tools::resources::icons(&root)?;
                }
                if has("--fonts") {
                    aylis_tools::resources::fonts(&root)?;
                }
                if has("--lottie") {
                    aylis_tools::resources::lottie(&root)?;
                }
                Ok(())
            })()
        }
        // O adaptador DAP sobre o jdb (a IDE depura Java por ele): aylis-tool jdb-dap <jdb> <fontes>
        Some("jdb-dap") => match (args.get(1), args.get(2)) {
            (Some(jdb), Some(sources)) => aylis_tools::jdb_dap::serve(std::path::Path::new(jdb), std::path::Path::new(sources)),
            _ => Err("uso: aylis-tool jdb-dap <jdb> <pasta dos fontes>".into()),
        },
        // Um projeto novo, como Arquivo → Novo projeto da IDE: aylis-tool new <pasta> <nome>
        // [linguagem] [--kind app|console|service|library]
        Some("new") => {
            let kind = value_of(&args, "--kind");
            // Os posicionais sem a opção e o valor dela.
            let positional: Vec<&String> = args.iter().enumerate().filter(|(i, a)| !a.starts_with("--") && (*i == 0 || args[i - 1] != "--kind")).map(|(_, a)| a).collect();
            match (positional.get(1), positional.get(2)) {
                (Some(location), Some(name)) => {
                    let language = positional.get(3).map_or(Some(Language::Rust), |l| Language::from_name(l).or_else(|| Language::ALL.into_iter().find(|x| format!("{x:?}").eq_ignore_ascii_case(l))));
                    let kind = match kind.as_deref() {
                        None => Some(aylis_project::ProjectKind::App),
                        Some(k) => aylis_project::ProjectKind::parse(k),
                    };
                    match (language, kind) {
                        (Some(language), Some(kind)) => aylis_project::create_kind(std::path::Path::new(location.as_str()), name, language, kind)
                            .and_then(|p| aylis_project::codegen::generate(&p).map(|_| p))
                            // Criado nesta máquina: confiável, como o "Novo projeto" da IDE (sem
                            // isso, a IDE perguntava se confia no projeto que o usuário acabou de criar).
                            .and_then(|p| aylis_tools::trust::trust(&p.dir()).map(|_| p))
                            .map(|p| println!("pronto: {}", p.path.display())),
                        (None, _) => Err(format!("linguagem desconhecida: {} (use {})", positional[3], Language::ALL.map(|l| l.name()).join(", "))),
                        (_, None) => Err(format!(
                            "tipo de projeto desconhecido: {} (use {})",
                            value_of(&args, "--kind").unwrap_or_default(),
                            aylis_project::ProjectKind::ALL.map(|k| k.key()).join(", ")
                        )),
                    }
                }
                _ => Err("uso: aylis-tool new <pasta> <nome> [Rust|Python|TypeScript|C#|Java|Go|C++|Pascal] [--kind app|console|service|library]".into()),
            }
        }
        // Carrega uma biblioteca (o projeto `library`) e chama uma função exportada
        // `extern "C" fn() -> i32`: o Executar de uma biblioteca sem programa hospedeiro.
        // aylis-tool load-library <biblioteca> [função]
        Some("load-library") => match args.get(1) {
            Some(path) => aylis_tools::library::call(std::path::Path::new(path), args.get(2).map_or(aylis_project::LIBRARY_ENTRY, String::as_str)).and_then(|code| {
                if code == 0 { Ok(()) } else { Err(format!("a função devolveu {code}")) }
            }),
            None => Err("uso: aylis-tool load-library <biblioteca> [função]".into()),
        },
        // Renomeia o projeto (o .aylisproj, o pacote e o executável do Rust), como Projeto →
        // Renomear projeto da IDE: aylis-tool rename-project <projeto.aylisproj> <nome novo>
        // [--new-identifier]. Sem a opção, o identificador do app no celular fica o mesmo.
        Some("rename-project") => match (args.get(1), args.get(2)) {
            (Some(path), Some(name)) => rename_project(std::path::Path::new(path), name, args.iter().any(|a| a == "--new-identifier")),
            _ => Err("uso: aylis-tool rename-project <projeto.aylisproj> <nome novo> [--new-identifier]".into()),
        },
        // A ponte do MCP para o Claude Desktop e o Claude Code: stdio ↔ o servidor da IDE, com o
        // token lido de %LOCALAPPDATA%\aylis\mcp.json (nunca na configuração deles).
        Some("mcp") => aylis_tools::mcp::bridge(),
        // O "Gerar código" da IDE: aylis-tool generate <projeto.aylisproj> [--language python]
        Some("generate") => match args.get(1) {
            Some(path) => Project::open(path)
                .and_then(|p| with_language(p, &args))
                .and_then(|p| aylis_project::codegen::generate(&p))
                .map(|files| files.iter().for_each(|f| println!("{}", f.display()))),
            None => Err("uso: aylis-tool generate <projeto.aylisproj> [--language python]".into()),
        },
        // O compilador: gera, verifica e compila (a IDE chama com --json e mostra os eventos).
        // aylis-tool build <projeto.aylisproj> [--target t] [--release] [--no-generate]
        // [--no-compile] [--language l] [--json]
        Some("build") => build(&args[1..]),
        // Toca um roteiro de teste sem janela: aylis-tool script <projeto.aylisproj> <roteiro.json> [--output estado.json]
        Some("script") => match (args.get(1), args.get(2)) {
            (Some(path), Some(script)) => std::path::absolute(path).map_err(|e| format!("{path}: {e}")).and_then(Project::open).and_then(|project| with_language(project, &args)).and_then(|project| {
                let output = value_of(&args, "--output").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join(format!("aylis_script_{}.json", std::process::id())));
                let mut script = std::path::absolute(script).map_err(|e| format!("{script}: {e}"))?;
                // --profile: o roteiro com `"profile": true` (os tempos dos handlers vão para
                // <estado>.handlers.json), sem mexer no arquivo do roteiro.
                if args.iter().any(|a| a == "--profile") {
                    let text = std::fs::read_to_string(&script).map_err(|e| format!("{}: {e}", script.display()))?;
                    let mut value: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", script.display()))?;
                    if value.get("profile").is_none() {
                        value["profile"] = serde_json::Value::Bool(true);
                    }
                    let copy = std::env::temp_dir().join(format!("aylis_script_profile_{}.json", std::process::id()));
                    std::fs::write(&copy, value.to_string()).map_err(|e| e.to_string())?;
                    script = copy;
                }
                // --coverage: as linhas que o roteiro tocou (aylis_tools::line_coverage).
                let coverage = args.iter().any(|a| a == "--coverage");
                let state = run::script_with(&project, &script, &output, aylis_host(), coverage, &Control::new(), &mut print)?;
                println!("{state}");
                Ok(())
            }),
            _ => Err("uso: aylis-tool script <projeto.aylisproj> <roteiro.json> [--output estado.json] [--profile] [--coverage]".into()),
        },
        // Configura linguagens sem passo manual (o assistente "Configurar linguagens" da IDE).
        Some("setup") => setup(&args[1..]),
        // Os pacotes de ferramentas (docs/pacotes.md): listar, instalar, remover, as origens,
        // montar a pasta de pacotes e preencher os hashes do manifesto.
        Some("packages") => packages(&args[1..]),
        // Os dados do exemplo do IBGE (baixa o que falta e gera os arquivos do app).
        Some("ibge") => match args.get(1) {
            Some(dir) => aylis_tools::ibge::run(std::path::Path::new(dir), args.iter().any(|a| a == "--offline"), &mut |m| println!("{m}")),
            None => Err("uso: aylis-tool ibge <pasta dos dados> [--offline] (examples/IBGE/assets/dados)".to_string()),
        },
        // Instala o pacote de ferramentas pelas origens (resources/packages.lock.json; nunca da URL oficial).
        Some("fetch") => match args.get(1) {
            Some(name) => aylis_tools::downloads::fetch(name, &mut |m| println!("{m}")).map(|_| ()),
            None => Err("uso: aylis-tool fetch <codelldb|netcoredbg|js-debug|clangd|bundletool|jdtls>".into()),
        },
        // Regrava resources/packages.lock.json com os hashes publicados (--latest: últimas versões).
        Some("update-tools") => {
            let root = PathBuf::from(aylis_project::codegen::aylis_root());
            aylis_tools::downloads::update_lock(&root, args.iter().any(|a| a == "--latest"), &mut |m| println!("{m}"))
        }
        // Refaz a documentação da página do aylis (os guias de docs/ e a referência de cada
        // componente) em examples/Landing/assets/docs.
        // `--missing`: quantos trechos da documentação faltam traduzir em cada idioma.
        Some("docs") if args.iter().any(|a| a == "--missing") => {
            for r in aylis_tools::docs_i18n::missing(&PathBuf::from(aylis_project::codegen::aylis_root()).join("docs/i18n")) {
                println!("{}: {} trechos, {} sem tradução", r.language, r.segments, r.missing);
            }
            Ok(())
        }
        Some("docs") => {
            let root = aylis_project::codegen::aylis_root();
            let mut command = std::process::Command::new("cargo");
            aylis_tools::process::without_package_env(&mut command);
            command.args(["run", "-q", "-p", "aylis-ide", "--example", "docs"]).current_dir(&root);
            aylis_tools::process::run_tool(&mut command, &Control::new(), &mut print, aylis_tools::LineKind::Tool)
        }
        // Regrava resources/components.json depois de mudar uma classe (no repositório do aylis).
        Some("update-catalog") => {
            let root = aylis_project::codegen::aylis_root();
            let mut command = std::process::Command::new("cargo");
            aylis_tools::process::without_package_env(&mut command);
            command.args(["run", "-q", "-p", "aylis-remote", "--example", "update_catalog"]).current_dir(&root);
            aylis_tools::process::run_tool(&mut command, &Control::new(), &mut print, aylis_tools::LineKind::Tool)
        }
        Some("clean") => (|| -> Result<(), String> {
            let days = value_of(&args, "--days").and_then(|d| d.parse().ok()).unwrap_or(aylis_tools::cleanup::DEFAULT_DAYS);
            // --target: o target de outro projeto (o do NoOBS, que compila fora do do aylis).
            let target = value_of(&args, "--target").map(PathBuf::from).unwrap_or_else(aylis_tools::shared_target_dir);
            // --project: só o que é deste projeto (o .aylisproj ou a pasta do Cargo.toml).
            if let Some(project) = value_of(&args, "--project").map(PathBuf::from) {
                let dir = if project.extension().is_some_and(|e| e == "aylisproj") {
                    aylis_project::Project::open(&project).map_err(|e| e.to_string())?.code_dir()
                } else {
                    project
                };
                let r = aylis_tools::cleanup::clean_project(&target, &dir);
                println!("{}: {} unidades só deste projeto, {} MB", dir.display(), r.units, r.bytes / (1024 * 1024));
                return Ok(());
            }
            let r = aylis_tools::cleanup::clean(&target, days);
            println!("{}: {} unidades que nenhum projeto usa mais, substituídas ou sem uso, {} MB", target.display(), r.units, r.bytes / (1024 * 1024));
            if let Some(notice) = aylis_tools::cleanup::low_space_notice(&target, &r) {
                println!("⚠ {notice}");
            }
            // A compilação com cobertura (dentro da pasta, com prazo próprio): o que ocupa agora.
            if let Some(bytes) = aylis_tools::cleanup::coverage_size(&target) {
                println!(
                    "{}: {} MB da compilação com cobertura (sai o que nenhum projeto usou nos últimos {} dias)",
                    aylis_tools::cleanup::coverage_dir(&target).display(),
                    bytes / (1024 * 1024),
                    aylis_tools::cleanup::COVERAGE_DAYS
                );
            }
            Ok(())
        })(),
        // O instalador da IDE (dist/aylis-ide-<versão>-setup.exe). Rode pelo `cargo run`: o aylis-tool em
        // release não pode se sobrescrever enquanto está aberto.
        // A auditoria das dependências (cargo deny, regras em deny.toml).
        Some("audit") => aylis_tools::installer::audit(&PathBuf::from(aylis_project::codegen::aylis_root())),
        // O instalador e o desinstalador da IDE: encerra a IDE e o MCP da pasta instalada
        // (`--started-before`: o FILETIME de antes da troca dos executáveis).
        Some("stop-installed") => (|| -> Result<(), String> {
            let dir = value_of(&args, "--dir").map(PathBuf::from).ok_or("falta --dir <pasta da instalação>")?;
            let before = match value_of(&args, "--started-before") {
                Some(v) => Some(aylis_tools::installer::filetime_to_unix(v.parse().map_err(|_| format!("--started-before: {v} não é um FILETIME"))?)),
                None => None,
            };
            let stopped = aylis_tools::installer::stop_installed(&dir, before);
            println!("{stopped} processos encerrados");
            Ok(())
        })(),
        Some("installer-ide") => {
            // `--with-packages [nomes|all]`: o kit offline (a pasta `pacotes` ao lado do setup).
            let with_packages = args.iter().position(|a| a == "--with-packages").map(|i| {
                let names: Vec<String> = args[i + 1..].iter().take_while(|a| !a.starts_with("--")).flat_map(|a| a.split(',')).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect();
                // Vazio ou `all`: todos os pacotes do Windows.
                if names.iter().any(|n| n == "all") { Vec::new() } else { names }
            });
            let options = aylis_tools::installer::Options {
                out: value_of(&args, "--out").map(PathBuf::from),
                skip_build: args.iter().any(|a| a == "--skip-build"),
                with_packages,
            };
            aylis_tools::installer::installer_ide(&options).map(|setup| {
                let mb = setup.metadata().map(|m| m.len() / (1024 * 1024)).unwrap_or(0);
                println!("pronto: {} ({mb} MB)", setup.display())
            })
        }
        Some("run") => with_project(&args[1..], |project, target, _| {
            let mut options = run::Options::new(target);
            options.aylis_host = aylis_host();
            // --serial X: o aparelho (o número de série do Android, o UDID ou o nome do iPhone);
            // --device no iOS: o iPhone conectado, no lugar do simulador.
            options.device = value_of(&args, "--serial").or_else(|| (target == aylis_tools::Target::Ios && args.iter().any(|a| a == "--device")).then(String::new));
            // --coverage: pela ferramenta de cobertura da linguagem; as linhas que rodaram vão
            // para `.aylis/line-coverage.json` (aylis_tools::line_coverage).
            options.coverage = args.iter().any(|a| a == "--coverage");
            let control = Control::new();
            let message = run::run(&project, &options, &control, &mut print)?;
            println!("{message}");
            Ok(())
        }),
        // A IDE empacotada para Linux ou macOS, com os tipos de arquivo do aylis:
        // aylis-tool ide-package --target linux|macos --binary aylis-ide [--out dist] [--deb]
        Some("ide-package") => (|| -> Result<(), String> {
            let target = value_of(&args, "--target").ok_or("informe --target linux ou macos")?;
            let binary = PathBuf::from(value_of(&args, "--binary").ok_or("informe --binary (a IDE compilada no sistema de destino)")?);
            let out = PathBuf::from(value_of(&args, "--out").unwrap_or_else(|| "dist".into()));
            let logo = PathBuf::from(aylis_project::codegen::aylis_root()).join("crates/aylis-ide/resources/aylis-ide.ico");
            // Do repositório do Aylis: o pacote do Linux leva a pasta `aylis/` e os outros executáveis.
            let root = PathBuf::from(aylis_project::codegen::aylis_root());
            let sdk = root.join("crates").is_dir().then_some(root.as_path());
            let made = aylis_tools::ide_package::package(&target, &binary, &logo, &out, env!("CARGO_PKG_VERSION"), sdk)?;
            println!("pronto: {}", made.display());
            // `--deb`: também o pacote do Debian e do Ubuntu, que instala as dependências pelo apt.
            if target == "linux" && args.iter().any(|a| a == "--deb") {
                let deb = aylis_tools::ide_package::linux_deb(&made, &out, env!("CARGO_PKG_VERSION"))?;
                println!("pronto: {}", deb.display());
            }
            // `--rpm`: também o do Fedora (pelo rpmbuild; só no Linux).
            if target == "linux" && args.iter().any(|a| a == "--rpm") {
                let rpm = aylis_tools::ide_package::linux_rpm(&made, &out, env!("CARGO_PKG_VERSION"))?;
                println!("pronto: {}", rpm.display());
            }
            Ok(())
        })(),
        // O agente remoto, no outro PC ou servidor: aylis-tool debug-agent [--listen 0.0.0.0:7444]
        // [--dir pasta]. Mostra o código de pareamento e atende para sempre.
        Some("debug-agent") => (|| -> Result<(), String> {
            let listen = value_of(&args, "--listen").unwrap_or_else(|| aylis_tools::agent::DEFAULT_ADDRESS.into());
            let dir = value_of(&args, "--dir").map(PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("aylis-agent"));
            let (private, public, secret) = aylis_tools::agent::agent_keys()?;
            let listener = std::net::TcpListener::bind(&listen).map_err(|e| format!("{listen}: {e}"))?;
            let port = listener.local_addr().map_err(|e| e.to_string())?.port();
            let host = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_else(|_| "este-pc".into());
            let code = aylis_tools::agent::Pairing { address: format!("{host}:{port}"), public, secret }.code();
            println!("agente do Aylis em {listen}, trabalhando em {}", dir.display());
            println!("código de pareamento (troque o nome pelo IP se precisar):\n{code}");
            aylis_tools::agent::serve(listener, private, secret, dir, |line| println!("{line}"));
            Ok(())
        })(),
        // Compila e executa o projeto (Rust) no agente: aylis-tool agent-run app.aylisproj --agent CÓDIGO
        Some("agent-run") => with_project(&args[1..], |project, _, _| {
            let code = value_of(&args, "--agent").ok_or("informe o --agent CÓDIGO (o que o debug-agent mostrou)")?;
            let mut client = aylis_tools::agent::AgentClient::connect(&aylis_tools::agent::Pairing::parse(&code)?)?;
            let name = project.package_name();
            println!("enviando {}…", project.name);
            let remote = aylis_tools::agent::upload(&mut client, &name, &project.dir())?;
            println!("no agente: {remote}");
            let cwd = project.code_dir().strip_prefix(project.dir()).map(|p| p.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            client.call(serde_json::json!({ "cmd": "run", "project": name, "program": "cargo", "args": ["run"], "cwd": cwd }), std::time::Duration::from_secs(10))?;
            loop {
                match client.next_event()? {
                    Some(e) if e["event"] == "line" => println!("{}", e["text"].as_str().unwrap_or_default()),
                    Some(e) if e["event"] == "exit" => {
                        println!("terminou ({})", e["code"]);
                        return Ok(());
                    }
                    _ => {}
                }
            }
        }),
        // Um adaptador de depuração (DAP) que roda no agente, usado daqui como se fosse local:
        // aylis-tool agent-dap --agent CÓDIGO --project app.aylisproj -- codelldb --port...
        Some("agent-dap") => (|| -> Result<(), String> {
            let code = value_of(&args, "--agent").ok_or("informe o --agent CÓDIGO")?;
            let project = Project::open(value_of(&args, "--project").ok_or("informe o --project app.aylisproj")?)?;
            let adapter: Vec<String> = args.iter().skip_while(|a| *a != "--").skip(1).cloned().collect();
            let (program, rest) = adapter.split_first().ok_or("informe o adaptador depois de --")?;
            let mut client = aylis_tools::agent::AgentClient::connect(&aylis_tools::agent::Pairing::parse(&code)?)?;
            let name = project.package_name();
            aylis_tools::agent::upload(&mut client, &name, &project.dir())?;
            let reply = client.call(serde_json::json!({ "cmd": "dap_start", "project": name, "program": program, "args": rest }), std::time::Duration::from_secs(10))?;
            let remote = reply["root"].as_str().unwrap_or_default().to_string();
            let local = project.dir().display().to_string();
            aylis_tools::agent::relay_dap(&mut client, &local, &remote, std::io::stdin(), &mut std::io::stdout())
        })(),
        // O Android pelo Wi-Fi (o aparelho no cabo uma vez): aylis-tool android-wifi [--serial X].
        // Depois, o Executar e o debug-android usam o endereço (`--serial ip:5555`).
        Some("android-wifi") => (|| -> Result<(), String> {
            let serial = aylis_tools::debug::android_wifi(value_of(&args, "--serial").as_deref())?;
            println!("aparelho pelo Wi-Fi: {serial} (pode tirar o cabo)");
            Ok(())
        })(),
        // Depurar o app aberto no Android: aylis-tool debug-android app.aylisproj [--serial X]
        // [--lldb]. Grava a configuração do CodeLLDB; com --lldb, abre o lldb do NDK já anexado.
        Some("debug-android") => with_project(&args[1..], |project, _, _| {
            let serial = value_of(&args, "--serial");
            let debug = aylis_tools::debug::android_debug(&project, serial.as_deref())?;
            println!("lldb-server no aparelho; o app tem o pid {}", debug.pid);
            println!("no VS Code: \"aylis: anexar (Android)\" (CodeLLDB)");
            if args.iter().any(|a| a == "--lldb") {
                let lldb = debug.lldb.ok_or("o NDK não tem o lldb")?;
                let mut command = std::process::Command::new(lldb);
                for c in debug.commands.iter().chain(std::iter::once(&format!("process attach --pid {}", debug.pid))) {
                    command.arg("-o").arg(c);
                }
                // Outros comandos (para roteiros e testes): --batch "cmd1;cmd2".
                if let Some(batch) = value_of(&args, "--batch") {
                    for c in batch.split(';') {
                        command.arg("-o").arg(c.trim());
                    }
                    command.arg("--batch");
                }
                command.status().map_err(|e| e.to_string())?;
            }
            Ok(())
        }),
        // A chave de assinatura do Android: aylis-tool keystore chave.jks --alias app --name "Empresa"
        // (a senha em AYLIS_KEYSTORE_PASSWORD).
        Some("keystore") => (|| -> Result<(), String> {
            let path = args.get(1).filter(|a| !a.starts_with("--")).ok_or("informe o arquivo da chave")?;
            let alias = value_of(&args, "--alias").unwrap_or_else(|| "app".into());
            let name = value_of(&args, "--name").unwrap_or_else(|| "Desenvolvedor".into());
            let password = std::env::var("AYLIS_KEYSTORE_PASSWORD").map_err(|_| "informe a senha em AYLIS_KEYSTORE_PASSWORD")?;
            publish::create_keystore(std::path::Path::new(path), &alias, &password, &name, &Control::new(), &mut print)?;
            println!("chave criada: {path} (apelido {alias}); guarde o arquivo e a senha: a Play Store exige a mesma chave nas atualizações");
            Ok(())
        })(),
        // O app de iOS compilado no GitHub Actions (sem Mac): aylis-tool ci-ios app.aylisproj
        // [--signed]. Grava .github/workflows/ios-<app>.yml no repositório do projeto.
        Some("ci-ios") => with_project(&args[1..], |project, _, _| {
            let signed = args.iter().any(|a| a == "--signed");
            let path = aylis_tools::github_ci::write_ios_workflow(&project, signed)?;
            println!("workflow gravado: {}", path.display());
            println!("mande para o GitHub e rode em Actions → o workflow → Run workflow; o .ipa fica nos Artifacts da execução");
            if signed {
                println!("os segredos do repositório (Settings → Secrets and variables → Actions):");
                for (name, what) in aylis_tools::github_ci::SECRETS {
                    println!("  {name}: {what}");
                }
            } else {
                println!("o .ipa sai sem a assinatura da Apple: no Windows, o Sideloadly assina com um Apple ID e instala no iPhone");
            }
            Ok(())
        }),
        Some("publish") => with_project(&args[1..], |project, target, out| {
            let mut options = publish::Options::new(target);
            options.out_dir = out;
            options.debug = args.iter().any(|a| a == "--debug");
            options.features = value_of(&args, "--features").map(|f| f.split(',').map(str::to_string).collect()).unwrap_or_default();
            options.aylis_host = aylis_host();
            // --aab: o pacote da Play Store; --installer (ou --msi): o instalador do Windows, do
            // tipo do projeto (publish.windows.installer: msi, nsis ou inno). A chave do
            // Android vem do projeto, com as senhas de AYLIS_KEYSTORE_PASSWORD/AYLIS_KEY_PASSWORD.
            options.android_bundle = args.iter().any(|a| a == "--aab");
            options.installer = args.iter().any(|a| a == "--installer" || a == "--msi");
            // --no-sign: não assina no Windows, mesmo com certificado nas Opções; no iPhone
            // (--target ios --device), o .ipa sem a assinatura da Apple, para o Sideloadly.
            options.unsigned = args.iter().any(|a| a == "--no-sign");
            // --device: o iOS para o iPhone (o .app e o .ipa assinados com o certificado e o
            // perfil da máquina), no lugar do simulador; --serial X: o UDID que o perfil tem de ter.
            options.ios_device = args.iter().any(|a| a == "--device");
            options.ios_udid = value_of(&args, "--serial");
            // --abis arm64-v8a,armeabi-v7a: as arquiteturas do Android (sem ele, as do projeto).
            options.abis = value_of(&args, "--abis").map(|f| f.split(',').map(|a| a.trim().to_string()).filter(|a| !a.is_empty()).collect()).unwrap_or_default();
            options.signing = publish::Signing::from_env(&project);
            if !project.publish.keystore.is_empty() && options.signing.is_none() {
                return Err("o projeto tem chave de assinatura: informe a senha em AYLIS_KEYSTORE_PASSWORD".into());
            }
            let control = Control::new();
            let published = publish::publish(&project, &options, &control, &mut print)?;
            println!("pronto: {}", published.main.display());
            Ok(())
        }),
        _ => Err("uso: aylis-tool check [<projeto.aylisproj> [--web]] | build <projeto.aylisproj> [--target t] [--release] [--no-generate] [--no-compile] [--json] | run <projeto.aylisproj> [--target t] [--device] [--serial s] [--coverage] | publish <projeto.aylisproj> [--target desktop|linux|windows-arm64|android|web|ios] [--out pasta] [--aab] [--installer] [--no-sign] [--abis a,b] [--device] | ci-ios <projeto.aylisproj> [--signed] | debug-android <projeto.aylisproj> [--serial s] [--lldb] | android-wifi [--serial s] | debug-agent [--listen endereço] [--dir pasta] | agent-run <projeto.aylisproj> --agent código | agent-dap --agent código --project <projeto.aylisproj> -- adaptador... | keystore <arquivo> [--alias a] [--name n] | clean [--days 7] | installer-ide [--out pasta] [--skip-build] | ide-package --target linux|macos --binary aylis-ide [--out pasta] [--deb] | new <pasta> <nome> [linguagem] [--kind tipo] | load-library <biblioteca> [função] | generate <projeto.aylisproj> | script <projeto.aylisproj> <roteiro.json> | translations | resources | emoji <pasta> | bench <saída.json> | test-docs | bench-frames [--cameras 1,4,9,16,36] [--frames 600] [--width 1920 --height 1080] [--json saída.json] | skia-android [--libclang pasta] [--ninja ninja.exe] [--work pasta] | fpc-package --installer fpc-3.2.2.win32.and.win64.exe --innoextract innoextract.exe | docs".into()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            // Vazio: o erro já foi dito (o `build --json` diz no próprio JSON).
            if !e.is_empty() {
                eprintln!("erro: {e}");
            }
            ExitCode::FAILURE
        }
    }
}

/// `aylis-tool setup go csharp` (ou `--all`): configura cada uma e diz o que ainda falta.
/// `aylis-tool setup <linguagem>... | --all [--target android|web]... [--utf16-output]`:
/// configura as linguagens ([`aylis_tools::setup`]); com `--target`, as saídas dela (o
/// Android, o navegador) no lugar do desktop. O instalador da IDE chama este para cada
/// linguagem e plataforma marcada, com `--utf16-output` (veja [`packages`]).
fn setup(args: &[String]) -> Result<(), String> {
    let utf16 = args.iter().any(|a| a == "--utf16-output");
    if utf16 {
        say(true, "\u{feff}");
    }
    let mut causes = 0u8;
    let result = setup_run(args, utf16, &mut causes);
    let result = match result {
        Err(e) if utf16 && !e.is_empty() => {
            say(true, &format!("erro: {e}"));
            Err(String::new())
        }
        other => other,
    };
    // A causa de um pacote que não veio no código de saída (16 + os bits de
    // `toolpacks::causes`): o instalador da IDE diz qual foi, sem ler a saída.
    if result.is_err() && causes != 0 {
        if let Err(e) = &result
            && !e.is_empty()
        {
            eprintln!("erro: {e}");
        }
        std::process::exit(16 + i32::from(causes));
    }
    result
}

fn setup_run(args: &[String], utf16: bool, causes: &mut u8) -> Result<(), String> {
    let list = targets(args)?;
    let mut words = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--target" {
            it.next();
        } else if !a.starts_with("--") {
            words.push(a);
        }
    }
    let languages: Vec<Language> = if args.iter().any(|a| a == "--all") {
        Language::ALL.to_vec()
    } else {
        words
            .into_iter()
            .map(|a| {
                Language::ALL
                    .into_iter()
                    .find(|l| l.folder().eq_ignore_ascii_case(a) || l.name().eq_ignore_ascii_case(a))
                    .ok_or_else(|| format!("linguagem desconhecida: {a} (use {})", Language::ALL.map(|l| l.folder()).join(", ")))
            })
            .collect::<Result<_, _>>()?
    };
    if languages.is_empty() {
        return Err("uso: aylis-tool setup <linguagem>... | --all [--target android|web]... [--utf16-output]".into());
    }
    let list = if list.is_empty() { vec![Target::Desktop] } else { list };
    // Onde ele deve estar, exista ou não: a conferência olha o arquivo a cada vez, e a primeira
    // linguagem o compila (antes, o resumo final ainda dizia "não encontrado"; macOS, 22/11).
    let host = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join(env::exe("aylis-host"))));
    let control = aylis_tools::process::Control::new();
    let mut missing = Vec::new();
    // A frase da causa de cada pacote que não veio (a primeira linha do erro), para o resumo.
    let mut reasons: Vec<String> = Vec::new();
    for language in languages {
        let checks = aylis_tools::setup::setup_targets(language, &list, host.as_deref(), &control, &mut |e| match e {
            Event::Step(s) => say(utf16, &format!("▶ {s}")),
            Event::Line(l, _) => {
                let found = aylis_tools::toolpacks::causes(&l);
                if found != 0 {
                    *causes |= found;
                    let first = l.trim_start_matches("⚠ ").lines().next().unwrap_or_default().to_string();
                    if !reasons.contains(&first) {
                        reasons.push(first);
                    }
                }
                say(utf16, &format!("  {l}"))
            }
            Event::Diagnostic(d) => say(utf16, &format!("  {}", d.message)),
            Event::Progress { .. } => {}
        });
        // No desktop conta também o que falta com aviso (o depurador, o servidor de
        // linguagem); nas outras saídas, só o que falta de fato (um aparelho conectado não).
        let gaps: Vec<_> = checks
            .iter()
            .filter(|c| list.contains(&c.target) && !aylis_tools::setup::publishing_only(c))
            .filter(|c| c.status == Status::Missing || (c.target == Target::Desktop && c.status != Status::Ok))
            .collect();
        for c in &gaps {
            missing.push(format!("{}: {} — {}", language.name(), c.name, c.detail));
        }
        let what = list.iter().map(|t| if *t == Target::Desktop { language.name().to_string() } else { format!("{} ({})", language.name(), t.id()) }).collect::<Vec<_>>().join(", ");
        say(utf16, &format!("{what}: {}", if gaps.is_empty() { "pronta" } else { "não ficou pronta" }));
    }
    if missing.is_empty() {
        Ok(())
    } else if reasons.is_empty() {
        Err(format!("ainda falta:\n{}", missing.join("\n")))
    } else {
        Err(format!("ainda falta:\n{}\nMotivo:\n{}", missing.join("\n"), reasons.join("\n")))
    }
}

const PACKAGES_USAGE: &str = "uso:
  aylis-tool packages list
  aylis-tool packages install <nome>... [--from <pasta>]... [--mirror <url>]... [--no-settings] [--utf16-output]
  aylis-tool packages remove <nome>
  aylis-tool packages sources [--add-dir <pasta>] [--add-mirror <url>] [--clear] [--official on|off]
  aylis-tool packages pack --out <pasta> [nome...] [--platform <p>,...|all]
  aylis-tool packages update [nome...] [--force]
  aylis-tool packages env";

/// `aylis-tool packages ...`: os pacotes de ferramentas ([`aylis_tools::toolpacks`]).
///
/// `--utf16-output`: o andamento e o erro saem em UTF-16LE (com BOM). É para o instalador da
/// IDE: o `nsExec` do NSIS mostra a saída nos detalhes, mas lê UTF-8 como ANSI (os acentos
/// viravam "Ã§"); UTF-16 ele reconhece.
fn packages(args: &[String]) -> Result<(), String> {
    let utf16 = args.iter().any(|a| a == "--utf16-output");
    if utf16 {
        say(true, "\u{feff}");
    }
    match packages_run(args, utf16) {
        // O erro também em UTF-16 (o `main` o escreveria em UTF-8, no meio da saída).
        Err(e) if utf16 && !e.is_empty() => {
            say(true, &format!("erro: {e}"));
            Err(String::new())
        }
        other => other,
    }
}

/// Uma linha na saída: em UTF-8 ou, com `utf16`, em UTF-16LE (veja [`packages`]).
fn say(utf16: bool, line: &str) {
    if !utf16 {
        println!("{line}");
        return;
    }
    use std::io::Write;
    // O BOM sozinho, sem quebra de linha.
    let text = if line == "\u{feff}" { line.to_string() } else { format!("{line}\r\n") };
    let bytes: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(&bytes);
    let _ = out.flush();
}

/// `on`/`off` de uma opção da linha de comando (também `sim`/`não`, `true`/`false`, `1`/`0`).
fn parse_on_off(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "on" | "sim" | "true" | "1" => Some(true),
        "off" | "não" | "nao" | "false" | "0" => Some(false),
        _ => None,
    }
}

fn packages_run(args: &[String], utf16: bool) -> Result<(), String> {
    use aylis_tools::toolpacks::{self, Installer, Progress};
    // Os valores das opções não são nomes de pacote.
    let with_value = ["--from", "--mirror", "--out", "--platform", "--add-dir", "--add-mirror", "--official"];
    let mut names = Vec::new();
    let mut it = args.iter().skip(1);
    while let Some(a) = it.next() {
        if with_value.contains(&a.as_str()) {
            it.next();
        } else if !a.starts_with("--") {
            names.push(a.as_str());
        }
    }
    let values = |flag: &str| -> Vec<String> { args.windows(2).filter(|w| w[0] == flag).map(|w| w[1].clone()).collect() };
    let mut last_percent = std::collections::HashMap::<String, u64>::new();
    let mut show = move |p: Progress| match p {
        Progress::Step(s) => say(utf16, &s),
        Progress::Bytes { file, done, total, .. } if total > 0 => {
            let percent = done * 100 / total;
            let shown = last_percent.entry(file.clone()).or_insert(0);
            if percent >= *shown + 10 || done == total {
                *shown = percent;
                say(utf16, &format!("  {file}: {percent}% ({} de {} MB)", done >> 20, total >> 20));
            }
        }
        Progress::Bytes { .. } => {}
    };
    let mut installer = Installer::new()?;
    if args.iter().any(|a| a == "--no-settings") {
        installer.sources = toolpacks::Sources::default();
    }
    installer.sources.folders.extend(values("--from").into_iter().map(PathBuf::from));
    installer.sources.mirrors.extend(values("--mirror"));
    let control = Control::default();
    match args.first().map(String::as_str) {
        Some("list") => {
            let platform = toolpacks::platform();
            for s in installer.status() {
                let p = &s.package;
                let state = match (&s.installed, p.available()) {
                    (Some(i), _) if s.up_to_date() => format!("instalado ({})", i.dir.display()),
                    (Some(i), _) => format!("instalado na {} (a do Aylis é a {})", i.version, p.version),
                    (None, true) => format!("{} MB", p.size().div_ceil(1 << 20)),
                    (None, false) => format!("não há para {platform}"),
                };
                let deps = if p.depends.is_empty() { String::new() } else { format!(" [precisa de {}]", p.depends.join(", ")) };
                println!("{:<14} {:<14} {}{deps} — {state}", p.name, p.version, p.title);
            }
            Ok(())
        }
        Some("install") if !names.is_empty() => installer.install(&names, &control, &mut show).map(|_| ()),
        Some("remove") if names.len() == 1 => installer.remove(names[0], &mut show),
        Some("sources") => {
            let key = |k| aylis_tools::settings::list(k);
            let mut dirs = key(aylis_tools::settings::PACKAGE_DIRS);
            let mut mirrors = key(aylis_tools::settings::PACKAGE_MIRRORS);
            if args.iter().any(|a| a == "--clear") {
                dirs.clear();
                mirrors.clear();
            }
            let add_dirs = values("--add-dir");
            let add_mirrors = values("--add-mirror");
            for m in &add_mirrors {
                if !m.starts_with("https://") {
                    return Err(format!("{m}: o espelho tem de ser https"));
                }
            }
            // A origem oficial (o site do fabricante, por último): `on` (o padrão, a chave sai do
            // tools.json) ou `off` (a empresa que só aceita as origens dela; decisão de 20/11).
            let official = match values("--official").last() {
                None => None,
                Some(v) => Some(parse_on_off(v).ok_or_else(|| format!("--official {v}: use on ou off"))?),
            };
            if let Some(on) = official {
                aylis_tools::settings::set_tool(aylis_tools::settings::PACKAGE_OFFICIAL, (!on).then_some("off"))?;
                installer.sources = toolpacks::Sources::configured();
            }
            if args.iter().any(|a| a == "--clear") || !add_dirs.is_empty() || !add_mirrors.is_empty() {
                // Sem repetir (o instalador da IDE grava o espelho a cada instalação).
                for d in add_dirs {
                    if !dirs.contains(&d) {
                        dirs.push(d);
                    }
                }
                for m in add_mirrors {
                    if !mirrors.contains(&m) {
                        mirrors.push(m);
                    }
                }
                aylis_tools::settings::set_list(aylis_tools::settings::PACKAGE_DIRS, &dirs)?;
                aylis_tools::settings::set_list(aylis_tools::settings::PACKAGE_MIRRORS, &mirrors)?;
                installer.sources = toolpacks::Sources::configured();
            }
            println!("Na ordem (o primeiro com o SHA-256 certo vence):");
            for s in installer.sources.describe(&installer.paths.cache) {
                println!("  {s}");
            }
            Ok(())
        }
        Some("pack") => {
            let out = PathBuf::from(value_of(args, "--out").ok_or(PACKAGES_USAGE)?);
            let platforms: Vec<String> = match value_of(args, "--platform").as_deref() {
                Some("all") => {
                    let mut all: Vec<String> = installer.manifest.packages().iter().flat_map(|p| p.platforms.clone()).filter(|p| p.contains('-')).collect();
                    all.sort();
                    all.dedup();
                    all
                }
                Some(list) => list.split(',').map(str::to_string).collect(),
                None => Vec::new(),
            };
            let started = std::time::Instant::now();
            let report = toolpacks::pack(&installer.manifest, &installer.paths.cache, &out, &names, &platforms, &control, &mut show)?;
            for (file, size, package, platform, how) in &report.files {
                println!("  {package:<14} {platform:<15} {:>6} MB  {file} ({how})", size.div_ceil(1 << 20));
            }
            println!("{} arquivos, {} MB, em {:.0} s; índice: {}", report.files.len(), report.total().div_ceil(1 << 20), started.elapsed().as_secs_f64(), report.index.display());
            Ok(())
        }
        Some("update") => {
            let root = aylis_tools::aylis_root();
            toolpacks::update_lock(&root, &installer.paths.cache, &names, args.iter().any(|a| a == "--force"), &control, &mut show).map(|_| ())
        }
        Some("env") => {
            let env = installer.environment();
            for d in &env.path {
                println!("PATH += {}", d.display());
            }
            let wanted = env.wanted_vars();
            for (k, v) in &env.vars {
                let note = if wanted.iter().any(|(w, _)| w == k) { "" } else { " (a máquina já tem: não muda)" };
                println!("{k} = {}{note}", v.display());
            }
            Ok(())
        }
        _ => Err(PACKAGES_USAGE.into()),
    }
}

/// O `rename-project`: recusa o projeto aberto numa IDE (ela gravaria por cima com o nome
/// antigo; lá, é o Projeto → Renomear projeto) e mostra o que mudou e o que ficou.
fn rename_project(path: &std::path::Path, name: &str, new_identifier: bool) -> Result<(), String> {
    if aylis_tools::instances::list().iter().any(|i| i.project.as_deref().is_some_and(|p| aylis_tools::instances::same_path(p, path))) {
        return Err(format!("{} está aberto numa IDE do Aylis: renomeie por lá (Projeto → Renomear projeto) ou feche o projeto antes", path.display()));
    }
    let report = aylis_project::rename::rename(path, name, aylis_project::rename::RenameOptions { new_identifier })?;
    for line in &report.changed {
        println!("mudou: {line}");
    }
    for line in &report.kept {
        println!("ficou: {line}");
    }
    println!("pronto: {}", report.path.display());
    Ok(())
}

fn value_of(args: &[String], flag: &str) -> Option<String> {
    args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).cloned()
}

fn targets(args: &[String]) -> Result<Vec<Target>, String> {
    let mut out = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        if a == "--target" {
            let t = it.next().ok_or("--target sem valor")?;
            out.push(Target::from_id(t).ok_or_else(|| format!("plataforma desconhecida: {t}"))?);
        }
    }
    Ok(out)
}

fn check(args: &[String]) -> Result<(), String> {
    // Com um projeto: a verificação dele (a mesma que a IDE faz antes de Executar e Publicar).
    if let Some(file) = args.iter().find(|a| a.ends_with(".aylisproj")) {
        return check_project(std::path::Path::new(file), args.iter().any(|a| a == "--web"));
    }
    // `--language <nome>` (Rust, Python, Pascal, C++, Go, C#, TypeScript, Java); `--python`, o
    // atalho de antes.
    let language = match value_of(args, "--language") {
        Some(name) => Language::from_name(&name).ok_or_else(|| format!("linguagem desconhecida: {name}"))?,
        None if args.iter().any(|a| a == "--python") => Language::Python,
        None => Language::Rust,
    };
    let mut list = targets(args)?;
    if list.is_empty() {
        list = Target::ALL.to_vec();
    }
    let checks = env::check(language, &list, aylis_host().as_deref());
    print_checks(&checks);
    Ok(())
}

/// `aylis-tool check <projeto.aylisproj> [--web]`: os problemas do projeto; erro sai com
/// código 1 (a CI e um script de build param ali).
fn check_project(file: &std::path::Path, web: bool) -> Result<(), String> {
    let project = aylis_project::Project::open(file)?;
    let mut ui = check_ui();
    let issues = aylis_project::check::project(&project, Some(&mut ui), web);
    for issue in &issues {
        let place = match (issue.form.as_str(), issue.component.as_str()) {
            ("", _) => String::new(),
            (form, "") => format!("{form}: "),
            (form, component) => format!("{form}.{component}: "),
        };
        println!("{} {place}{}", if issue.error { "✗" } else { "!" }, issue.message);
    }
    let errors = issues.iter().filter(|i| i.error).count();
    println!("{}: {errors} erro(s), {} aviso(s)", project.name, issues.len() - errors);
    if errors > 0 { Err(format!("{errors} erro(s) no projeto")) } else { Ok(()) }
}

/// O `Ui` em que a verificação carrega os forms: todas as classes, as mesmas do designer da
/// IDE (o 3D e o `DocViewer` ficam fora do registro remoto, que também roda no navegador).
fn check_ui() -> aylis_core::Ui {
    let mut ui = aylis_core::Ui::new();
    aylis_remote::register_all(&mut ui);
    aylis_3d::register(&mut ui);
    aylis_docview::register(&mut ui);
    ui.set_design_mode(false);
    ui
}

/// `aylis-tool build <projeto.aylisproj>`: gera, verifica e compila, parando no primeiro erro
/// (sai com código 1). Com `--json`, uma linha de JSON por evento (`aylis_tools::build`), o
/// que a IDE lê.
fn build(args: &[String]) -> Result<(), String> {
    use aylis_tools::build::{self, BuildEvent};
    let json = args.iter().any(|a| a == "--json");
    let flag = |f: &str| args.iter().any(|a| a == f);
    let emit = |value: serde_json::Value| {
        use std::io::Write;
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{value}");
        let _ = out.flush();
    };
    if json {
        emit(build::start_json());
    }
    // Interrompido pela IDE, o cargo que este iniciou não fica compilando sozinho.
    aylis_tools::process::children_die_with_me();
    let result = (|| -> Result<String, String> {
        let path = args.first().filter(|a| !a.starts_with("--")).ok_or("informe o .aylisproj")?;
        let project = with_language(Project::open(std::path::absolute(path).map_err(|e| format!("{path}: {e}"))?)?, args)?;
        let target = targets(args)?.first().copied().unwrap_or(Target::Desktop);
        let mut options = build::Options::new(target);
        options.release = flag("--release");
        options.generate = !flag("--no-generate");
        options.compile = !flag("--no-compile");
        let mut ui = check_ui();
        let message = build::build(&project, &options, Some(&mut ui), &Control::new(), &mut |e| {
            if json {
                emit(build::to_json(&e));
                return;
            }
            match e {
                BuildEvent::Event(e) => print(e),
                BuildEvent::Generated => {}
                BuildEvent::Issues(issues) => {
                    for issue in &issues {
                        let place = match (issue.form.as_str(), issue.component.as_str()) {
                            ("", _) => String::new(),
                            (form, "") => format!("{form}: "),
                            (form, component) => format!("{form}.{component}: "),
                        };
                        println!("{} {place}{}", if issue.error { "✗" } else { "!" }, issue.message);
                    }
                }
                BuildEvent::Built(_) => {}
            }
        });
        message
    })();
    if json {
        emit(build::end_json(&result));
        // O fim já foi dito no JSON; o código de saída ainda diz se deu certo.
        return result.map(|_| ()).map_err(|_| String::new());
    }
    result.map(|message| println!("{message}"))
}

fn print_checks(checks: &[aylis_tools::env::Check]) {
    let mut last = None;
    for c in checks {
        if last != Some(c.target) {
            println!("\n{}", c.target.name());
            last = Some(c.target);
        }
        let mark = match c.status {
            Status::Ok => "✓",
            Status::Warning => "!",
            Status::Missing => "✗",
        };
        println!("  {mark} {:<34} {}", c.name, c.detail);
        if c.status != Status::Ok {
            if let Some(fix) = &c.fix {
                println!("      corrigir: {}", fix.command_line());
            }
            if let Some(help) = &c.help {
                println!("      {help}");
            }
        }
    }
}

/// `--language go` (a pasta ou o nome): roda o código daquela linguagem, sem mudar a ativa
/// no `.aylisproj`.
fn with_language(project: Project, args: &[String]) -> Result<Project, String> {
    match value_of(args, "--language") {
        Some(l) => Language::ALL
            .into_iter()
            .find(|x| x.folder().eq_ignore_ascii_case(&l) || x.name().eq_ignore_ascii_case(&l))
            .map(|x| project.with_language(x))
            .ok_or_else(|| format!("linguagem desconhecida: {l} (use {})", Language::ALL.map(|x| x.folder()).join(", "))),
        None => Ok(project),
    }
}

fn with_project(args: &[String], f: impl FnOnce(Project, Target, Option<PathBuf>) -> Result<(), String>) -> Result<(), String> {
    let path = args.first().filter(|a| !a.starts_with("--")).ok_or("informe o .aylisproj")?;
    // Caminho absoluto: o aylis-host roda na pasta do projeto.
    let project = with_language(Project::open(std::path::absolute(path).map_err(|e| format!("{path}: {e}"))?)?, args)?;
    let target = targets(args)?.first().copied().unwrap_or(Target::Desktop);
    let out = args.iter().position(|a| a == "--out").and_then(|i| args.get(i + 1)).map(PathBuf::from);
    f(project, target, out)
}

fn print(event: Event) {
    match event {
        Event::Step(s) => println!("▶ {s}"),
        Event::Line(l, _) => println!("{l}"),
        Event::Progress { .. } => {}
        Event::Diagnostic(d) => {
            let level = match d.level {
                Level::Error => "erro",
                Level::Warning => "aviso",
                Level::Note => "nota",
            };
            match &d.location {
                Some(l) => println!("{level}: {}:{}:{}: {}", l.file.display(), l.line, l.column, d.message),
                None => println!("{level}: {}", d.message),
            }
        }
    }
}

/// O `aylis-host` ao lado deste executável.
fn aylis_host() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    Some(dir.join(env::exe("aylis-host"))).filter(|p| p.is_file())
}

#[cfg(test)]
mod packages_tests {
    /// O `--official` do `packages sources`: `on`/`off` e os sinônimos; o resto é recusado.
    #[test]
    fn the_official_option_reads_on_and_off() {
        for on in ["on", "ON", "sim", "true", "1"] {
            assert_eq!(super::parse_on_off(on), Some(true), "{on}");
        }
        for off in ["off", "não", "nao", "false", "0", " Off "] {
            assert_eq!(super::parse_on_off(off), Some(false), "{off}");
        }
        assert_eq!(super::parse_on_off("talvez"), None);
    }
}

#[cfg(test)]
mod check_tests {
    /// A verificação (Executar, Publicar, `check`, `build`) carrega o form com um `DocViewer`:
    /// sem o registro dele, o projeto ficava com "classe 'DocViewer' não registrada".
    #[test]
    fn the_check_loads_a_form_with_a_doc_viewer() {
        let mut ui = super::check_ui();
        let form = ui.create("Form", None).unwrap();
        assert!(ui.create("DocViewer", Some(form)).is_ok(), "classe 'DocViewer' não registrada");
    }
}
