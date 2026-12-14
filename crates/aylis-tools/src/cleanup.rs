//! Limpeza da pasta `target`: o cargo nunca apaga o que compilou, e cada versão de
//! dependência, feature, alvo e projeto deixa a sua cópia (dezenas de GB com o tempo; só
//! trocar o `-p` de um `cargo test` muda as features unificadas e compila tudo de novo com
//! outro hash). Editar um fonte não deixa cópia: o hash não depende do conteúdo, e o arquivo
//! novo é gravado por cima.
//!
//! Cada unidade de compilação do cargo tem um hash de 16 dígitos repetido em
//! `.fingerprint/<pacote>-<hash>`, `deps/<crate>-<hash>.*`, `examples/<nome>-<hash>.*` e
//! `build/<pacote>-<hash>` (o nome muda: `aylis-ide` num, `aylis_ide` no outro; o hash é o
//! mesmo). Uma unidade sai de todos esses lugares de uma vez.
//!
//! As que um projeto compilou pelo aylis estão no índice ([`crate::build_index`]) e saem quando
//! nenhum projeto vivo precisa mais delas:
//! - as do próprio projeto (o código, os testes, os exemplos), `project_days` depois da última
//!   compilação que as usou (o `output.cleanup_days` do `.aylisproj` muda o prazo do projeto);
//! - as compartilhadas (o aylis, as dependências), `shared_days` depois do último projeto;
//! - nos dois casos, logo que o projeto passa a usar outra do mesmo alvo (uma versão nova do
//!   Rust ou da dependência), guardada uma alternativa recente; e as de um projeto apagado.
//!   Cada projeto guarda as suas: dois projetos com features diferentes do aylis não apagam a
//!   cópia um do outro.
//!
//! As que o índice não conhece (o cargo no terminal, no editor) seguem a regra de antes: saem
//! sem uso há `untracked_days`, ou substituídas, quando o mesmo alvo (pacote + lib/bin/teste)
//! tem uma compilação mais nova e esta não foi usada junto com ela nem é a alternativa usada
//! nas últimas 24 horas.
//!
//! O `incremental/` (nomes `<crate>-<base36>`, sem o hash) segue a regra de dias e de
//! substituição por crate. Se uma unidade apagada ainda for usada, o cargo vê que falta e
//! compila de novo.
//!
//! Nenhuma regra tira o compilado na última hora, e cada perfil só é limpo com a trava dele
//! (`.cargo-lock`): as regras rodam com um cargo compilando (o `cargo check` do editor quase
//! sempre está), e só esperam quando alguém lê as unidades sem a trava (os testes e os doctests
//! de um `cargo test`; veja `Busy`).
//!
//! Com o disco abaixo de `min_free_gb` livres (`cleanup_min_free_gb` nas Opções; 0 desliga), a
//! limpeza automática não espera a hora: depois das regras acima, se ainda faltar espaço, saem
//! o que o índice não quer mais, o incremental antigo e, sem ninguém lendo as unidades fora da
//! trava, as unidades usadas há mais tempo, até o disco voltar ao mínimo (o usado na última
//! hora fica: é o que se está compilando).
//!
//! As pastas irmãs da compartilhada (`target-rel`, `target-pr1` ao lado de `target`), que o
//! cargo cria com um `CARGO_TARGET_DIR` próprio, saem inteiras: sem uso há `untracked_days`,
//! e, faltando espaço, antes de qualquer unidade da compartilhada, da usada há mais tempo
//! para a mais nova (a usada na última hora e a com um cargo compilando ficam). Faltando
//! espaço, a limpeza roda mesmo com outro cargo na máquina; e a IDE confere o disco de tempos
//! em tempos, não só ao abrir (o cargo chamado direto não passa pelo Aylis).
//!
//! A compilação com cobertura do Rust ([`crate::line_coverage`]) fica em `<target>/aylis-coverage`,
//! com o seu próprio índice (o `process::cargo` anota na pasta que recebe): sai o que nenhum
//! projeto vivo usou nos últimos [`COVERAGE_DAYS`] dias (decidido em 08/12), e, faltando espaço,
//! ela perde as unidades antes da compartilhada (é uma cópia, refeita no próximo "Executar com
//! cobertura"). As regras de fora do índice da compartilhada não entram nela.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::build_index::{self, Index};

/// Quanto foi apagado.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cleanup {
    pub units: usize,
    pub bytes: u64,
    /// Foi por falta de espaço: o disco estava abaixo do mínimo das Opções.
    pub low_space: bool,
}

impl std::ops::AddAssign for Cleanup {
    fn add_assign(&mut self, r: Cleanup) {
        self.units += r.units;
        self.bytes += r.bytes;
        self.low_space |= r.low_space;
    }
}

/// Dias sem uso até a limpeza apagar uma unidade fora do índice que não foi substituída.
pub const DEFAULT_DAYS: u64 = 7;
/// Dias que o que é só de um projeto fica depois da última compilação dele.
pub const DEFAULT_PROJECT_DAYS: u64 = 14;
/// Dias que o compartilhado (o Aylis, as dependências) fica depois do último projeto que usou.
pub const DEFAULT_SHARED_DAYS: u64 = 30;
/// O espaço livre mínimo no disco da pasta de compilação, em GB: abaixo dele, a limpeza
/// apaga o usado há mais tempo até voltar a ele.
pub const DEFAULT_MIN_FREE_GB: u64 = 10;
/// O que foi usado há menos que isto não sai por falta de espaço (a compilação em curso).
const IN_USE: Duration = Duration::from_secs(3600);
const GB: u64 = 1024 * 1024 * 1024;
/// Uma unidade do índice que nenhum projeto quer mais ainda fica este tempo depois do último
/// uso no disco (o cargo de fora do aylis pode estar usando).
const ORPHAN: Duration = ALTERNATE;
/// Unidades do mesmo alvo usadas até este tempo antes da mais nova são da mesma compilação
/// (um crate com features diferentes para o build script e para o programa).
const SAME_BUILD: Duration = Duration::from_secs(15 * 60);
/// Uma alternativa (outro `-p`, outras features) fica por este tempo: alternar entre dois
/// comandos não recompila tudo a cada vez.
const ALTERNATE: Duration = Duration::from_secs(24 * 3600);
/// Quantas pastas do `incremental/` ficam por crate (lib, bin e teste da lib dividem o nome).
const INCREMENTAL_PER_CRATE: usize = 4;
/// A pasta da compilação com cobertura, dentro da compartilhada (`line_coverage`).
pub const COVERAGE_DIR: &str = "aylis-coverage";
/// Dias sem uso até a compilação com cobertura de um projeto sair.
pub const COVERAGE_DAYS: u64 = 7;

/// A pasta da compilação com cobertura da pasta de compilação `target`.
pub fn coverage_dir(target: &Path) -> PathBuf {
    target.join(COVERAGE_DIR)
}

/// O tamanho da pasta da cobertura (`None`: ela não existe), para o `aylis-tool clean`.
pub fn coverage_size(target: &Path) -> Option<u64> {
    let dir = coverage_dir(target);
    dir.is_dir().then(|| size(&dir))
}

/// A limpeza da pasta da cobertura pelo índice dela: sai o que nenhum projeto vivo usou nos
/// últimos [`COVERAGE_DAYS`] dias (o `output.cleanup_days` do `.aylisproj`, como no resto, vale
/// também aqui), o substituído e o de projeto apagado.
fn clean_coverage(target: &Path, policy: &Policy, now: SystemTime) -> Cleanup {
    let dir = coverage_dir(target);
    if !dir.is_dir() {
        return Cleanup::default();
    }
    let policy = Policy { untracked_days: COVERAGE_DAYS, project_days: COVERAGE_DAYS, shared_days: COVERAGE_DAYS, min_free_gb: policy.min_free_gb };
    clean_with(&dir, &policy, now)
}

/// A limpeza automática: no máximo uma vez por hora (o `aylis-tool` chama antes de compilar,
/// a IDE ao abrir e a cada 10 minutos). Guarda a hora da última em `target/.aylis-cleanup`.
pub fn automatic(target: &Path) -> Option<Cleanup> {
    automatic_with(target, rust_activity(), &Policy::from_settings(), free_space(target), SystemTime::now())
}

/// O [`automatic`] com quem usa a pasta, os prazos, o espaço livre do disco e "agora" dados
/// (os testes).
///
/// As regras (o substituído, as versões antigas, os dias) rodam com um cargo compilando na
/// máquina: cada perfil só com a trava dele, e o usado na última hora fica. Antes elas
/// esperavam a máquina parar, e com a IDE aberta o `cargo check` do editor roda quase sempre:
/// o substituído nunca saía (27 GB, 12/12). Só esperam quando alguém lê as unidades sem a trava
/// ([`Busy::Reading`]: os testes e os doctests de um `cargo test`).
///
/// Faltando espaço, roda mesmo assim e não espera a hora (com várias sessões compilando, o disco
/// chegou a zero com a limpeza esperando, 07/12), na ordem de [`free_up`].
fn automatic_with(target: &Path, busy: Busy, policy: &Policy, free: Option<u64>, now: SystemTime) -> Option<Cleanup> {
    if !target.is_dir() {
        return None;
    }
    let short = shortage(policy, free);
    let marker = target.join(".aylis-cleanup");
    let recent = std::fs::metadata(&marker)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| now.duration_since(t).ok())
        .is_some_and(|e| e < Duration::from_secs(3600));
    let rules = !recent && busy != Busy::Reading;
    // Faltando espaço, não espera a hora.
    if !rules && short == 0 {
        return None;
    }
    let mut r = Cleanup::default();
    if rules {
        mark(&marker, now);
        r += clean_with(target, policy, now);
        r += clean_coverage(target, policy, now);
        r += clean_sibling_units(target, policy, now);
        r += clean_siblings(target, days_before(now, policy.untracked_days), u64::MAX, now);
    }
    // As pastas irmãs (`target-*`) antes da compartilhada: são cópias que nenhum projeto indexa.
    if short > r.bytes {
        r += clean_siblings(target, now, short - r.bytes, now);
    }
    if short > r.bytes {
        r += free_up(target, short - r.bytes, policy, now, busy);
    }
    r.low_space = short > 0;
    Some(r)
}

/// Marca a hora da limpeza. Pela data, e não regravando o arquivo: no Windows, gravar 0 bytes
/// num arquivo vazio não muda a data, e a marca ficou em 22/11 (a limpeza rodava a cada chamada).
fn mark(marker: &Path, now: SystemTime) {
    if let Ok(f) = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(marker) {
        let _ = f.set_modified(now);
    }
}

/// O aviso de disco acabando, para a saída do `aylis-tool` (a IDE monta o dela, traduzido):
/// o que a limpeza soltou e o que está livre agora. `None`: não faltava espaço.
pub fn low_space_notice(target: &Path, r: &Cleanup) -> Option<String> {
    r.low_space.then(|| {
        format!(
            "pouco espaço no disco da pasta de compilação: a limpeza soltou {} MB; livres agora: {} GB (mínimo nas Opções: {} GB)",
            r.bytes / (1024 * 1024),
            free_space(target).map_or("?".to_string(), |f| format!("{:.1}", f as f64 / GB as f64)),
            Policy::from_settings().min_free_gb
        )
    })
}

/// As pastas de compilação irmãs da compartilhada (`F:\aylis\target-rel` ao lado de
/// `F:\aylis\target`): o cargo chamado com um `CARGO_TARGET_DIR` próprio (o release longe do
/// debug, um worktree na mesma versão, os checks de outra plataforma) as cria e ninguém apaga.
/// Só conta a que tem um perfil do cargo (`.fingerprint`); com o último uso de cada uma.
fn siblings(target: &Path) -> Vec<(PathBuf, SystemTime)> {
    let (Some(parent), Some(name)) = (target.parent(), target.file_name()) else { return Vec::new() };
    let prefix = format!("{}-", name.to_string_lossy());
    let mut out = Vec::new();
    for e in std::fs::read_dir(parent).into_iter().flatten().flatten() {
        let path = e.path();
        if !e.file_name().to_string_lossy().starts_with(&prefix) || !path.is_dir() {
            continue;
        }
        let found = profiles(&path);
        // O último uso: o que o cargo grava no perfil e nas pastas dele. A data das pastas não
        // serve: apagar algo dentro delas (uma limpeza) também a muda.
        // No perfil, só os arquivos (as subpastas são as que a limpeza esvazia).
        let used = found
            .iter()
            .flat_map(|p| [(p.clone(), true), (p.join(".fingerprint"), false), (p.join("deps"), false), (p.join("incremental"), false)])
            .flat_map(|(p, files_only)| std::fs::read_dir(p).into_iter().flatten().flatten().map(move |e| (e, files_only)))
            .filter_map(|(e, files_only)| e.metadata().ok().filter(|m| !(files_only && m.is_dir())).and_then(|m| m.modified().ok()))
            .max();
        if let Some(used) = used {
            out.push((path, used));
        }
    }
    out
}

/// As regras por unidade (a substituição, os dias, o incremental) também nas pastas irmãs: a
/// `target-rel` tinha 7.582 unidades para 1.063 alvos (75 cópias do `aylis-core`, uma por
/// versão, features ou `-p`; 169 GB, 07/12). A usada na última hora fica de fora: o cargo de
/// outra sessão pode estar nos testes, já sem a trava, lendo as bibliotecas.
fn clean_sibling_units(target: &Path, policy: &Policy, now: SystemTime) -> Cleanup {
    let mut r = Cleanup::default();
    for (dir, used) in siblings(target) {
        if now.duration_since(used).is_ok_and(|d| d > IN_USE) {
            r += clean_with(&dir, policy, now);
        }
    }
    r
}

/// Apaga inteiras as pastas irmãs sem uso desde `limit`, da usada há mais tempo para a mais
/// nova, até soltar `needed` bytes. A usada na última hora fica, e a que tem um cargo
/// compilando (a trava de um perfil) também.
fn clean_siblings(target: &Path, limit: SystemTime, needed: u64, now: SystemTime) -> Cleanup {
    let mut found = siblings(target);
    found.retain(|(_, used)| *used < limit && now.duration_since(*used).is_ok_and(|d| d > IN_USE));
    found.sort_by_key(|(_, used)| *used);
    let mut r = Cleanup::default();
    for (dir, _) in found {
        if r.bytes >= needed {
            break;
        }
        // Todas as travas soltas; as nossas são largadas antes de apagar (o Windows não apaga
        // um arquivo aberto).
        let profiles = profiles(&dir);
        let locks: Vec<_> = profiles.iter().map(|p| cargo_lock(p)).collect();
        if locks.iter().any(Option::is_none) {
            continue;
        }
        drop(locks);
        let units = profiles.iter().map(|p| std::fs::read_dir(p.join(".fingerprint")).map_or(0, |d| d.count())).sum::<usize>();
        // O que saiu mesmo se o meio falhar (um arquivo aberto por outro programa).
        let before = size(&dir);
        let _ = std::fs::remove_dir_all(&dir);
        let bytes = before.saturating_sub(size(&dir));
        if bytes > 0 {
            r += Cleanup { units, bytes, low_space: false };
        }
    }
    r
}

/// Quantos bytes faltam para o disco ficar com o mínimo livre (0: está bem, ou desligado).
fn shortage(policy: &Policy, free: Option<u64>) -> u64 {
    match free {
        Some(free) if policy.min_free_gb > 0 => (policy.min_free_gb.saturating_mul(GB)).saturating_sub(free),
        _ => 0,
    }
}

/// O espaço livre no disco de `path` (o disco montado mais fundo que o contém).
pub fn free_space(path: &Path) -> Option<u64> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        // Comparando o texto (o `canonicalize` do Windows põe `\\?\` na frente).
        let norm = |p: &Path| {
            let s = p.to_string_lossy().replace('\\', "/");
            let s = s.strip_prefix("//?/").unwrap_or(&s).to_string();
            if cfg!(windows) { s.to_lowercase() } else { s }
        };
        let full = norm(&path.canonicalize().unwrap_or_else(|_| path.to_path_buf()));
        let disks = sysinfo::Disks::new_with_refreshed_list();
        disks
            .list()
            .iter()
            .filter_map(|d| {
                let mount = norm(d.mount_point());
                let mount = if mount.ends_with('/') { mount } else { format!("{mount}/") };
                (full.starts_with(&mount) || format!("{full}/") == mount).then_some((mount.len(), d.available_space()))
            })
            .max_by_key(|(len, _)| *len)
            .map(|(_, free)| free)
    }
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        None
    }
}

/// Solta `needed` bytes por falta de espaço, nesta ordem, cada etapa com a trava do perfil e sem
/// o usado na última hora (a cobertura antes da compartilhada em cada uma: é uma cópia, refeita
/// no próximo "Executar com cobertura"):
/// 1. as unidades que o índice não quer mais (versões antigas, projetos apagados);
/// 2. o `incremental` antigo (só o rustc o lê, compilando, com a trava);
/// 3. só sem ninguém lendo as unidades fora da trava ([`Busy::Reading`]), as unidades usadas
///    há mais tempo. Uma unidade em dia não é regravada (a data dela é a da última compilação),
///    então "usada há mais de uma hora" não quer dizer que ninguém a use: com um `cargo test`
///    nos testes ou nos doctests, já sem a trava, ela sumia no meio (os `.rlib` dos erros 2 e
///    1006 e o LNK1120, 12/12).
fn free_up(target: &Path, needed: u64, policy: &Policy, now: SystemTime, busy: Busy) -> Cleanup {
    let coverage = coverage_dir(target);
    let coverage_policy = Policy { untracked_days: COVERAGE_DAYS, project_days: COVERAGE_DAYS, shared_days: COVERAGE_DAYS, min_free_gb: policy.min_free_gb };
    let mut places: Vec<(PathBuf, std::rc::Rc<Verdict>)> = Vec::new();
    for (dir, policy) in [(coverage.as_path(), &coverage_policy), (target, policy)] {
        let v = std::rc::Rc::new(verdict(&Index::load(dir), policy, now));
        places.extend(profiles(dir).into_iter().map(|p| (p, v.clone())));
    }
    let old = |used: SystemTime| now.duration_since(used).is_ok_and(|d| d > IN_USE);
    let mut r = Cleanup::default();
    for stage in [Stage::Unwanted, Stage::Incremental, Stage::Oldest] {
        if stage == Stage::Oldest && busy == Busy::Reading {
            break;
        }
        for (profile, v) in &places {
            if r.bytes >= needed {
                return r;
            }
            let Some(_lock) = cargo_lock(profile) else { continue };
            let folder = if stage == Stage::Incremental { "incremental" } else { ".fingerprint" };
            let mut items: Vec<(SystemTime, PathBuf, Option<String>)> = Vec::new();
            for e in std::fs::read_dir(profile.join(folder)).into_iter().flatten().flatten() {
                let Some(used) = newest(&e.path()).filter(|u| old(*u)) else { continue };
                let name = e.file_name().to_string_lossy().to_string();
                let hash = name_and_hash(&name).map(|(_, h)| h.to_string());
                let wanted = match (&stage, &hash) {
                    (Stage::Incremental, _) => true,
                    (_, None) => false,
                    (Stage::Unwanted, Some(h)) => v.known.contains(h) && !v.keep.contains(h),
                    (Stage::Oldest, Some(_)) => true,
                };
                if wanted {
                    items.push((used, e.path(), hash));
                }
            }
            items.sort_by_key(|(used, ..)| *used);
            for (_, path, hash) in items {
                if r.bytes >= needed {
                    return r;
                }
                match hash.filter(|_| stage != Stage::Incremental) {
                    Some(hash) => r += delete_units(profile, &HashSet::from([hash])),
                    None => r.bytes += delete(&path),
                }
            }
        }
    }
    r
}

/// As etapas do [`free_up`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Unwanted,
    Incremental,
    Oldest,
}

/// Quem usa as unidades da pasta de compilação agora.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Busy {
    /// Nenhuma ferramenta do Rust rodando.
    Idle,
    /// Só compilando (`cargo build`, `check`, `clippy`, o rustc): o cargo segura a trava do
    /// perfil enquanto decide o que está em dia e compila (conferido no cargo 1.99: as três
    /// travas, `.cargo-lock`, `.cargo-build-lock` e `.cargo-artifact-lock`), e o que sai com a
    /// trava na mão ele vê que falta e compila de novo.
    Building,
    /// Alguém lê as unidades sem a trava: o `cargo test` (ele a solta depois de compilar e roda
    /// os testes e os doctests com os `.rlib` e os `.exe` de `deps`), o rustdoc, um executável
    /// de teste rodando (`<nome>-<hash>.exe`, também pelo `aylis-tool test-all`).
    Reading,
}

/// O que as ferramentas do Rust desta máquina estão fazendo (veja [`Busy`]). Com a pasta de
/// compilação única, uma limpeza no meio de um `cargo test` apagava as bibliotecas que os
/// doctests iam usar (12/11); o rust-analyzer só conta pelos cargo que ele chama.
fn rust_activity() -> Busy {
    #[cfg(not(target_arch = "wasm32"))]
    {
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
        let mut system = System::new();
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        let me = sysinfo::get_current_pid().ok();
        let mut busy = Busy::Idle;
        // Os que dependem da linha de comando (o cargo, o aylis-tool): lida só deles, que é cara.
        let mut ask = Vec::new();
        for (pid, p) in system.processes() {
            if Some(*pid) == me {
                continue;
            }
            match process_kind(&p.name().to_string_lossy()) {
                ProcessKind::Reader => return Busy::Reading,
                ProcessKind::Builder => busy = Busy::Building,
                ProcessKind::Cargo => {
                    busy = Busy::Building;
                    ask.push((*pid, true));
                }
                ProcessKind::AylisTool => ask.push((*pid, false)),
                ProcessKind::Other => {}
            }
        }
        if ask.is_empty() {
            return busy;
        }
        let pids: Vec<_> = ask.iter().map(|(pid, _)| *pid).collect();
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&pids), false, ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always));
        for (pid, cargo) in ask {
            let args: Vec<String> = system.process(pid).map(|p| p.cmd().iter().map(|a| a.to_string_lossy().to_string()).collect()).unwrap_or_default();
            // Um cargo cuja linha não se lê (de outro usuário): pode estar nos testes.
            if (cargo && args.is_empty()) || reads_units(&args, cargo) {
                return Busy::Reading;
            }
        }
        busy
    }
    #[cfg(target_arch = "wasm32")]
    Busy::Idle
}

/// O que um processo é para a limpeza, pelo nome.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
#[derive(Debug, PartialEq, Eq)]
enum ProcessKind {
    Reader,
    Builder,
    /// O cargo (o do rustup também se chama assim): depende do subcomando.
    Cargo,
    /// O `aylis-tool`: só o `test-all` roda executáveis de teste.
    AylisTool,
    Other,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn process_kind(name: &str) -> ProcessKind {
    let name = name.to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    match name {
        "rustdoc" | "cargo-nextest" | "cargo-llvm-cov" | "cargo-miri" => ProcessKind::Reader,
        "rustc" | "clippy-driver" | "cargo-clippy" => ProcessKind::Builder,
        "cargo" => ProcessKind::Cargo,
        "aylis-tool" => ProcessKind::AylisTool,
        // Um executável de teste de `deps` (`aylis_core-0123456789abcdef.exe`).
        _ if name_and_hash(name).is_some() => ProcessKind::Reader,
        _ => ProcessKind::Other,
    }
}

/// A linha de comando de um cargo (ou do `aylis-tool`) que lê unidades sem a trava do perfil.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
fn reads_units(args: &[String], cargo: bool) -> bool {
    let before_end = args.iter().skip(1).take_while(|a| *a != "--");
    if cargo {
        before_end.map(String::as_str).any(|a| matches!(a, "test" | "t" | "bench" | "doc" | "rustdoc" | "miri" | "nextest" | "llvm-cov"))
    } else {
        before_end.map(String::as_str).any(|a| a == "test-all")
    }
}

/// Os prazos da limpeza.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    /// O que não está no índice.
    pub untracked_days: u64,
    /// O que é só de um projeto (sem o `output.cleanup_days` dele).
    pub project_days: u64,
    /// O compartilhado entre projetos.
    pub shared_days: u64,
    /// O espaço livre mínimo no disco, em GB (0: sem limpeza por espaço).
    pub min_free_gb: u64,
}

impl Default for Policy {
    fn default() -> Self {
        Policy { untracked_days: DEFAULT_DAYS, project_days: DEFAULT_PROJECT_DAYS, shared_days: DEFAULT_SHARED_DAYS, min_free_gb: DEFAULT_MIN_FREE_GB }
    }
}

impl Policy {
    /// Os prazos das Opções da IDE (`cleanup_project_days`, `cleanup_shared_days`) e o mínimo
    /// livre (`cleanup_min_free_gb`).
    pub fn from_settings() -> Policy {
        let d = Policy::default();
        Policy {
            untracked_days: d.untracked_days,
            project_days: crate::settings::number("cleanup_project_days").unwrap_or(d.project_days),
            shared_days: crate::settings::number("cleanup_shared_days").unwrap_or(d.shared_days),
            min_free_gb: crate::settings::number("cleanup_min_free_gb").unwrap_or(d.min_free_gb),
        }
    }
}

/// Apaga o que não serve mais, em todos os perfis e alvos de `target`; `days` é o prazo do
/// que está fora do índice (os outros vêm das Opções).
/// Com o disco abaixo do mínimo, também solta o que falta, como a automática (as pastas
/// irmãs primeiro).
pub fn clean(target: &Path, days: u64) -> Cleanup {
    let now = SystemTime::now();
    let policy = Policy { untracked_days: days, ..Policy::from_settings() };
    let mut r = clean_with(target, &policy, now);
    r += clean_coverage(target, &policy, now);
    r += clean_sibling_units(target, &policy, now);
    r += clean_siblings(target, days_before(now, days), u64::MAX, now);
    let short = shortage(&policy, free_space(target));
    if short > 0 {
        r += clean_siblings(target, now, short, now);
        // O disco medido de novo: o que as irmãs soltaram já conta.
        let rest = shortage(&policy, free_space(target));
        if rest > 0 {
            r += free_up(target, rest, &policy, now, rust_activity());
        }
        r.low_space = true;
    }
    r
}

/// O que o índice decide: as unidades que ficam e todas as que ele conhece.
#[derive(Default)]
struct Verdict {
    keep: HashSet<String>,
    known: HashSet<String>,
}

fn secs(t: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(t)
}

fn days_before(now: SystemTime, days: u64) -> SystemTime {
    now.checked_sub(Duration::from_secs(days.saturating_mul(24 * 3600))).unwrap_or(UNIX_EPOCH)
}

fn verdict(index: &Index, policy: &Policy, now: SystemTime) -> Verdict {
    let mut v = Verdict::default();
    for (dir, project) in &index.projects {
        v.known.extend(project.units.keys().cloned());
        if !build_index::alive(dir) {
            continue;
        }
        let own_days = build_index::project_days(dir).unwrap_or(policy.project_days);
        // Por alvo, dentro do projeto: a mais nova substitui as outras.
        let mut groups: HashMap<(bool, &str), Vec<(&String, SystemTime)>> = HashMap::new();
        for (hash, u) in &project.units {
            groups.entry((u.own, u.target.as_str())).or_default().push((hash, secs(u.used)));
        }
        for ((own, _), group) in groups {
            let limit = days_before(now, if own { own_days } else { policy.shared_days });
            let all: Vec<&String> = group.iter().map(|(h, _)| *h).collect();
            let out: HashSet<&String> = superseded(group, limit, now, usize::MAX).into_iter().collect();
            v.keep.extend(all.into_iter().filter(|h| !out.contains(h)).cloned());
        }
    }
    v
}

/// A limpeza com prazos e "agora" dados (os testes adiantam o relógio).
pub fn clean_with(target: &Path, policy: &Policy, now: SystemTime) -> Cleanup {
    // A trava do índice: uma compilação que terminar agora espera para anotar.
    let lock = build_index::lock(target);
    let mut index = Index::load(target);
    let v = verdict(&index, policy, now);
    let limit = days_before(now, policy.untracked_days);
    let mut total = Cleanup::default();
    let mut present = HashSet::new();
    let mut deleted = HashSet::new();
    for profile in profiles(target) {
        let r = clean_profile(&profile, limit, now, &v);
        total += r.cleanup;
        present.extend(r.present);
        deleted.extend(r.deleted);
    }
    // O índice só com o que ainda existe, de projetos que ainda existem.
    if lock.is_some() && !index.projects.is_empty() {
        let before = index.clone();
        index.projects.retain(|dir, _| build_index::alive(dir));
        for p in index.projects.values_mut() {
            p.units.retain(|h, _| present.contains(h) && !deleted.contains(h));
        }
        index.projects.retain(|_, p| !p.units.is_empty());
        if index != before {
            let _ = index.save(target);
        }
    }
    total
}

/// Apaga o que é só do projeto em `dir` (o que outro projeto vivo usa fica) e tira o projeto
/// do índice: o "Limpar a compilação deste projeto". Vale também para a compilação com
/// cobertura dele.
pub fn clean_project(target: &Path, dir: &Path) -> Cleanup {
    let mut total = clean_project_in(target, dir);
    let coverage = coverage_dir(target);
    if coverage.is_dir() {
        total += clean_project_in(&coverage, dir);
    }
    total
}

fn clean_project_in(target: &Path, dir: &Path) -> Cleanup {
    let Some(_lock) = build_index::lock(target) else { return Cleanup::default() };
    let mut index = Index::load(target);
    let Some(entry) = index.projects.remove(&build_index::project_key(dir)) else { return Cleanup::default() };
    let others = verdict(&index, &Policy::from_settings(), SystemTime::now());
    let stale: HashSet<String> = entry.units.into_iter().filter(|(h, u)| u.own && !others.keep.contains(h)).map(|(h, _)| h).collect();
    let mut total = Cleanup::default();
    for profile in profiles(target) {
        let Some(_cargo) = cargo_lock(&profile) else { continue };
        total += delete_units(&profile, &stale);
    }
    let _ = index.save(target);
    total
}

/// O tamanho da pasta de compilação (para a tela de opções).
pub fn size_of(target: &Path) -> u64 {
    size(target)
}

/// As pastas de perfil (`target/debug`, `target/x86_64-linux-android/release`...): as que
/// têm `.fingerprint`. Sem as da cobertura (`aylis-coverage/debug`), que têm índice e regra
/// próprios ([`clean_coverage`]).
fn profiles(target: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(target) else { return out };
    for e in entries.flatten() {
        let p = e.path();
        if !p.is_dir() || e.file_name() == COVERAGE_DIR {
            continue;
        }
        if p.join(".fingerprint").is_dir() {
            out.push(p);
        } else if let Ok(sub) = std::fs::read_dir(&p) {
            out.extend(sub.flatten().map(|s| s.path()).filter(|s| s.join(".fingerprint").is_dir()));
        }
    }
    out
}

/// O nome e o hash de `aylis_core-0123456789abcdef.rlib` ou `aylis-core-0123456789abcdef`.
pub(crate) fn name_and_hash(file: &str) -> Option<(&str, &str)> {
    let base = file.split('.').next()?;
    let (name, hash) = base.rsplit_once('-')?;
    (hash.len() == 16 && hash.chars().all(|c| c.is_ascii_hexdigit()) && !name.is_empty()).then_some((name, hash))
}

/// O alvo de uma unidade: o pacote e o tipo (`lib-aylis_core`, `test-integration-test-fps`,
/// `run-build-script-build-script-build`...), do arquivo que o cargo grava na pasta dela.
fn target_key(folder: &Path, package: &str) -> String {
    let kind = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| !n.ends_with(".json") && !n.starts_with("dep-") && n != "invoked.timestamp" && n != "output")
        .min()
        .unwrap_or_default();
    format!("{package}/{kind}")
}

/// A modificação mais nova dentro de uma pasta (um nível) ou do arquivo.
fn newest(p: &Path) -> Option<SystemTime> {
    let mut t = std::fs::metadata(p).and_then(|m| m.modified()).ok()?;
    if let Ok(entries) = std::fs::read_dir(p) {
        for e in entries.flatten() {
            if let Ok(m) = e.metadata().and_then(|m| m.modified()) {
                t = t.max(m);
            }
        }
    }
    Some(t)
}

fn size(p: &Path) -> u64 {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.is_dir() => std::fs::read_dir(p).map(|r| r.flatten().map(|e| size(&e.path())).sum()).unwrap_or(0),
        Ok(m) => m.len(),
        Err(_) => 0,
    }
}

fn delete(p: &Path) -> u64 {
    let bytes = size(p);
    let ok = if p.is_dir() { std::fs::remove_dir_all(p).is_ok() } else { std::fs::remove_file(p).is_ok() };
    if ok { bytes } else { 0 }
}

/// Dos itens de um grupo (`(chave, último uso)`), os que saem: os sem uso desde `limit` e
/// os substituídos (fica a mais nova, as da mesma compilação que ela e uma alternativa
/// recente; no máximo `max`).
fn superseded<K: Clone>(mut group: Vec<(K, SystemTime)>, limit: SystemTime, now: SystemTime, max: usize) -> Vec<K> {
    group.sort_by(|a, b| b.1.cmp(&a.1));
    let Some(&(_, latest)) = group.first() else { return Vec::new() };
    let mut took_alternate = false;
    let mut kept = 0;
    let mut out = Vec::new();
    for (k, used) in group {
        let together = latest.duration_since(used).is_ok_and(|d| d <= SAME_BUILD);
        let recent = now.duration_since(used).map_or(true, |d| d <= ALTERNATE);
        let keep = used >= limit
            && kept < max
            && (together || (recent && !took_alternate && {
                took_alternate = true;
                true
            }));
        if keep {
            kept += 1;
        } else {
            out.push(k);
        }
    }
    out
}

/// A trava do cargo no perfil, se nenhum cargo estiver compilando nele. Um cargo compilando
/// segura a trava: apagar no meio deixaria uma unidade apontando para uma dependência que
/// sumiu (E0460). Com a trava na mão, o cargo que começar agora espera a limpeza acabar.
fn cargo_lock(profile: &Path) -> Option<std::fs::File> {
    let lock = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(profile.join(".cargo-lock")).ok()?;
    lock.try_lock().ok()?;
    Some(lock)
}

/// Apaga as unidades `stale` do perfil, de todas as pastas.
///
/// Uma unidade sai inteira ou fica: primeiro o que pode estar aberto (o `.exe` de um teste
/// rodando, a `.dll` de um proc-macro carregada pelo rust-analyzer, o `.pdb` no depurador), e
/// se algo não sai, o resto fica. Antes o resto saía, com a impressão digital: o cargo compilava
/// de novo e não conseguia gravar por cima do arquivo preso. A impressão digital vai por último:
/// se faltar uma saída com ela no lugar, o cargo vê que falta e compila de novo.
fn delete_units(profile: &Path, stale: &HashSet<String>) -> Cleanup {
    let mut r = Cleanup::default();
    if stale.is_empty() {
        return r;
    }
    let mut files: HashMap<String, Vec<PathBuf>> = HashMap::new();
    for folder in ["deps", "examples", "build"] {
        for e in std::fs::read_dir(profile.join(folder)).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if let Some((_, h)) = name_and_hash(&name).filter(|(_, h)| stale.contains(*h)) {
                files.entry(h.to_string()).or_default().push(e.path());
            }
        }
    }
    // O que pode estar aberto primeiro (`false` vem antes).
    let not_loadable = |p: &PathBuf| {
        let ext = p.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        !matches!(ext.as_str(), "exe" | "dll" | "so" | "dylib" | "pdb")
    };
    for e in std::fs::read_dir(profile.join(".fingerprint")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((_, hash)) = name_and_hash(&name).filter(|(_, h)| stale.contains(*h)) else { continue };
        let mut paths = files.remove(hash).unwrap_or_default();
        paths.sort_by_key(not_loadable);
        let mut whole = true;
        for p in paths {
            let bytes = size(&p);
            if remove(&p) {
                r.bytes += bytes;
            } else {
                whole = false;
                break;
            }
        }
        if whole {
            r.bytes += delete(&e.path());
            r.units += 1;
        }
    }
    r
}

fn remove(p: &Path) -> bool {
    if p.is_dir() { std::fs::remove_dir_all(p).is_ok() } else { std::fs::remove_file(p).is_ok() }
}

/// O resultado de um perfil: o que saiu e os hashes que havia nele.
struct ProfileCleanup {
    cleanup: Cleanup,
    present: HashSet<String>,
    deleted: HashSet<String>,
}

fn clean_profile(profile: &Path, limit: SystemTime, now: SystemTime, v: &Verdict) -> ProfileCleanup {
    // As unidades por alvo: as do índice já estão decididas; as outras, pela regra de dias e
    // de substituição.
    let mut targets: HashMap<String, Vec<(String, SystemTime)>> = HashMap::new();
    let mut present = HashSet::new();
    let mut stale = HashSet::new();
    let mut used_at = HashMap::new();
    let checks = check_units(profile);
    for e in std::fs::read_dir(profile.join(".fingerprint")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((package, hash)) = name_and_hash(&name) else { continue };
        present.insert(hash.to_string());
        let Some(used) = newest(&e.path()) else { continue };
        used_at.insert(hash.to_string(), (used, e.path()));
        if v.keep.contains(hash) {
            continue;
        }
        if v.known.contains(hash) {
            if now.duration_since(used).is_ok_and(|d| d > ORPHAN) {
                stale.insert(hash.to_string());
            }
            continue;
        }
        // O `cargo check` (o do editor, o rust-analyzer) e o build do mesmo alvo vivem juntos:
        // não se substituem (antes, um tirava o outro a cada limpeza, e tudo compilava de novo).
        let mut key = target_key(&e.path(), package);
        if checks.contains(hash) {
            key.push_str(" (check)");
        }
        targets.entry(key).or_default().push((hash.to_string(), used));
    }
    let mut r = ProfileCleanup { cleanup: Cleanup::default(), present, deleted: HashSet::new() };
    let Some(_lock) = cargo_lock(profile) else { return r };
    stale.extend(targets.into_values().flat_map(|g| superseded(g, limit, now, usize::MAX)));
    // O compilado na última hora fica: é o que um cargo de agora (com a trava solta entre um
    // e outro) acabou de fazer.
    stale.retain(|h| used_at.get(h).is_none_or(|(used, _)| now.duration_since(*used).is_ok_and(|d| d > IN_USE)));
    r.cleanup = delete_units(profile, &stale);
    // Só o que saiu mesmo (uma unidade com um arquivo preso fica inteira).
    r.deleted = stale.into_iter().filter(|h| used_at.get(h).is_none_or(|(_, fp)| !fp.exists())).collect();
    // O incremental: por crate, as pastas mais novas.
    let mut crates: HashMap<String, Vec<(PathBuf, SystemTime)>> = HashMap::new();
    for e in std::fs::read_dir(profile.join("incremental")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((krate, _)) = name.rsplit_once('-') else { continue };
        let Some(used) = newest(&e.path()) else { continue };
        crates.entry(krate.to_string()).or_default().push((e.path(), used));
    }
    for group in crates.into_values() {
        for folder in superseded(group, limit, now, INCREMENTAL_PER_CRATE) {
            if newest(&folder).is_some_and(|used| now.duration_since(used).is_ok_and(|d| d > IN_USE)) {
                r.cleanup.bytes += delete(&folder);
            }
        }
    }
    r
}

/// As unidades de `cargo check` do perfil: as que só têm `.rmeta` (e o `.d`) em `deps`. O alvo
/// e o nome da impressão digital são os mesmos do build (`lib-aylis_core`).
fn check_units(profile: &Path) -> HashSet<String> {
    let (mut meta, mut full) = (HashSet::new(), HashSet::new());
    for e in std::fs::read_dir(profile.join("deps")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let Some((_, hash)) = name_and_hash(&name) else { continue };
        match name.rsplit('.').next() {
            Some("rmeta") => meta.insert(hash.to_string()),
            Some("d") => false,
            _ => full.insert(hash.to_string()),
        };
    }
    meta.retain(|h| !full.contains(h));
    meta
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build_index::{ProjectEntry, UnitUse};

    /// A regra sem índice.
    fn plain(profile: &Path, limit: SystemTime, now: SystemTime) -> Cleanup {
        clean_profile(profile, limit, now, &Verdict::default()).cleanup
    }

    fn at(t: SystemTime) -> u64 {
        t.duration_since(UNIX_EPOCH).unwrap().as_secs()
    }

    #[test]
    fn the_index_separates_garbage_from_project_and_shared_units() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_index_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (a, b) = (target.join("projetos").join("a"), target.join("projetos").join("b"));
        for dir in [&a, &b] {
            std::fs::create_dir_all(dir).unwrap();
            std::fs::write(dir.join("Cargo.toml"), b"[package]").unwrap();
        }
        let (shared, own, old_own, dead_own, untracked) = ("00000000000000c1", "00000000000000a1", "00000000000000a0", "00000000000000b1", "00000000000000d1");
        unit(&profile, "aylis-core", shared, "lib-aylis_core", "aylis_core");
        unit(&profile, "app", own, "bin-app", "app");
        unit(&profile, "app", old_own, "bin-app", "app");
        unit(&profile, "outro", dead_own, "bin-outro", "outro");
        unit(&profile, "solto", untracked, "lib-solto", "solto");
        // Daqui a 2 dias (os arquivos no disco parecem sem uso há 2 dias).
        let later = SystemTime::now() + Duration::from_secs(2 * 24 * 3600);
        let hour = Duration::from_secs(3600);
        let use_ = |used: SystemTime, own: bool, target: &str| UnitUse { used: at(used), own, target: target.into() };
        let mut index = Index::default();
        let mut pa = ProjectEntry { built: at(later - hour), ..Default::default() };
        pa.units.insert(shared.into(), use_(later - hour, false, "debug/aylis-core/lib/aylis_core"));
        pa.units.insert(own.into(), use_(later - hour, true, "debug/app/bin/app"));
        // A compilação anterior do mesmo alvo (outra versão do Rust, por exemplo).
        pa.units.insert(old_own.into(), use_(later - 30 * hour, true, "debug/app/bin/app"));
        index.projects.insert(build_index::project_key(&a), pa);
        let mut pb = ProjectEntry { built: at(later - hour), ..Default::default() };
        pb.units.insert(shared.into(), use_(later - hour, false, "debug/aylis-core/lib/aylis_core"));
        pb.units.insert(dead_own.into(), use_(later - hour, true, "debug/outro/bin/outro"));
        index.projects.insert(build_index::project_key(&b), pb);
        index.save(&target).unwrap();
        // O projeto B foi apagado.
        std::fs::remove_file(b.join("Cargo.toml")).unwrap();

        let r = clean_with(&target, &Policy::default(), later);
        assert_eq!(r.units, 2, "a compilação substituída de A e o que era só de B");
        let exists = |h: &str| std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        assert!(!exists(old_own) && !exists(dead_own));
        assert!(exists(shared) && exists(own), "o que A usa fica");
        assert!(exists(untracked), "fora do índice, 2 dias ainda não são 7");
        let index = Index::load(&target);
        assert_eq!(index.projects.len(), 1, "o projeto apagado sai do índice");
        assert!(!index.projects[&build_index::project_key(&a)].units.contains_key(old_own));

        // A com prazo de 1 dia no .aylisproj: 2 dias depois, o dele sai e o compartilhado fica.
        std::fs::write(a.join("a.aylisproj"), br#"{ "output": { "cleanup_days": 1 } }"#).unwrap();
        let r = clean_with(&target, &Policy::default(), later + 2 * 24 * hour);
        assert_eq!(r.units, 1);
        assert!(!exists(own) && exists(shared));

        // Limpar o projeto: sai o que é só dele (aqui, nada mais) e ele sai do índice.
        clean_project(&target, &a);
        assert!(Index::load(&target).projects.is_empty());
        assert!(exists(shared), "o compartilhado não é do projeto");
        let _ = std::fs::remove_dir_all(&target);
    }

    #[test]
    fn unit_names() {
        let h = "0123456789abcdef";
        assert_eq!(name_and_hash(&format!("libaylis_core-{h}.rlib")), Some(("libaylis_core", h)));
        assert_eq!(name_and_hash(&format!("aylis-core-{h}")), Some(("aylis-core", h)));
        assert_eq!(name_and_hash(&format!("editores-{h}.pdb")), Some(("editores", h)));
        assert_eq!(name_and_hash("aylis-ide.exe"), None);
        assert_eq!(name_and_hash("aylis_ide-010btv3xgs82q"), None);
    }

    fn unit(profile: &Path, package: &str, hash: &str, kind: &str, crate_: &str) {
        let fp = profile.join(".fingerprint").join(format!("{package}-{hash}"));
        std::fs::create_dir_all(&fp).unwrap();
        std::fs::write(fp.join("invoked.timestamp"), b"").unwrap();
        std::fs::write(fp.join(kind), b"").unwrap();
        std::fs::write(fp.join(format!("{kind}.json")), b"").unwrap();
        std::fs::create_dir_all(profile.join("deps")).unwrap();
        std::fs::write(profile.join("deps").join(format!("lib{crate_}-{hash}.rlib")), vec![0u8; 100]).unwrap();
        std::fs::write(profile.join("deps").join(format!("{crate_}-{hash}.pdb")), vec![0u8; 100]).unwrap();
    }

    #[test]
    fn removes_stale_units_everywhere() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (a, b) = ("0000000000000001", "0000000000000002");
        unit(&profile, "meu-crate", a, "lib-meu_crate", "meu_crate");
        unit(&profile, "outro", b, "lib-outro", "outro");
        std::fs::create_dir_all(profile.join("incremental").join("meu_crate-abc123")).unwrap();
        std::fs::write(profile.join("app.exe"), b"x").unwrap();
        // "Agora" daqui a 10 dias: as duas parecem velhas para 7 dias...
        let later = SystemTime::now() + Duration::from_secs(10 * 24 * 3600);
        let r = plain(&profile, later - Duration::from_secs(7 * 24 * 3600), later);
        assert_eq!(r.units, 2);
        assert!(r.bytes >= 400);
        assert!(!profile.join("deps").join(format!("libmeu_crate-{a}.rlib")).exists(), "o nome com _ do deps também sai");
        assert!(!profile.join(".fingerprint").join(format!("outro-{b}")).exists());
        assert!(!profile.join("incremental").join("meu_crate-abc123").exists());
        assert!(profile.join("app.exe").exists(), "o executável final fica");
        // ...e hoje nada é apagado.
        unit(&profile, "outro", b, "lib-outro", "outro");
        let now = SystemTime::now();
        assert_eq!(plain(&profile, now - Duration::from_secs(3600), now).units, 0);
        assert_eq!(profiles(&target), vec![profile]);
        let _ = std::fs::remove_dir_all(&target);
    }

    #[test]
    fn nothing_is_deleted_while_cargo_is_building() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_lock_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        unit(&profile, "old", "0000000000000003", "lib-old", "old");
        // O cargo compilando: a trava do perfil está com ele.
        let cargo = std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(profile.join(".cargo-lock")).unwrap();
        cargo.lock().unwrap();
        let later = SystemTime::now() + Duration::from_secs(10 * 24 * 3600);
        assert_eq!(plain(&profile, later - Duration::from_secs(7 * 24 * 3600), later), Cleanup::default());
        assert!(profile.join("deps").join("libold-0000000000000003.rlib").exists());
        // Terminou: agora sai.
        drop(cargo);
        assert_eq!(plain(&profile, later - Duration::from_secs(7 * 24 * 3600), later).units, 1);
        let _ = std::fs::remove_dir_all(&target);
    }

    /// Com alguém lendo as unidades sem a trava (um `cargo test` nos testes ou nos doctests), a
    /// limpeza automática espera e nem marca a hora; só compilando, ela roda.
    #[test]
    fn the_automatic_cleanup_waits_while_tests_read_the_units() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_busy_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        std::fs::create_dir_all(target.join("debug")).unwrap();
        let (policy, now) = (Policy::default(), SystemTime::now());
        assert_eq!(automatic_with(&target, Busy::Reading, &policy, Some(50 * GB), now), None);
        assert!(!target.join(".aylis-cleanup").exists(), "ocupado: a hora não é marcada");
        assert!(automatic_with(&target, Busy::Building, &policy, Some(50 * GB), now).is_some());
        assert!(target.join(".aylis-cleanup").exists());
        // Este próprio teste roda sob o `cargo test` (que define `CARGO`) ou o `aylis-tool
        // test-all`: os dois leem as unidades sem a trava.
        if std::env::var_os("CARGO").is_some() {
            assert_eq!(rust_activity(), Busy::Reading);
        }
        let _ = std::fs::remove_dir_all(&target);
    }

    /// A marca da hora muda de data a cada limpeza: no Windows, regravar o arquivo vazio não
    /// mudava, e a limpeza rodava a cada chamada (a marca de `F:\aylis\target` era de 22/11).
    #[test]
    fn the_hour_mark_moves_forward() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_mark_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        std::fs::create_dir_all(target.join("debug")).unwrap();
        let now = SystemTime::now();
        let marker = target.join(".aylis-cleanup");
        std::fs::write(&marker, b"").unwrap();
        std::fs::File::options().write(true).open(&marker).unwrap().set_modified(now - Duration::from_secs(2 * 3600)).unwrap();
        let policy = Policy::default();
        assert!(automatic_with(&target, Busy::Idle, &policy, Some(50 * GB), now).is_some(), "a última foi há 2 horas");
        assert_eq!(automatic_with(&target, Busy::Idle, &policy, Some(50 * GB), now), None, "na mesma hora, não de novo");
        let _ = std::fs::remove_dir_all(&target);
    }

    /// A data `at` em todos os arquivos de uma unidade (a impressão digital e `deps`).
    fn touch_unit(profile: &Path, hash: &str, at: SystemTime) {
        let set = |p: &Path| std::fs::File::options().write(true).open(p).unwrap().set_modified(at).unwrap();
        for e in std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(hash)) {
            std::fs::read_dir(e.path()).unwrap().flatten().for_each(|f| set(&f.path()));
        }
        for e in std::fs::read_dir(profile.join("deps")).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(hash)) {
            set(&e.path());
        }
    }

    /// Uma pasta do incremental com um arquivo de data `at`.
    fn incremental(profile: &Path, name: &str, at: SystemTime) -> PathBuf {
        let dir = profile.join("incremental").join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("query-cache.bin"), vec![0u8; 100]).unwrap();
        std::fs::File::options().write(true).open(dir.join("query-cache.bin")).unwrap().set_modified(at).unwrap();
        dir
    }

    /// Com um cargo só compilando (o `cargo check` do editor, que quase sempre está rodando com a
    /// IDE aberta), as regras rodam: a versão antiga sai; o compilado na última hora fica, mesmo
    /// substituído.
    #[test]
    fn the_rules_run_while_an_editor_check_builds() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_building_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (old, x, y, z) = ("00000000000000b0", "00000000000000b1", "00000000000000b2", "00000000000000b3");
        for h in [old, x, y, z] {
            unit(&profile, "core", h, "lib-core", "core");
        }
        // No futuro (a data das pastas é a de agora): "agora" é daqui a 60 horas.
        let real = SystemTime::now();
        let now = real + Duration::from_secs(60 * 3600);
        let min = |m: u64| now - Duration::from_secs(m * 60);
        touch_unit(&profile, old, min(59 * 60));
        touch_unit(&profile, x, min(40));
        touch_unit(&profile, y, min(30));
        touch_unit(&profile, z, min(0));
        let r = automatic_with(&target, Busy::Building, &Policy::default(), Some(50 * GB), now).expect("roda com o cargo compilando");
        assert_eq!(r.units, 1, "{r:?}");
        let exists = |h: &str| profile.join(".fingerprint").join(format!("core-{h}")).exists();
        assert!(!exists(old), "a versão antiga sai");
        assert!(exists(x) && exists(y) && exists(z), "o compilado na última hora fica");
        let _ = std::fs::remove_dir_all(&target);
    }

    /// Faltando espaço com um `cargo test` nos testes (já sem a trava): saem o que o índice não
    /// quer mais e o incremental antigo; uma unidade em dia, mesmo velha, fica (o teste pode
    /// ligá-la). Só compilando, ela sai também.
    #[test]
    fn a_short_disk_never_takes_a_unit_a_running_test_can_read() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_readers_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let project = target.join("projetos").join("app");
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(project.join("Cargo.toml"), b"[package]").unwrap();
        let (loose, unwanted, wanted) = ("00000000000000d0", "00000000000000d1", "00000000000000d2");
        unit(&profile, "solto", loose, "lib-solto", "solto");
        unit(&profile, "k", unwanted, "lib-k", "k");
        unit(&profile, "k", wanted, "lib-k", "k");
        let real = SystemTime::now();
        let now = real + Duration::from_secs(6 * 3600);
        let hours_ago = |h: u64| now - Duration::from_secs(h * 3600);
        touch_unit(&profile, loose, hours_ago(5));
        touch_unit(&profile, unwanted, hours_ago(5));
        touch_unit(&profile, wanted, now);
        let old_incremental = incremental(&profile, "k-0aaa", hours_ago(5));
        let new_incremental = incremental(&profile, "k-0bbb", now);
        // O projeto passou para a `wanted` há dois dias (outra versão): a `unwanted` sobrou.
        let mut index = Index::default();
        let mut entry = ProjectEntry { built: at(now), ..Default::default() };
        entry.units.insert(unwanted.into(), UnitUse { used: at(hours_ago(50)), own: false, target: "debug/k/lib/k".into() });
        entry.units.insert(wanted.into(), UnitUse { used: at(now), own: false, target: "debug/k/lib/k".into() });
        index.projects.insert(build_index::project_key(&project), entry);
        index.save(&target).unwrap();
        let exists = |h: &str| std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        let policy = Policy { min_free_gb: 10, ..Policy::default() };

        let r = automatic_with(&target, Busy::Reading, &policy, Some(0), now).unwrap();
        assert!(r.low_space && r.units == 1, "{r:?}");
        assert!(!exists(unwanted) && !old_incremental.exists(), "o que o índice não quer e o incremental antigo saem");
        assert!(exists(loose), "a unidade fora do índice fica: o teste em andamento pode ligá-la");
        assert!(exists(wanted) && new_incremental.exists(), "o recente fica");

        // Só compilando: a usada há mais tempo sai também.
        automatic_with(&target, Busy::Building, &policy, Some(0), now).unwrap();
        assert!(!exists(loose) && exists(wanted));
        let _ = std::fs::remove_dir_all(&target);
    }

    /// O `cargo check` (só `.rmeta`) e o build do mesmo alvo não se substituem: o build de 30
    /// horas atrás fica ao lado do check de agora; a versão antiga do build sai.
    #[test]
    fn a_check_does_not_replace_the_build_of_the_same_target() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_check_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (old, build, check) = ("00000000000000e5", "00000000000000e6", "00000000000000e7");
        unit(&profile, "core", old, "lib-core", "core");
        unit(&profile, "core", build, "lib-core", "core");
        // O check: a impressão digital igual, e em `deps` só o `.rmeta` e o `.d`.
        let fp = profile.join(".fingerprint").join(format!("core-{check}"));
        std::fs::create_dir_all(&fp).unwrap();
        for f in ["invoked.timestamp", "lib-core", "lib-core.json"] {
            std::fs::write(fp.join(f), b"").unwrap();
        }
        std::fs::write(profile.join("deps").join(format!("libcore-{check}.rmeta")), vec![0u8; 100]).unwrap();
        std::fs::write(profile.join("deps").join(format!("core-{check}.d")), b"").unwrap();
        assert_eq!(check_units(&profile), HashSet::from([check.to_string()]));
        let real = SystemTime::now();
        let now = real + Duration::from_secs(60 * 3600);
        let hours_ago = |h: u64| now - Duration::from_secs(h * 3600);
        touch_unit(&profile, old, hours_ago(59));
        touch_unit(&profile, build, hours_ago(30));
        touch_unit(&profile, check, hours_ago(2));
        let r = plain(&profile, days_before(now, 7), now);
        assert_eq!(r.units, 1, "{r:?}");
        let exists = |h: &str| profile.join(".fingerprint").join(format!("core-{h}")).exists();
        assert!(!exists(old) && exists(build) && exists(check));
        let _ = std::fs::remove_dir_all(&target);
    }

    /// Uma unidade com um arquivo preso (a `.dll` de um proc-macro carregada pelo rust-analyzer,
    /// o `.exe` de um teste rodando) fica inteira: sem o resto, o cargo compilaria de novo e não
    /// conseguiria gravar por cima do arquivo preso.
    #[cfg(windows)]
    #[test]
    fn a_unit_with_a_file_in_use_stays_whole() {
        use std::os::windows::fs::OpenOptionsExt;
        let target = std::env::temp_dir().join(format!("aylis_cleanup_open_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let hash = "00000000000000f9";
        unit(&profile, "macros", hash, "lib-macros", "macros");
        let dll = profile.join("deps").join(format!("macros-{hash}.dll"));
        std::fs::write(&dll, vec![0u8; 100]).unwrap();
        // Aberta sem dividir com quem apaga, como uma biblioteca carregada.
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&dll).unwrap();
        let r = delete_units(&profile, &HashSet::from([hash.to_string()]));
        assert_eq!(r.units, 0, "{r:?}");
        assert!(profile.join(".fingerprint").join(format!("macros-{hash}")).exists());
        assert!(profile.join("deps").join(format!("libmacros-{hash}.rlib")).exists(), "o resto fica");
        drop(held);
        assert_eq!(delete_units(&profile, &HashSet::from([hash.to_string()])).units, 1);
        assert!(!dll.exists());
        let _ = std::fs::remove_dir_all(&target);
    }

    /// Quem lê as unidades sem a trava, pelo nome do processo e pela linha de comando.
    #[test]
    fn the_processes_that_read_units_are_recognized() {
        assert_eq!(process_kind("rustdoc.exe"), ProcessKind::Reader);
        assert_eq!(process_kind("aylis_core-0123456789abcdef.exe"), ProcessKind::Reader, "um executável de teste");
        assert_eq!(process_kind("rustc"), ProcessKind::Builder);
        assert_eq!(process_kind("CARGO.EXE"), ProcessKind::Cargo);
        assert_eq!(process_kind("aylis-tool.exe"), ProcessKind::AylisTool);
        assert_eq!(process_kind("rust-analyzer.exe"), ProcessKind::Other, "conta pelos cargo que chama");
        let args = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert!(reads_units(&args("cargo +1.99.0 test --workspace --no-run"), true));
        assert!(reads_units(&args("C:\\x\\cargo.exe --config a=b t -p core"), true));
        assert!(!reads_units(&args("cargo check --workspace --message-format=json"), true));
        assert!(!reads_units(&args("cargo run -- test"), true), "depois do --, é do programa");
        assert!(reads_units(&args("aylis-tool test-all --jobs 2"), false));
        assert!(!reads_units(&args("aylis-tool mcp"), false));
    }

    /// Com o disco abaixo do mínimo livre, a limpeza não espera a hora e apaga o usado há mais
    /// tempo até soltar o que falta (mesmo o que as regras de dias guardariam); o usado na
    /// última hora fica. Com espaço, ou com o mínimo em 0, nada além das regras.
    #[test]
    fn a_disk_short_of_space_loses_the_oldest_units_first() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_space_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let profile = target.join("debug");
        let (older, old, fresh) = ("00000000000000e0", "00000000000000e1", "00000000000000e2");
        unit(&profile, "velho", older, "lib-velho", "velho");
        unit(&profile, "medio", old, "lib-medio", "medio");
        unit(&profile, "novo", fresh, "lib-novo", "novo");
        // O uso de cada uma pelos arquivos da impressão digital, no futuro (a data da pasta é a
        // de agora e não muda no Windows): "agora" é daqui a 5 horas.
        let real = SystemTime::now();
        let used = |hash: &str, package: &str, hours: u64| {
            for e in std::fs::read_dir(profile.join(".fingerprint").join(format!("{package}-{hash}"))).unwrap().flatten() {
                std::fs::File::options().write(true).open(e.path()).unwrap().set_modified(real + Duration::from_secs(hours * 3600)).unwrap();
            }
        };
        used(older, "velho", 1);
        used(old, "medio", 2);
        used(fresh, "novo", 5);
        let now = real + Duration::from_secs(5 * 3600);
        let exists = |h: &str| std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        let policy = Policy { min_free_gb: 10, ..Policy::default() };

        // Com espaço: as regras de dias guardam tudo (é tudo recente).
        let r = automatic_with(&target, Busy::Idle, &policy, Some(50 * GB), now).unwrap();
        assert_eq!((r.units, r.low_space), (0, false));
        // Na mesma hora, com espaço, não roda de novo.
        assert_eq!(automatic_with(&target, Busy::Idle, &policy, Some(50 * GB), now), None);
        // Desligado (0): nem com o disco cheio.
        assert_eq!(automatic_with(&target, Busy::Idle, &Policy { min_free_gb: 0, ..policy }, Some(0), now), None);

        // Faltando 1 byte: sai só a mais antiga.
        let r = automatic_with(&target, Busy::Idle, &policy, Some(10 * GB - 1), now).unwrap();
        assert!(r.low_space && r.units == 1, "{r:?}");
        assert!(!exists(older) && exists(old) && exists(fresh));
        // Faltando muito: sai a outra antiga, e a em uso fica.
        let r = automatic_with(&target, Busy::Idle, &policy, Some(0), now).unwrap();
        assert_eq!(r.units, 1);
        assert!(!exists(old) && exists(fresh), "a usada na última hora fica");
        let _ = std::fs::remove_dir_all(&target);
    }

    /// As pastas `target-*` ao lado da compartilhada (o cargo com um `CARGO_TARGET_DIR`
    /// próprio): faltando espaço, saem inteiras antes de qualquer unidade da compartilhada, da
    /// usada há mais tempo para a mais nova, mesmo com outro cargo rodando na máquina; a usada
    /// na última hora fica. Sem faltar, só saem depois dos dias, e só com a máquina parada.
    #[test]
    fn sibling_target_folders_go_first_when_the_disk_is_short() {
        let base = std::env::temp_dir().join(format!("aylis_cleanup_siblings_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let target = base.join("target");
        unit(&target.join("debug"), "shared", "00000000000000f0", "lib-shared", "shared");
        unit(&base.join("target-rel").join("release"), "rel", "00000000000000f1", "lib-rel", "rel");
        unit(&base.join("target-pr").join("debug"), "pr", "00000000000000f2", "lib-pr", "pr");
        unit(&base.join("target-now").join("debug"), "now", "00000000000000f3", "lib-now", "now");
        // Sem perfil do cargo: não é pasta de compilação, nunca sai.
        std::fs::create_dir_all(base.join("target-notes")).unwrap();
        std::fs::write(base.join("target-notes").join("leia.txt"), b"x").unwrap();
        // O uso pelos arquivos de `deps` (no futuro: a data das pastas não muda no Windows).
        let real = SystemTime::now();
        let used = |sibling: &str, profile: &str, hours: u64| {
            for e in std::fs::read_dir(base.join(sibling).join(profile).join("deps")).unwrap().flatten() {
                std::fs::File::options().write(true).open(e.path()).unwrap().set_modified(real + Duration::from_secs(hours * 3600)).unwrap();
            }
        };
        used("target-pr", "debug", 2);
        used("target-now", "debug", 5);
        let now = real + Duration::from_secs(5 * 3600);
        let policy = Policy { min_free_gb: 10, ..Policy::default() };
        let gone = |name: &str| !base.join(name).exists();

        // Com espaço e um `cargo test` rodando os testes: nada.
        assert_eq!(automatic_with(&target, Busy::Reading, &policy, Some(50 * GB), now), None);
        // Faltando 1 byte, com outro cargo compilando: sai só a usada há mais tempo.
        let r = automatic_with(&target, Busy::Building, &policy, Some(10 * GB - 1), now).unwrap();
        assert!(r.low_space && r.units == 1 && r.bytes > 0, "{r:?}");
        assert!(gone("target-rel") && !gone("target-pr") && !gone("target-now"));
        // Faltando muito: a outra irmã velha, e depois as unidades velhas da compartilhada; a
        // irmã usada na última hora e a pasta que não é de compilação ficam.
        automatic_with(&target, Busy::Building, &policy, Some(0), now).unwrap();
        assert!(gone("target-pr") && !gone("target-now") && !gone("target-notes"));
        assert!(!target.join("debug").join("deps").join("libshared-00000000000000f0.rlib").exists(), "depois das irmãs, a compartilhada");

        // Sem faltar espaço: a irmã sai depois dos dias (aqui, 8 dias depois).
        assert_eq!(clean_siblings(&target, days_before(now, 7), u64::MAX, now).units, 0, "ainda não");
        let later = now + Duration::from_secs(8 * 24 * 3600);
        assert_eq!(clean_siblings(&target, days_before(later, 7), u64::MAX, later).units, 1);
        assert!(gone("target-now") && !gone("target-notes"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Numa pasta irmã, a compilação substituída sai como na compartilhada, sem esperar faltar
    /// espaço; a irmã usada na última hora fica inteira.
    #[test]
    fn sibling_target_folders_lose_their_superseded_units() {
        let base = std::env::temp_dir().join(format!("aylis_cleanup_sibling_units_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let target = base.join("target");
        std::fs::create_dir_all(target.join("debug")).unwrap();
        let (old_profile, busy_profile) = (base.join("target-rel").join("debug"), base.join("target-now").join("debug"));
        let (old, new) = ("00000000000000a8", "00000000000000a9");
        for profile in [&old_profile, &busy_profile] {
            unit(profile, "core", old, "lib-core", "core");
            unit(profile, "core", new, "lib-core", "core");
        }
        // A nova compilada 50 horas depois da velha (outra versão): a velha foi substituída.
        let real = SystemTime::now();
        let touch = |dir: PathBuf, hours: u64| {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                std::fs::File::options().write(true).open(e.path()).unwrap().set_modified(real + Duration::from_secs(hours * 3600)).unwrap();
            }
        };
        touch(old_profile.join(".fingerprint").join(format!("core-{new}")), 50);
        touch(old_profile.join("deps"), 50);
        touch(busy_profile.join(".fingerprint").join(format!("core-{new}")), 52);
        touch(busy_profile.join("deps"), 52);
        let now = real + Duration::from_secs(52 * 3600);
        let r = automatic_with(&target, Busy::Idle, &Policy::default(), Some(50 * GB), now).unwrap();
        assert_eq!(r.units, 1, "{r:?}");
        let has = |profile: &Path, h: &str| profile.join(".fingerprint").join(format!("core-{h}")).exists();
        assert!(!has(&old_profile, old) && has(&old_profile, new));
        assert!(has(&busy_profile, old) && has(&busy_profile, new), "a irmã em uso fica como está");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// A compilação com cobertura (`<target>/aylis-coverage`, com o índice dela): fica enquanto
    /// o projeto a usou nos últimos 7 dias, sai depois, e o "Limpar a compilação deste projeto"
    /// tira a dele; as regras da compartilhada não a veem como perfil dela.
    #[test]
    fn the_coverage_build_leaves_after_seven_days_without_use() {
        let target = std::env::temp_dir().join(format!("aylis_cleanup_coverage_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&target);
        let coverage = coverage_dir(&target);
        let profile = coverage.join("debug");
        let app = target.join("projetos").join("app");
        std::fs::create_dir_all(&app).unwrap();
        std::fs::write(app.join("Cargo.toml"), b"[package]").unwrap();
        unit(&target.join("debug"), "core", "00000000000000c0", "lib-core", "core");
        let (own, shared) = ("00000000000000c8", "00000000000000c9");
        let index_with_units = || {
            unit(&profile, "app", own, "bin-app", "app");
            unit(&profile, "aylis-core", shared, "lib-aylis_core", "aylis_core");
            let mut index = Index::default();
            let used = at(SystemTime::now());
            let mut entry = ProjectEntry { built: used, ..Default::default() };
            entry.units.insert(own.into(), UnitUse { used, own: true, target: "debug/app/bin/app".into() });
            entry.units.insert(shared.into(), UnitUse { used, own: false, target: "debug/aylis-core/lib/aylis_core".into() });
            index.projects.insert(build_index::project_key(&app), entry);
            index.save(&coverage).unwrap();
        };
        index_with_units();
        let exists = |h: &str| std::fs::read_dir(profile.join(".fingerprint")).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(h));
        assert_eq!(profiles(&target), vec![target.join("debug")], "a cobertura não é perfil da compartilhada");
        assert!(coverage_size(&target).is_some_and(|b| b >= 400));
        assert_eq!(coverage_size(&target.join("nao-existe")), None);

        let day = Duration::from_secs(24 * 3600);
        let now = SystemTime::now();
        assert_eq!(clean_coverage(&target, &Policy::default(), now + 6 * day).units, 0, "usada há 6 dias: fica");
        assert!(exists(own) && exists(shared));
        assert_eq!(clean_coverage(&target, &Policy::default(), now + 8 * day).units, 2, "8 dias sem uso: sai");
        assert!(!exists(own) && !exists(shared));
        assert!(Index::load(&coverage).projects.is_empty(), "e o projeto sai do índice dela");

        // O "Limpar a compilação deste projeto" também limpa a cobertura dele (o compartilhado
        // fica, como na pasta de sempre).
        index_with_units();
        clean_project(&target, &app);
        assert!(!exists(own) && exists(shared));
        assert!(Index::load(&coverage).projects.is_empty());
        let _ = std::fs::remove_dir_all(&target);
    }

    /// O espaço livre do disco da pasta (o da pasta temporária existe em qualquer máquina).
    #[test]
    fn the_free_space_of_a_folder_is_found() {
        let free = free_space(&std::env::temp_dir());
        assert!(free.is_some_and(|f| f > 0), "{free:?}");
    }

    #[test]
    fn a_newer_build_of_the_same_target_replaces_the_old_one() {
        let t = |h: u64| SystemTime::now() - Duration::from_secs(h * 3600);
        let limit = t(7 * 24);
        // Mais nova, uma da mesma compilação, uma alternativa de ontem e duas antigas.
        let group = vec![("latest", t(0)), ("same_build", t(0) - Duration::from_secs(60)), ("alternate", t(5)), ("old", t(30)), ("other", t(6))];
        let mut removed = superseded(group, limit, SystemTime::now(), usize::MAX);
        removed.sort();
        assert_eq!(removed, ["old", "other"]);
        // Testes diferentes do mesmo pacote são alvos diferentes: não se substituem.
        let dir = std::env::temp_dir().join(format!("aylis_cleanup_target_{}", std::process::id()));
        let (x, y) = (dir.join("x"), dir.join("y"));
        for (p, kind) in [(&x, "test-integration-test-fps"), (&y, "test-integration-test-valores")] {
            std::fs::create_dir_all(p).unwrap();
            std::fs::write(p.join(kind), b"").unwrap();
            std::fs::write(p.join(format!("dep-{kind}")), b"").unwrap();
            std::fs::write(p.join("invoked.timestamp"), b"").unwrap();
        }
        assert_eq!(target_key(&x, "aylis-core"), "aylis-core/test-integration-test-fps");
        assert_ne!(target_key(&x, "aylis-core"), target_key(&y, "aylis-core"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
