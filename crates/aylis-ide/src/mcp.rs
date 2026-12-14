//! A IDE como servidor MCP (Model Context Protocol): agentes de IA (Claude Code e outros)
//! abrem forms, leem e mudam componentes, salvam, geram o código, executam o projeto e
//! comandam o app em execução, pelas mesmas ações da IDE.
//!
//! Transporte "streamable HTTP" do MCP, só em `127.0.0.1` (com a checagem de `Origin`
//! contra DNS rebinding): `POST /mcp` com JSON-RPC, resposta em `application/json`. Todo
//! pedido precisa do token (`Authorization: Bearer ...`, em `%LOCALAPPDATA%\aylis\mcp.json`):
//! sem ele, um programa qualquer da máquina executaria código pela IDE. Os clientes conectam
//! pela ponte, que lê o token sozinha (Ferramentas → Opções da IDE → MCP configura):
//!
//! ```text
//! claude mcp add --scope user aylis -- <pasta da IDE>/aylis-tool mcp
//! ```
//!
//! As conexões chegam numa thread própria; cada chamada é feita na thread da interface
//! (o estado da IDE não é `Send`) e a resposta volta por um canal.
use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use aylis_core::{ComponentId, Poster, Ui};
use aylis_remote::mcp::http::{self, rpc_error as error};
use serde_json::{Value, json};

use crate::app::Ids;
use crate::state::Shared;

pub use aylis_remote::mcp::http::{Request, read_request};

/// A porta padrão.
pub const DEFAULT_PORT: u16 = aylis_tools::mcp::DEFAULT_PORT;
/// A versão do protocolo que a IDE fala.
const PROTOCOL: &str = aylis_remote::mcp::PROTOCOL;

thread_local! {
    /// O estado da IDE, na thread da interface (onde as chamadas rodam).
    static CONTEXT: RefCell<Option<(Shared, Ids)>> = const { RefCell::new(None) };
}

/// Guarda o estado da IDE para as chamadas (na thread da interface, ao montar a IDE).
pub fn install(state: &Shared, ids: &Ids) {
    CONTEXT.with(|c| *c.borrow_mut() = Some((state.clone(), *ids)));
}

/// O servidor ligado; parar (ou soltar) fecha o socket. O transporte é o mesmo do
/// componente `McpServer` dos apps ([`aylis_remote::mcp::http`]).
pub type McpServer = http::HttpServer;

/// Liga o servidor em `127.0.0.1:port` (0: uma porta livre); só atende quem traz `token`.
pub fn start(poster: Poster, port: u16, token: String) -> Result<McpServer, String> {
    http::start(port, token, "aylis-ide-mcp", Arc::new(move |message| handle_message(message, &poster)))
}

/// Por quanto tempo depois da última chamada de ferramenta um cliente MCP conta como trabalhando
/// nesta IDE: os fontes que abrem nesse prazo travam para o teclado (`codewindow::agent_working`).
pub const CLIENT_ACTIVE_WINDOW: Duration = Duration::from_secs(5 * 60);

/// A hora da última chamada de ferramenta (`tools/call`) de um cliente. Chega na thread das
/// conexões e é lida na da interface. `std::time::Instant` só é lido quando há uma hora gravada,
/// e só o servidor (que não existe na IDE lite) grava.
static LAST_CLIENT_REQUEST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// Anota que um cliente acabou de chamar uma ferramenta (também os testes).
pub fn note_client_request() {
    if let Ok(mut last) = LAST_CLIENT_REQUEST.lock() {
        *last = Some(std::time::Instant::now());
    }
}

/// Esquece o último pedido (os testes).
pub fn forget_client_request() {
    if let Ok(mut last) = LAST_CLIENT_REQUEST.lock() {
        *last = None;
    }
}

/// Um cliente chamou uma ferramenta há menos de [`CLIENT_ACTIVE_WINDOW`].
pub fn client_active() -> bool {
    LAST_CLIENT_REQUEST.lock().ok().and_then(|last| *last).is_some_and(|t| t.elapsed() < CLIENT_ACTIVE_WINDOW)
}

/// Responde uma mensagem JSON-RPC (`None` para notificações).
fn handle_message(message: Value, poster: &Poster) -> Option<Value> {
    let id = message.get("id").cloned();
    let method = message.get("method").and_then(Value::as_str).unwrap_or_default().to_string();
    let params = message.get("params").cloned().unwrap_or(Value::Null);
    let id = id?; // notificação (`notifications/initialized`...)
    let result = match method.as_str() {
        "initialize" => Ok(json!({
            "protocolVersion": params.get("protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "aylis-ide", "version": env!("CARGO_PKG_VERSION") },
            "instructions": aylis_tools::mcp::INSTRUCTIONS
        })),
        "ping" => Ok(json!({})),
        // A ponte avisa quem está ligado a esta IDE (a marca da sessão, o cliente e o título que o
        // agente deu à conversa) e quando sai (`connected` falso): aparece na barra da janela, e
        // o registro das IDEs diz às outras sessões que esta está ocupada.
        "aylis/session" => {
            let connected = params.get("connected").and_then(Value::as_bool).unwrap_or(true);
            let session = params.get("session").and_then(Value::as_str).unwrap_or_default().to_string();
            let client = params.get("client").and_then(Value::as_str).unwrap_or("Agente").to_string();
            let title = params.get("title").and_then(Value::as_str).unwrap_or_default().trim().to_string();
            on_ui(poster, move |_, state, _| {
                crate::instance::set_session(&session, connected);
                let mut st = state.borrow_mut();
                match st.agents.iter_mut().find(|a| a.0 == session) {
                    Some(a) if connected => *a = (session, client, title),
                    Some(_) => st.agents.retain(|a| a.0 != session),
                    None if connected => st.agents.push((session, client, title)),
                    None => {}
                }
            })
            .map(|_| json!({}))
            .map_err(|e| error(id.clone(), -32000, &e))
        }
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            // Só a chamada de ferramenta conta como agente trabalhando: o `initialize`, o
            // `tools/list` e o `aylis/session` chegam de toda sessão do cliente que abre, mesmo
            // sem usar a IDE.
            note_client_request();
            let name = params.get("name").and_then(Value::as_str).unwrap_or_default().to_string();
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            Ok(call_tool(&name, args, poster))
        }
        _ => Err(error(id.clone(), -32601, &format!("método desconhecido: {method}"))),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => e,
    })
}

/// As ferramentas que a IDE oferece (a lista está no `aylis-tools`, que a ponte também usa).
pub fn tools() -> Vec<Value> {
    aylis_tools::mcp::ide_tools()
}

fn text_result(text: impl Into<String>, is_error: bool) -> Value {
    json!({ "content": [{ "type": "text", "text": text.into() }], "isError": is_error })
}

/// Põe `f` na fila da thread da interface (e refaz a IDE depois).
fn post_ui(poster: &Poster, f: impl FnOnce(&mut Ui, &Shared, &Ids) + Send + 'static) {
    poster.post(move |ui| {
        let ctx = CONTEXT.with(|c| c.borrow().clone());
        if let Some((state, ids)) = ctx {
            f(ui, &state, &ids);
            crate::app::refresh(ui, &state, &ids);
        }
    });
}

/// Roda `f` na thread da interface e espera a resposta (até o prazo de uma chamada).
pub(crate) fn on_ui<R: Send + 'static>(poster: &Poster, f: impl FnOnce(&mut Ui, &Shared, &Ids) -> R + Send + 'static) -> Result<R, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    post_ui(poster, move |ui, state, ids| {
        let _ = tx.send(f(ui, state, ids));
    });
    rx.recv_timeout(crate::mcp_tasks::DEADLINE)
        .map_err(|_| format!("a IDE não respondeu em {} s (ocupada; o pedido pode ainda ser feito): veja status", crate::mcp_tasks::DEADLINE.as_secs()))
}

/// A árvore do `list_components`: uma linha por componente, `nome Classe`, recuada dois espaços
/// por nível (o recuo diz o pai). Um objeto por componente custava três vezes mais, e o pai pelo
/// nome saía vazio debaixo de um componente sem nome (o mesmo vazio do form).
pub fn component_tree(ui: &Ui, tree: &[(ComponentId, usize)]) -> String {
    let mut out = String::new();
    for &(id, depth) in tree {
        let name = ui.name(id).filter(|n| !n.is_empty()).unwrap_or("(sem nome)");
        out.push_str(&"  ".repeat(depth));
        out.push_str(name);
        out.push(' ');
        out.push_str(ui.class_name(id).unwrap_or_default());
        out.push('\n');
    }
    out
}

/// O resultado do MCP de uma ferramenta. O JSON vai compacto: indentado, gastava ~40% a mais de
/// tokens só em espaço (medido em 15/11: o `get_layout` do IBGE, 36 mil caracteres → 15 mil).
fn tool_value(result: Result<Value, String>) -> Value {
    match result {
        Ok(v) => text_result(if let Value::String(s) = &v { s.clone() } else { serde_json::to_string(&v).unwrap_or_default() }, false),
        Err(e) => text_result(e, true),
    }
}

/// `app_command`: o comando vai ao app escolhido (`app`: o pid ou o projeto; sem ele, o último
/// que conectou), por esta thread (o app responde por outra: a chamada não prende a interface).
/// `{"cmd": "apps"}` a IDE responde: os conectados.
fn app_command(args: &Value, poster: &Poster) -> Value {
    // O manual dos comandos, sob demanda (fora da descrição, que vai em toda conversa); vale
    // também sem app conectado, para o agente preparar o que vai mandar.
    if args.get("command").is_some_and(|c| c["cmd"] == "help") {
        return text_result(aylis_tools::mcp::APP_COMMAND_HELP, false);
    }
    let link = on_ui(poster, |_, state, _| state.borrow().dev.clone().filter(|d| d.connected()));
    let Ok(Some(dev)) = link else {
        return text_result("nenhum app em execução conectado (use run e espere abrir; o app precisa ter sido compilado pela IDE, com a feature `dev`)", true);
    };
    let command = args.get("command").cloned().unwrap_or(Value::Null);
    if command["cmd"] == "apps" {
        return text_result(serde_json::to_string(&json!({ "apps": dev.apps_json() })).unwrap_or_default(), false);
    }
    let snapshot = command["cmd"] == "snapshot";
    app_reply(dev.call_app(args.get("app"), command), snapshot)
}

/// A resposta do app como resultado do MCP. A captura vai como imagem: o agente vê a tela do app
/// (relatório do RTSPlayer, 10/11: só havia a árvore, que num app médio passa de 130 mil
/// caracteres; M21 do Tabernáculo: vinha em base64 dentro do texto).
fn app_reply(result: Result<Value, String>, snapshot: bool) -> Value {
    match result {
        Ok(Value::String(png)) if snapshot => json!({ "content": [{ "type": "image", "data": png, "mimeType": "image/png" }], "isError": false }),
        Ok(v) => text_result(serde_json::to_string(&v).unwrap_or_default(), false),
        Err(e) => text_result(e, true),
    }
}

fn call_tool(name: &str, args: Value, poster: &Poster) -> Value {
    if name == "app_command" {
        return app_command(&args, poster);
    }
    // O fim de uma chamada que passou do prazo (M12 do Tabernáculo): responde desta thread, sem
    // esperar a interface (que pode ainda estar nela).
    if name == "task_status" {
        let wait = Duration::from_secs(args.get("max_wait").and_then(Value::as_u64).unwrap_or(30).clamp(0, MAX_WAIT));
        return crate::mcp_tasks::status(args.get("task").and_then(Value::as_u64), wait);
    }
    // O publicar espera como o compilar (antes só começava, e o resultado não voltava).
    if matches!(name, "build" | "publish") && args.get("wait").and_then(Value::as_bool).unwrap_or(true) {
        return build_and_wait(name, args, poster);
    }
    // A foto de um form do projeto (M19 do Tabernáculo), e os testes, que esperam aqui como o
    // `build` (a interface segue respondendo).
    if name == "screenshot" {
        return screenshot(&args, poster);
    }
    if name == "test" {
        return run_tests(args, poster);
    }
    // O ciclo "mudar, conferir, testar, medir" (2b): medir o app, a gravação de uso e a cobertura
    // de handlers, nesta thread (o app responde por outra; o disco não prende a interface).
    if name == "profile" {
        return tool_value(crate::mcp_insight::profile(&args, poster));
    }
    if name == "recording" {
        return tool_value(crate::mcp_insight::recording(&args, poster));
    }
    if name == "coverage" {
        return tool_value(crate::mcp_insight::coverage(&args, poster));
    }
    if name == "build_wait" {
        return build_wait(&args, poster);
    }
    // A imagem do form no designer (e a comparação com uma referência): vão como imagem do MCP,
    // que o agente vê (relatório do InsightDB, 11/11: não havia captura do designer nem como
    // comparar com a tela de antes).
    if name == "designer_snapshot" {
        return match on_ui(poster, |_, state, _| on_agent_form(state, || designer_png(state))) {
            Ok(Ok(png)) => image_result("o form aberto no designer", &png),
            Ok(Err(e)) | Err(e) => text_result(e, true),
        };
    }
    if name == "compare_image" {
        return compare_image(&args, poster);
    }
    // Executar: espera a compilação e devolve os erros dela (a resposta saía na hora com
    // "Executando…", e a compilação que falhava depois não era avisada; relatório do
    // RTSPlayer, 10/11).
    if matches!(name, "run" | "run_without_debug" | "debug") {
        let tool = name.to_string();
        let wait = args_wait(&args);
        let first = on_ui(poster, move |ui, state, ids| {
            let result = run_tool(ui, state, ids, &tool, &args);
            (state.borrow().job.is_some(), result)
        });
        return match first {
            Ok((true, Ok(_))) => after_run(&wait, poster),
            Ok((_, Ok(v))) => text_result(if let Value::String(s) = &v { s.clone() } else { v.to_string() }, false),
            Ok((_, Err(e))) | Err(e) => text_result(e, true),
        };
    }
    // Parar: manda parar e espera o app (e a depuração) terminar, até 15 s. Antes respondia
    // "parando" na hora, e um `run` logo depois era derrubado pela parada do anterior (o
    // relatório do player de música, 21/11).
    if name == "stop" {
        if let Err(e) = on_ui(poster, |ui, state, ids| run_tool(ui, state, ids, "stop", &Value::Null)).and_then(|r| r) {
            return text_result(e, true);
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(15);
        loop {
            match peek(poster, |state| state.borrow().job.is_none() && !state.borrow().debugger.active()) {
                Ok(true) => return text_result("parado", false),
                Ok(false) if std::time::Instant::now() < deadline => std::thread::sleep(Duration::from_millis(200)),
                Ok(false) => return text_result("ainda parando depois de 15 s (status diz quando terminar)", true),
                Err(e) => return text_result(e, true),
            }
        }
    }
    // Passado o prazo, "em andamento" com o número da tarefa, e a chamada continua: o
    // `task_status` traz o fim (M12 do Tabernáculo: respondia "a IDE não respondeu", e quem
    // chamou não sabia se a ação tinha acontecido).
    let tool = name.to_string();
    let (tx, rx) = std::sync::mpsc::channel();
    post_ui(poster, move |ui, state, ids| {
        let _ = tx.send(tool_value(run_tool(ui, state, ids, &tool, &args)));
    });
    crate::mcp_tasks::wait_or_defer(rx, name, crate::mcp_tasks::DEADLINE)
}

/// Uma consulta na thread da interface sem refazer a IDE (o `on_ui` refaz a cada chamada).
fn peek<R: Send + 'static>(poster: &Poster, f: impl FnOnce(&Shared) -> R + Send + 'static) -> Result<R, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    poster.post(move |_| {
        if let Some((state, _)) = CONTEXT.with(|c| c.borrow().clone()) {
            let _ = tx.send(f(&state));
        }
    });
    rx.recv_timeout(Duration::from_secs(60)).map_err(|_| "a IDE não respondeu".to_string())
}

/// `build`: começa a compilação e espera ela terminar, nesta thread (a da conexão, não a da
/// interface: a IDE segue respondendo). A resposta diz se compilou, com os erros e as últimas
/// linhas (pedido do autor em 08/11: "a sessão tem que ficar aguardando o Aylis compilar e o Aylis
/// deve avisar quando terminar"). Até `max_wait` (45 s por padrão; depois, `build_wait`);
/// `wait: false` só começa, como antes.
fn build_and_wait(tool: &str, args: Value, poster: &Poster) -> Value {
    let wait = args_wait(&args);
    let tool = tool.to_string();
    let started = on_ui(poster, move |ui, state, ids| {
        // Um trabalho já em andamento (o app executando, outra compilação): recusa, em vez de
        // esperar por ele como se fosse esta compilação (conferência de 08/11).
        if let Some(title) = state.borrow().job.as_ref().map(|j| j.title.clone()) {
            return (false, Err(format!("já há um trabalho em andamento ({title}): pare com o `stop` antes de compilar")));
        }
        let status = run_tool(ui, state, ids, &tool, &args);
        (state.borrow().job.is_some(), status)
    });
    let status = match started {
        Ok((true, _)) => None,
        Ok((false, Ok(status))) => Some(match status {
            Value::String(s) => s,
            other => other.to_string(),
        }),
        Ok((false, Err(e))) | Err(e) => Some(e),
    };
    if let Some(status) = status {
        // Não começou (sem projeto, outra linguagem, um trabalho em andamento...): a situação diz.
        return text_result(status, true);
    }
    match wait_job(poster, wait, false) {
        Ok(Phase::Done) => job_summary(poster),
        Ok(_) => still_compiling(wait),
        Err(e) => text_result(e, true),
    }
}

/// Uma resposta com texto e uma imagem PNG.
fn image_result(text: &str, png: &[u8]) -> Value {
    json!({ "content": [{ "type": "text", "text": text }, { "type": "image", "data": base64(png), "mimeType": "image/png" }], "isError": false })
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= chunk.len() { ABC[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

fn unbase64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=').collect();
    let mut out = Vec::with_capacity(clean.len() * 3 / 4);
    for chunk in clean.chunks(4) {
        let n = chunk.iter().enumerate().try_fold(0u32, |n, (i, &c)| Some(n | value(c)? << (18 - 6 * i)))?;
        for i in 0..chunk.len().saturating_sub(1) {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

/// O form aberto no designer, em PNG, do tamanho dele.
fn designer_png(state: &Shared) -> Result<Vec<u8>, String> {
    crate::mcp_project::form_png(state, "", "").map(|(_, png)| png)
}

/// `screenshot`: a foto de um form do projeto como o designer mostra (`form`, sem abrir aba;
/// vazio: o aberto), ou, com `source: "app"`, a janela do app em execução. A foto do designer
/// sai na IDE aberta; a de um app sem janela fica com o modo sem plataforma (B04).
fn screenshot(args: &Value, poster: &Poster) -> Value {
    let form = arg(args, "form").to_string();
    if arg(args, "source") == "app" {
        let link = on_ui(poster, |_, state, _| state.borrow().dev.clone().filter(|d| d.connected()));
        let command = if form.is_empty() { json!({ "cmd": "snapshot" }) } else { json!({ "cmd": "snapshot", "form": form }) };
        return match link {
            Ok(Some(dev)) => match dev.call(command) {
                Ok(Value::String(png)) => json!({ "content": [{ "type": "text", "text": "a janela do app em execução" }, { "type": "image", "data": png, "mimeType": "image/png" }], "isError": false }),
                Ok(_) => text_result("a captura do app veio vazia", true),
                Err(e) => text_result(e, true),
            },
            _ => text_result("nenhum app em execução conectado (use run e espere abrir)", true),
        };
    }
    let variant = arg(args, "variant").to_string();
    match on_ui(poster, move |_, state, _| on_agent_form(state, || crate::mcp_project::form_png(state, &form, &variant))) {
        Ok(Ok((title, png))) => image_result(&format!("o form {title} no designer"), &png),
        Ok(Err(e)) | Err(e) => text_result(e, true),
    }
}

/// `test`: os testes do projeto (`aylis_tools::project_tests`), esperando até `max_wait` s nesta
/// thread; ainda rodando, a próxima chamada espera a mesma rodada. No modo restrito, não roda.
fn run_tests(args: Value, poster: &Poster) -> Value {
    let wait = args_wait(&args);
    let prepared = on_ui(poster, move |ui, state, ids| run_tool(ui, state, ids, "test", &args).map(|_| state.borrow().project.clone()));
    let project = match prepared {
        Ok(Ok(Some(project))) => project,
        Ok(Ok(None)) => return text_result("abra um projeto antes (open_project)", true),
        Ok(Err(e)) | Err(e) => return text_result(e, true),
    };
    if let Some(other) = crate::mcp_project::running_project().filter(|p| !aylis_tools::instances::same_path(p, &project.path)) {
        return text_result(format!("os testes de outro projeto ainda estão rodando ({}): chame test de novo depois", other.display()), true);
    }
    match crate::mcp_project::wait_tests(project, wait) {
        Some(Ok(report)) => text_result(serde_json::to_string(&crate::mcp_project::report_json(&report)).unwrap_or_default(), !report.success),
        Some(Err(e)) => text_result(e, true),
        None => text_result(format!("{{\"running\": true, \"note\": \"os testes ainda estão rodando depois de {wait} s: chame test de novo para esperar o resultado (não começa outra rodada)\"}}"), false),
    }
}

/// `compare_image`: compara o designer (ou, com `source: "app"`, a tela do app em execução) com
/// uma imagem de referência (`reference`, um PNG: a tela antiga, um protótipo). Devolve quanto
/// difere e a imagem das diferenças (em vermelho sobre a tela atual, apagada).
fn compare_image(args: &Value, poster: &Poster) -> Value {
    let reference = arg(args, "reference").to_string();
    let current = if arg(args, "source") == "app" {
        let link = on_ui(poster, |_, state, _| state.borrow().dev.clone().filter(|d| d.connected()));
        match link {
            Ok(Some(dev)) => match dev.call(json!({ "cmd": "snapshot", "form": args.get("form").cloned().unwrap_or(Value::Null) })) {
                Ok(Value::String(b64)) => unbase64(&b64).ok_or("a captura do app veio inválida".to_string()),
                Ok(_) => Err("a captura do app veio vazia".into()),
                Err(e) => Err(e),
            },
            _ => Err("nenhum app em execução conectado (use run e espere abrir)".into()),
        }
    } else {
        on_ui(poster, |_, state, _| designer_png(state)).and_then(|r| r)
    };
    let result = current.and_then(|png| {
        let a = image::load_from_memory(&std::fs::read(&reference).map_err(|e| format!("não consegui ler {reference}: {e}"))?).map_err(|e| format!("{reference}: {e}"))?.to_rgba8();
        let b = image::load_from_memory(&png).map_err(|e| e.to_string())?.to_rgba8();
        let (w, h) = (a.width().min(b.width()), a.height().min(b.height()));
        let mut diff = image::RgbaImage::new(b.width(), b.height());
        let mut different = 0u64;
        for (x, y, p) in b.enumerate_pixels() {
            let gray = ((p[0] as u32 + p[1] as u32 + p[2] as u32) / 3 / 2 + 128) as u8;
            let changed = x >= w || y >= h || {
                let q = a.get_pixel(x, y);
                (0..3).any(|i| (p[i] as i32 - q[i] as i32).abs() > 24)
            };
            if changed {
                different += 1;
                diff.put_pixel(x, y, image::Rgba([230, 30, 30, 255]));
            } else {
                diff.put_pixel(x, y, image::Rgba([gray, gray, gray, 255]));
            }
        }
        let total = (b.width() as u64 * b.height() as u64).max(1);
        let mut out = Vec::new();
        image::DynamicImage::ImageRgba8(diff).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).map_err(|e| e.to_string())?;
        let text = json!({
            "different_percent": (different as f64 * 10000.0 / total as f64).round() / 100.0,
            "reference_size": [a.width(), a.height()],
            "current_size": [b.width(), b.height()],
            "note": "a imagem mostra em vermelho onde a tela atual difere da referência (tamanhos diferentes: o que sobra conta como diferente)"
        });
        Ok((text.to_string(), out))
    });
    match result {
        Ok((text, png)) => image_result(&text, &png),
        Err(e) => text_result(e, true),
    }
}

/// Quanto uma chamada espera (`max_wait`, em segundos): 45 por padrão, dentro do prazo de um
/// cliente MCP (a primeira compilação de um projeto passa disso, e o cliente desistia da chamada
/// sem resposta; relatório do RTSPlayer, 10/11). O resto se espera com `build_wait`.
fn args_wait(args: &Value) -> u64 {
    args.get("max_wait").and_then(Value::as_u64).unwrap_or(45).clamp(1, MAX_WAIT)
}

/// O máximo de `max_wait`: passando do prazo do cliente (~60 s), o cliente desiste e a resposta
/// se perde (`run_without_debug` e `publish` com 120 a 200 s; relatório do RTSPlayer de 13/11,
/// item 9). Esperar mais é chamar `build_wait` ou `task_status` de novo.
pub(crate) const MAX_WAIT: u64 = 50;

/// Onde o trabalho estava quando a espera acabou.
enum Phase {
    /// Terminou (compilou, falhou, ou o app fechou).
    Done,
    /// A compilação acabou e o app está rodando.
    Running,
    /// Ainda compilando.
    Busy,
}

/// Espera o trabalho da IDE terminar (ou, com `until_program`, o app começar), até `seconds`.
fn wait_job(poster: &Poster, seconds: u64, until_program: bool) -> Result<Phase, String> {
    let deadline = std::time::Instant::now() + Duration::from_secs(seconds);
    loop {
        let phase = peek(poster, move |state| match state.borrow().job.as_ref() {
            None => Some(Phase::Done),
            Some(job) if until_program && job.program_started() => Some(Phase::Running),
            Some(_) => None,
        })?;
        if let Some(phase) = phase {
            return Ok(phase);
        }
        if std::time::Instant::now() >= deadline {
            return Ok(Phase::Busy);
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn still_compiling(waited: u64) -> Value {
    text_result(format!("{{\"compiling\": true, \"note\": \"ainda compilando depois de {waited} s: chame build_wait para esperar mais (o resultado vem quando terminar)\"}}"), false)
}

/// `build_wait`: espera a compilação em andamento (do `build` ou do `run`) e devolve o
/// resultado; sem nada em andamento, o da última.
fn build_wait(args: &Value, poster: &Poster) -> Value {
    match wait_job(poster, args_wait(args), true) {
        Ok(Phase::Done) => job_summary(poster),
        Ok(Phase::Running) => text_result("{\"compiled\": true, \"running\": true, \"note\": \"compilou; o app está rodando (app_command fala com ele)\"}", false),
        Ok(Phase::Busy) => still_compiling(args_wait(args)),
        Err(e) => text_result(e, true),
    }
}

/// Depois de mandar executar: espera a compilação. Compilou e abriu: espera um pouco para ver se
/// o app não cai logo (um pânico na inicialização). Falhou: os erros, como no `build`.
fn after_run(wait: &u64, poster: &Poster) -> Value {
    match wait_job(poster, *wait, true) {
        Ok(Phase::Running) => {
            std::thread::sleep(Duration::from_secs(2));
            // No Rust depurado, quem roda o app é a sessão do depurador (não há `job`): com ela
            // ativa, o app está aberto (antes dizia "abriu e fechou" com o app rodando; 21/11).
            match peek(poster, |state| state.borrow().job.is_none() && !state.borrow().debugger.active()) {
                Ok(true) => {
                    let mut v = job_summary(poster);
                    if let Some(text) = v["content"][0]["text"].as_str() {
                        v["content"][0]["text"] = Value::String(format!("o app abriu e fechou logo em seguida (veja as últimas linhas):\n{text}"));
                    }
                    v["isError"] = Value::Bool(true);
                    v
                }
                _ => text_result("{\"compiled\": true, \"running\": true, \"note\": \"o app está rodando (app_command fala com ele)\"}", false),
            }
        }
        Ok(Phase::Done) => job_summary(poster),
        Ok(Phase::Busy) => still_compiling(*wait),
        Err(e) => text_result(e, true),
    }
}

/// O resultado da última compilação (o que as MENSAGENS mostram): se compilou, os erros e as
/// últimas linhas.
fn job_summary(poster: &Poster) -> Value {
    let summary = peek(poster, |state| {
        use crate::jobs::OutKind;
        let st = state.borrow();
        let ok = st.output.iter().any(|l| l.kind == OutKind::Success);
        let errors: Vec<String> = st.output.iter().filter(|l| l.kind == OutKind::Error).take(40).map(|l| l.text.clone()).collect();
        let last: Vec<String> = st.output.iter().rev().take(15).rev().map(|l| l.text.clone()).collect();
        (ok, json!({ "compiled": ok, "status": st.status, "errors": errors, "last_lines": last }))
    });
    match summary {
        Ok((ok, v)) => text_result(serde_json::to_string(&v).unwrap_or_default(), !ok),
        Err(e) => text_result(e, true),
    }
}

fn arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

/// O arquivo de código: um caminho, ou o nome de um form do projeto (vazio: o form aberto).
fn code_file(state: &Shared, file: &str) -> Result<std::path::PathBuf, String> {
    let path = std::path::PathBuf::from(file);
    if !file.is_empty() && path.is_file() {
        return Ok(path);
    }
    let st = state.borrow();
    let project = st.project.as_ref().ok_or("abra um projeto antes (open_project)")?;
    let form = if file.is_empty() { st.doc.form_name() } else { file.to_string() };
    aylis_project::codegen::form_source(project, &form).ok_or_else(|| format!("o form {form} não tem código"))
}

/// Um item de menu (uma folha) dos forms abertos, com o que o `menu` aceita para achá-lo.
struct MenuEntry {
    id: aylis_core::ComponentId,
    /// Os textos do item e dos itens acima dele (sem o `&`).
    texts: Vec<String>,
    /// O lugar do menu de contexto ("Object Inspector › (propriedade)"); `None`: um menu de
    /// janela.
    place: Option<String>,
    /// No Object Inspector, a propriedade da linha (cada uma tem o seu menu, com os mesmos
    /// itens).
    property: Option<String>,
    /// No menu principal da IDE (o que vale quando a janela de código tem o mesmo caminho).
    ide_main: bool,
}

impl MenuEntry {
    /// O caminho como `ide_menus` mostra: `Arquivo/Salvar` ou `Lugar › Item`.
    fn path(&self) -> String {
        match &self.place {
            Some(place) => format!("{place} › {}", self.texts.join(" › ")),
            None => self.texts.join("/"),
        }
    }

    /// O caminho que só este item tem: no Object Inspector, com a propriedade.
    fn exact_path(&self) -> String {
        match (&self.place, &self.property) {
            (Some(_), Some(p)) => format!("Object Inspector › {p} › {}", self.texts.join(" › ")),
            _ => self.path(),
        }
    }
}

/// A normalização dos textos de um caminho: sem `&` e reticências, sem diferença de maiúsculas.
fn menu_norm(text: &str) -> String {
    text.replace(['&', '…'], "").replace("...", "").trim().to_lowercase()
}

/// As partes de um caminho: por `›` (o dos menus de contexto) ou por `/`.
fn menu_parts(path: &str) -> Vec<String> {
    let sep = if path.contains('›') { '›' } else { '/' };
    path.split(sep).map(menu_norm).filter(|p| !p.is_empty()).collect()
}

/// Todas as folhas dos menus dos forms abertos (a IDE primeiro), sem os separadores.
fn menu_entries(ui: &Ui, ids: &Ids) -> Vec<MenuEntry> {
    let mut out = Vec::new();
    let mut forms = ui.open_forms();
    if !forms.contains(&ids.form) {
        forms.insert(0, ids.form);
    }
    for form in forms {
        for id in descendants(ui, form) {
            let Some(item) = ui.get::<aylis_controls::MenuItem>(id) else { continue };
            // Só as folhas (os submenus são o caminho), sem os separadores.
            if item.text == "-" || ui.children(id).iter().any(|&c| ui.get::<aylis_controls::MenuItem>(c).is_some()) {
                continue;
            }
            let mut texts = Vec::new();
            let mut cur = Some(id);
            let mut top = id;
            while let Some(c) = cur {
                match ui.get::<aylis_controls::MenuItem>(c) {
                    Some(m) => texts.push(m.text.replace('&', "")),
                    None => break,
                }
                top = c;
                cur = ui.parent(c);
            }
            texts.reverse();
            let holder = ui.parent(top);
            let popup = holder.filter(|&p| ui.class_name(p) == Some("PopupMenu"));
            let place = popup.map(|p| context_place(ui, ids, p));
            // A linha do Object Inspector: o rótulo dela tem o nome da propriedade na dica.
            let property = popup.filter(|_| place.as_deref().is_some_and(|p| p.starts_with("Object Inspector"))).and_then(|p| {
                let line = ui.parent(p)?;
                let label = *ui.children(line).first()?;
                match ui.get_prop(label, "hint") {
                    Ok(aylis_core::PropValue::String(s)) if !s.is_empty() => Some(s),
                    _ => None,
                }
            });
            let ide_main = form == ids.form && popup.is_none() && holder.is_some_and(|h| ui.class_name(h) == Some("MainMenu"));
            out.push(MenuEntry { id, texts, place, property, ide_main });
        }
    }
    out
}

/// O item de menu de um caminho (`"Executar/Configurar linguagens…"`, ou o de um menu de
/// contexto, `"Object Inspector › caption › Ligar a campo…"`) nos forms abertos. Antes ia o
/// primeiro com os mesmos textos, e num menu de contexto repetido em cada linha (o do Object
/// Inspector) era o da primeira propriedade (M10 do Tabernáculo): agora dois que valem o
/// recusam, com os candidatos; entre a IDE e a janela de código, vale o da IDE.
fn menu_item(ui: &Ui, ids: &Ids, path: &str) -> Result<aylis_core::ComponentId, String> {
    let wanted = menu_parts(path);
    let entries = menu_entries(ui, ids);
    let found: Vec<&MenuEntry> = entries
        .iter()
        .filter(|e| {
            let texts: Vec<String> = e.texts.iter().map(|t| menu_norm(t)).collect();
            texts == wanted || menu_parts(&e.path()) == wanted || menu_parts(&e.exact_path()) == wanted
        })
        .collect();
    match found.as_slice() {
        [] => Err(format!("item de menu não encontrado: {path} (ide_menus lista os caminhos e os ids)")),
        [one] => Ok(one.id),
        many => {
            let main: Vec<&&MenuEntry> = many.iter().filter(|e| e.ide_main).collect();
            if let [one] = main.as_slice() {
                return Ok(one.id);
            }
            let list: Vec<String> = many.iter().take(20).map(|e| format!("{} (id {})", e.exact_path(), e.id.to_u64())).collect();
            let more = if many.len() > 20 { format!(" e mais {}", many.len() - 20) } else { String::new() };
            Err(format!("{} itens de menu valem para '{path}': escolha pelo caminho ou pelo id:\n- {}{more}", many.len(), list.join("\n- ")))
        }
    }
}

/// O item de menu de um `id` (de `ide_menus`).
fn menu_item_by_id(ui: &Ui, id: u64) -> Result<aylis_core::ComponentId, String> {
    let id = aylis_core::ComponentId::from_u64(id);
    if ui.contains(id) && ui.get::<aylis_controls::MenuItem>(id).is_some() {
        Ok(id)
    } else {
        Err(format!("não há item de menu com o id {} (os menus de contexto são refeitos: chame ide_menus de novo)", id.to_u64()))
    }
}

/// Onde fica um menu de contexto (`PopupMenu`): o painel da IDE que tem o controle dono dele
/// e, no Object Inspector, "(propriedade)" no lugar da linha (cada propriedade tem o seu, com
/// os mesmos itens).
fn context_place(ui: &Ui, ids: &Ids, popup: aylis_core::ComponentId) -> String {
    let areas = [
        (ids.inspector, "Object Inspector › (propriedade)"),
        (ids.structure, "Estrutura"),
        (ids.project, "Projeto"),
        (ids.palette, "Paleta"),
        (ids.messages_panel, "Mensagens"),
        (ids.tabs, "Abas dos forms"),
        (ids.code_host, "Código"),
        (ids.surface, "Designer"),
        (ids.home, "Tela inicial"),
    ];
    let mut cur = ui.parent(popup);
    while let Some(c) = cur {
        if let Some((_, name)) = areas.iter().find(|(id, _)| *id == c) {
            return name.to_string();
        }
        cur = ui.parent(c);
    }
    "Menu de contexto".into()
}

/// Os itens de menu dos forms abertos (a IDE e a janela de código), com o caminho e o `id` que o
/// `menu` aceita. Os menus de contexto (clique direito) vêm com o lugar na frente
/// ("Object Inspector › (propriedade) › Ligar a campo…") e `context`, uma vez só cada um:
/// a mesma entrada repetida em cada linha não diz nada a mais ao agente (`count` diz quantas
/// há; no Object Inspector, o `menu` escolhe a da propriedade pelo caminho com o nome dela).
fn menu_items(ui: &Ui, ids: &Ids) -> Vec<Value> {
    let entries = menu_entries(ui, ids);
    let mut counts: std::collections::HashMap<String, usize> = Default::default();
    for e in &entries {
        *counts.entry(e.path()).or_default() += 1;
    }
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for e in &entries {
        let path = e.path();
        if !seen.insert(path.clone()) {
            continue;
        }
        let Some(item) = ui.get::<aylis_controls::MenuItem>(e.id) else { continue };
        let mut v = json!({ "path": path, "id": e.id.to_u64(), "shortcut": item.shortcut, "enabled": item.enabled, "checked": item.checked });
        if e.place.is_some() {
            v["context"] = json!(true);
        }
        if let Some(&n) = counts.get(&path).filter(|&&n| n > 1) {
            v["count"] = json!(n);
        }
        out.push(v);
    }
    out
}

/// Um alvo pelo nome (`desktop`, `linux`, `android`, `web`, `ios`, ou o nome mostrado).
fn target_of(name: &str) -> Result<aylis_tools::Target, String> {
    let wanted = name.trim().to_lowercase();
    // Os nomes do `aylis-tool --target` (windows-arm64, wasm...) primeiro; depois o nome da tela.
    aylis_tools::Target::from_id(&wanted)
        .or_else(|| aylis_tools::Target::ALL.into_iter().find(|t| format!("{t:?}").to_lowercase() == wanted || t.name().to_lowercase() == wanted))
        .ok_or_else(|| format!("alvo desconhecido: {name} (desktop, linux, windows-arm64, android, web, ios)"))
}

/// O diálogo por cima (o último form aberto que não é a IDE nem a janela de código).
fn top_dialog(ui: &Ui) -> Option<aylis_core::ComponentId> {
    let code = crate::codewindow::code_form(ui);
    let forms = ui.open_forms();
    forms.iter().skip(1).rev().copied().find(|&f| Some(f) != code)
}

/// O diálogo por cima, para os `dialog_*` que mexem nele: a pergunta "Confiar neste
/// projeto?" fica de fora (só o usuário confirma; um agente não libera um projeto de fora).
fn automatable_dialog(ui: &Ui) -> Result<aylis_core::ComponentId, String> {
    let form = top_dialog(ui).ok_or("nenhum diálogo aberto")?;
    if ui.name(form) == Some(crate::trust::DIALOG) {
        return Err("a confiança num projeto de fora só pode ser confirmada pelo usuário, na IDE".into());
    }
    Ok(form)
}

/// O form e todos os componentes dentro dele, de cima para baixo.
fn descendants(ui: &Ui, form: aylis_core::ComponentId) -> Vec<aylis_core::ComponentId> {
    let mut all = vec![form];
    let mut i = 0;
    while i < all.len() {
        all.extend(ui.children(all[i]).iter().copied());
        i += 1;
    }
    all
}

/// O componente aparece: ele e os pais até o form estão visíveis (o assistente esconde as
/// páginas que não são a do passo, e os botões que não valem nele).
fn shown(ui: &Ui, id: aylis_core::ComponentId) -> bool {
    let mut cur = Some(id);
    while let Some(c) = cur {
        if ui.control(c).is_some_and(|c| !c.visible()) {
            return false;
        }
        cur = ui.parent(c);
    }
    true
}

/// O rótulo de um campo (o `field` dos diálogos põe o texto num Label irmão, na mesma linha).
fn field_caption(ui: &Ui, id: aylis_core::ComponentId) -> String {
    let Some(parent) = ui.parent(id) else { return String::new() };
    ui.children(parent).iter().find_map(|&c| ui.get::<aylis_controls::Label>(c).map(|l| l.text.clone())).unwrap_or_default()
}

/// Os ComboBox e as ListBox visíveis do diálogo, na ordem da tela (a ordem é o `index` do
/// `dialog_select`).
fn dialog_choosers(ui: &Ui, form: aylis_core::ComponentId) -> Vec<aylis_core::ComponentId> {
    descendants(ui, form)
        .into_iter()
        .filter(|&c| (ui.get::<aylis_controls::ComboBox>(c).is_some() || ui.get::<aylis_controls::ListBox>(c).is_some()) && shown(ui, c))
        .collect()
}

/// O título, os campos (Edit), as escolhas (ComboBox), as listas (ListBox), as caixas e os
/// botões de um diálogo; só o que aparece (as páginas escondidas do assistente ficam de fora).
fn dialog_json(ui: &Ui, form: aylis_core::ComponentId) -> Value {
    let all: Vec<_> = descendants(ui, form).into_iter().filter(|&c| shown(ui, c)).collect();
    let title = match ui.get_prop(form, "caption") {
        Ok(aylis_core::PropValue::String(s)) => s,
        _ => String::new(),
    };
    let fields: Vec<String> = all.iter().filter_map(|&c| ui.get::<aylis_controls::Edit>(c).map(|e| e.text.clone())).collect();
    let combos: Vec<Value> = all
        .iter()
        .filter_map(|&c| ui.get::<aylis_controls::ComboBox>(c).map(|b| (c, b)))
        .map(|(c, b)| json!({ "label": field_caption(ui, c), "text": b.text(), "selected": b.item_index, "items": b.item_list(), "list": dialog_choosers(ui, form).iter().position(|&x| x == c) }))
        .collect();
    let lists: Vec<Value> = all
        .iter()
        .filter_map(|&c| ui.get::<aylis_controls::ListBox>(c).map(|l| (c, l)))
        .map(|(c, l)| {
            let items: Vec<&str> = l.item_list().iter().map(String::as_str).take(30).collect();
            json!({ "items": items, "count": l.count(), "selected": l.item_index, "list": dialog_choosers(ui, form).iter().position(|&x| x == c) })
        })
        .collect();
    let error = all.iter().filter_map(|&c| ui.get::<aylis_controls::Label>(c)).map(|l| l.text.clone()).find(|t| t.starts_with('⚠')).unwrap_or_default();
    let checks: Vec<Value> = all.iter().filter_map(|&c| ui.get::<aylis_controls::CheckBox>(c)).map(|c| json!({ "text": c.text, "checked": c.checked })).collect();
    let buttons: Vec<Value> = dialog_buttons(ui, form)
        .into_iter()
        .map(|b| {
            let mut v = json!({ "text": b.text, "id": b.id.to_u64(), "enabled": b.enabled });
            if b.label != b.text {
                v["label"] = json!(b.label);
            }
            if !b.hint.is_empty() {
                v["hint"] = json!(b.hint);
            }
            v
        })
        .collect();
    let labels: Vec<String> = all.iter().filter_map(|&c| ui.get::<aylis_controls::Label>(c)).map(|l| l.text.clone()).filter(|t| !t.trim().is_empty()).collect();
    let memo = all.iter().find_map(|&c| ui.get::<aylis_controls::Memo>(c)).map(|m| m.text.to_string()).unwrap_or_default();
    json!({ "title": title, "fields": fields, "combos": combos, "lists": lists, "checks": checks, "buttons": buttons, "labels": labels, "text": memo, "error": error })
}

/// Um botão do diálogo, como `dialog_state` mostra.
struct DialogButton {
    id: aylis_core::ComponentId,
    text: String,
    /// O texto, ou, havendo outro botão com o mesmo texto, o texto e o que é dele (a dica, ou os
    /// rótulos da mesma linha): "Corrigir… — Android SDK (Android)".
    label: String,
    hint: String,
    enabled: bool,
}

/// Os botões que aparecem no diálogo, com um `label` único para cada um (M11 do Tabernáculo: o
/// "Verificar ambiente" tinha três "Corrigir…" iguais, e não dava para saber qual era qual).
fn dialog_buttons(ui: &Ui, form: aylis_core::ComponentId) -> Vec<DialogButton> {
    let mut out: Vec<DialogButton> = descendants(ui, form)
        .into_iter()
        .filter(|&c| shown(ui, c))
        .filter_map(|c| ui.get::<aylis_controls::Button>(c).map(|b| (c, b)))
        .filter(|(_, b)| !b.text.trim().is_empty())
        .map(|(c, b)| {
            let hint = match ui.get_prop(c, "hint") {
                Ok(aylis_core::PropValue::String(s)) => s,
                _ => String::new(),
            };
            let text = b.text.replace('&', "");
            DialogButton { id: c, label: text.clone(), text, hint, enabled: ui.control(c).is_some_and(|c| c.enabled()) }
        })
        .collect();
    let texts: Vec<String> = out.iter().map(|b| b.text.to_lowercase()).collect();
    for (i, b) in out.iter_mut().enumerate() {
        if texts.iter().filter(|t| **t == texts[i]).count() < 2 {
            continue;
        }
        // O que é deste botão: a dica, ou os rótulos ao lado dele (a linha do item).
        let beside = || -> String {
            let Some(parent) = ui.parent(b.id) else { return String::new() };
            ui.children(parent)
                .iter()
                .filter_map(|&c| ui.get::<aylis_controls::Label>(c).map(|l| l.text.trim().to_string()))
                .filter(|t| t.chars().count() > 1)
                .collect::<Vec<_>>()
                .join(" · ")
        };
        let about = if b.hint.is_empty() { beside() } else { b.hint.clone() };
        if !about.is_empty() {
            b.label = format!("{} — {about}", b.text);
        }
    }
    // Ainda iguais (sem dica nem rótulo que os separe): o número na ordem da tela.
    let labels: Vec<String> = out.iter().map(|b| b.label.to_lowercase()).collect();
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for (i, b) in out.iter_mut().enumerate() {
        if labels.iter().filter(|l| **l == labels[i]).count() > 1 {
            let n = seen.entry(labels[i].clone()).or_default();
            *n += 1;
            b.label = format!("{} #{n}", b.label);
        }
    }
    out
}

/// O botão do `dialog_click`: pelo `id` ou pelo texto (o `label` de `dialog_state`, ou o texto,
/// quando é de um botão só). Dois com o mesmo texto: recusa, com o `label` e o `id` de cada um.
fn dialog_button(ui: &Ui, form: aylis_core::ComponentId, id: Option<u64>, text: &str) -> Result<aylis_core::ComponentId, String> {
    let buttons = dialog_buttons(ui, form);
    if let Some(id) = id {
        return buttons.iter().find(|b| b.id.to_u64() == id).map(|b| b.id).ok_or_else(|| format!("o diálogo não tem o botão de id {id} (dialog_state lista os botões)"));
    }
    let text = text.replace('&', "");
    let text = text.trim();
    if text.is_empty() {
        return Err("informe `text` (o texto ou o label do botão) ou `id`".into());
    }
    if let Some(b) = buttons.iter().find(|b| b.label.eq_ignore_ascii_case(text)) {
        return Ok(b.id);
    }
    let same: Vec<&DialogButton> = buttons.iter().filter(|b| b.text.eq_ignore_ascii_case(text)).collect();
    match same.as_slice() {
        [one] => Ok(one.id),
        [] => {
            // Um botão escondido (uma página do assistente que não é a do passo): como antes.
            descendants(ui, form)
                .into_iter()
                .find(|&c| ui.get::<aylis_controls::Button>(c).is_some_and(|b| b.text.replace('&', "").eq_ignore_ascii_case(text)))
                .ok_or_else(|| format!("o diálogo não tem o botão '{text}'"))
        }
        many => {
            let list: Vec<String> = many.iter().map(|b| format!("\"{}\" (id {})", b.label, b.id.to_u64())).collect();
            Err(format!("o diálogo tem {} botões '{text}': escolha pelo label ou pelo id: {}", many.len(), list.join(", ")))
        }
    }
}

/// Escolhe um item de um ComboBox ou ListBox do diálogo, como o usuário: muda o `item_index`
/// e dispara o `on_change` (o diálogo reage como ao clique). `list` é a posição em
/// `dialog_choosers`, ou o rótulo do campo; sem ele, a primeira lista que tiver o item.
/// `item` é o texto (sem diferença de maiúsculas) ou, se for um número, o índice.
fn dialog_select(ui: &mut Ui, form: aylis_core::ComponentId, list: &Value, item: &Value) -> Result<(), String> {
    let items_of = |ui: &Ui, c: aylis_core::ComponentId| -> Vec<String> {
        match ui.get::<aylis_controls::ComboBox>(c) {
            Some(b) => b.item_list().iter().map(|s| s.to_string()).collect(),
            None => ui.get::<aylis_controls::ListBox>(c).map(|l| l.item_list().to_vec()).unwrap_or_default(),
        }
    };
    let index_in = |items: &[String]| -> Option<usize> {
        match item {
            Value::Number(n) => n.as_u64().map(|n| n as usize).filter(|&n| n < items.len()),
            Value::String(t) => items.iter().position(|i| i.eq_ignore_ascii_case(t.trim())),
            _ => None,
        }
    };
    let choosers = dialog_choosers(ui, form);
    if choosers.is_empty() {
        return Err("o diálogo não tem lista nem caixa de escolha".into());
    }
    let wanted = |t: &str| t.replace(['&', ':'], "").trim().to_lowercase();
    let candidates: Vec<_> = match list {
        Value::Number(n) => vec![*n.as_u64().and_then(|n| choosers.get(n as usize)).ok_or_else(|| format!("o diálogo tem {} lista(s) (0 a {})", choosers.len(), choosers.len() - 1))?],
        Value::String(t) if !t.trim().is_empty() => {
            let found: Vec<_> = choosers.iter().copied().filter(|&c| wanted(&field_caption(ui, c)) == wanted(t)).collect();
            if found.is_empty() {
                return Err(format!("o diálogo não tem a lista '{t}'"));
            }
            found
        }
        _ => choosers,
    };
    let (id, index) = candidates
        .iter()
        .find_map(|&c| index_in(&items_of(ui, c)).map(|i| (c, i)))
        .ok_or_else(|| format!("nenhuma lista do diálogo tem o item {item}"))?;
    if ui.control(id).is_some_and(|c| !c.enabled()) {
        return Err("a lista está desabilitada".into());
    }
    let before = ui.get_prop(id, "item_index").ok().and_then(|v| v.to_i64().ok()).unwrap_or(-1);
    ui.set_prop(id, "item_index", index as i64).map_err(|e| e.to_string())?;
    if before != index as i64 {
        let text = items_of(ui, id).get(index).cloned().unwrap_or_default();
        ui.fire(id, "on_change", &aylis_core::EventArgs::Text(text));
    }
    Ok(())
}

/// Um fonte: o caminho dado, ou relativo à pasta do código do projeto.
fn source_file(state: &Shared, path: &str) -> Result<std::path::PathBuf, String> {
    // As barras de qualquer lado (`rust\\src\\x.rs` e `rust/src/x.rs`; M26 do Tabernáculo).
    let path = path.replace('\\', "/");
    let direct = std::path::PathBuf::from(&path);
    if direct.is_file() {
        return Ok(direct);
    }
    let st = state.borrow();
    let p = st.project.as_ref().ok_or("abra um projeto antes (open_project)")?;
    // Relativo à pasta do código (`src/x.rs`) ou à do projeto (`rust/src/x.rs`; M24).
    let bases = [p.code_dir(), p.dir()];
    if let Some(found) = bases.iter().map(|b| b.join(&path)).find(|f| f.is_file()) {
        return Ok(found);
    }
    let tried = bases.iter().map(|b| b.display().to_string().replace('\\', "/")).collect::<Vec<_>>().join(" e ");
    Err(format!("não achei o fonte {path} (procurado em {tried})"))
}

/// Confere o layout inteiro e devolve **todos** os erros de uma vez; sem erro, troca o form
/// aberto (com `dry_run`, só confere). Antes parava no primeiro erro, e um layout de 24 KB com
/// cinco erros ia e voltava cinco vezes (relatório do RTSPlayer, 10/11).
fn apply_layout(state: &Shared, layout: &str, dry_run: bool) -> Result<Value, String> {
    // A raiz com o nome de outro form do projeto (um layout copiado do principal): trocar o form
    // aberto por ele renomearia este para o nome daquele, e o salvar seguinte iria para o form
    // errado (relatório do InsightDB, 11/11).
    if let Some(root_name) = serde_json::from_str::<Value>(layout).ok().and_then(|v| v["root"]["name"].as_str().map(str::to_string)) {
        let st = state.borrow();
        let open = st.doc.form_name();
        if !root_name.eq_ignore_ascii_case(&open) && st.project.as_ref().is_some_and(|p| p.form(&root_name).is_some()) {
            return Err(format!(
                "a raiz do layout é o form {root_name}, mas o aberto é o {open}: para mudar o {root_name}, abra ele (open_form); para este, use \"name\": \"{open}\" na raiz"
            ));
        }
    }
    let errors = {
        let mut st = state.borrow_mut();
        aylis_json::validate(&mut st.doc.ui, layout)
    };
    if !errors.is_empty() {
        let list: Vec<String> = errors.iter().map(ToString::to_string).collect();
        return Err(format!("{} erro(s) no layout (nada foi trocado):\n- {}", list.len(), list.join("\n- ")));
    }
    if dry_run {
        return Ok(Value::String("o layout carrega sem erros (dry_run: nada foi trocado)".into()));
    }
    let mut st = state.borrow_mut();
    crate::assetdialogs::register_icons_in(&mut st.doc.ui, layout);
    st.doc.replace_json(layout)?;
    Ok(Value::String("layout trocado".into()))
}

/// Troca o nó com o nome `name` (na árvore do JSON do layout) por `node`.
fn replace_node(at: &mut Value, name: &str, node: Value) -> bool {
    if at.get("name").and_then(Value::as_str) == Some(name) {
        *at = node;
        return true;
    }
    let Some(children) = at.get_mut("children").and_then(Value::as_array_mut) else { return false };
    let mut node = Some(node);
    for child in children {
        if let Some(n) = node.take() {
            if replace_node(child, name, n.clone()) {
                return true;
            }
            node = Some(n);
        }
    }
    false
}

/// O fonte de `read_code`/`edit_code`: `file` (caminho, ou relativo à pasta do código) ou o
/// código do form `form` (vazio: o aberto).
fn code_target(state: &Shared, args: &Value) -> Result<std::path::PathBuf, String> {
    match arg(args, "file") {
        "" => code_file(state, arg(args, "form")),
        path => source_file(state, path),
    }
}

/// O nome do handler que o agente manda no `set_property` de um evento: o texto puro
/// (`btn_click`) ou o nome em JSON, como a descrição da ferramenta diz (`"\"btn_click\""`, que
/// era recusado como nome inválido). Vazio ou `null` desliga o handler, como apagar no Object
/// Inspector.
fn event_value(value: Value) -> Value {
    let Some(text) = value.as_str().map(str::trim) else { return value };
    let text = match serde_json::from_str::<Value>(text) {
        Ok(Value::String(inner)) => inner.trim().to_string(),
        _ => text.to_string(),
    };
    if text.is_empty() || text == "null" { Value::Null } else { Value::String(text) }
}

/// Acha o componente pelo nome no form aberto (vazio: o form).
fn component(state: &Shared, name: &str) -> Result<aylis_core::ComponentId, String> {
    let st = state.borrow();
    if name.is_empty() {
        return Ok(st.doc.root);
    }
    st.doc.ui.find_in(st.doc.root, name).ok_or_else(|| format!("o form aberto não tem o componente '{name}'"))
}

/// A chave da configuração da IDE (e do `set_project_setting` como `ide.mcp_live`): o agente
/// "ao vivo" (o padrão), no form que o usuário vê; desligada, nos forms dele, sem trocar a aba
/// nem a seleção ([`on_agent_form`]).
pub const MCP_LIVE_OPTION: &str = "mcp_live";

/// As ferramentas que agem no form aberto (`st.doc`): fora do modo ao vivo, no form do agente.
const AGENT_FORM_TOOLS: &[&str] = &[
    "project_info", "open_form", "list_components", "get_component", "set_property", "set_properties", "add_component", "move_component", "delete_component",
    "get_layout", "set_layout", "patch_layout", "save", "undo", "redo", "select", "read_code", "edit_code", "new_form", "new_frame",
];

/// Liga ou desliga o modo ao vivo e guarda na configuração (as Opções e o `ide.mcp_live`).
pub fn set_live(state: &Shared, on: bool) {
    state.borrow_mut().mcp_live = on;
    crate::actions::update_config(MCP_LIVE_OPTION, Value::from(on));
}

/// O que o usuário está vendo, para voltar a ele depois de uma ferramenta do agente.
struct UserView {
    path: Option<std::path::PathBuf>,
    active: usize,
    pending: Option<String>,
    code_view: bool,
}

/// A aba do form `path` do agente; fechada pelo usuário, abre de novo sem ativar (sem form
/// nenhum na tela, ela é a única e fica à vista).
fn agent_tab(st: &mut crate::state::State, path: &std::path::Path) -> Option<usize> {
    if let Some(i) = st.find_tab_path(path) {
        return Some(i);
    }
    let project = st.project.clone()?;
    let same = |file: &str| aylis_tools::instances::same_path(&project.file(file), path);
    let (form, variant) = project.forms.iter().find_map(|f| {
        if same(&f.file) {
            return Some((f.name.clone(), None));
        }
        project.variants_of(&f.name).into_iter().find(|v| same(&aylis_project::variant_file(&f.file, v))).map(|v| (f.name.clone(), Some(v)))
    })?;
    let mut doc = crate::actions::project_document(&project, &form, variant.as_deref()).ok()?;
    doc.set_dark(st.doc.dark);
    if st.no_form {
        return Some(st.open_tab(doc));
    }
    st.tabs.push(Some(doc));
    Some(st.tabs.len() - 1)
}

/// Roda `f` no form do agente. Ao vivo, é o da tela (nada muda). Fora dele, a aba do agente
/// vira a ativa só durante `f` (as ferramentas são as mesmas, sem cópia) e a do usuário volta
/// depois, com a seleção de cada form como estava: o agente não troca a aba, a seleção nem a
/// vista (designer ou código) de quem usa a IDE. O form em que `f` terminar (o que o
/// `open_form` ou o `new_form` abriu) passa a ser o do agente; sem nenhum ainda, é o da tela.
pub(crate) fn on_agent_form<R>(state: &Shared, f: impl FnOnce() -> R) -> R {
    if state.borrow().mcp_live {
        return f();
    }
    let (user, before) = {
        let mut st = state.borrow_mut();
        let user = UserView { path: st.doc.path.clone(), active: st.active, pending: st.pending.clone(), code_view: st.code_view };
        let wanted = st.agent_form.clone();
        match wanted.and_then(|p| agent_tab(&mut st, &p)) {
            Some(i) => st.switch_to(i),
            None => st.agent_form = None,
        }
        let before = (st.doc.path.clone(), selection_names(&st.doc));
        (user, before)
    };
    let result = f();
    let mut st = state.borrow_mut();
    if !st.no_form {
        // A seleção do form em que o agente mexeu fica como estava (a do usuário, se for o mesmo),
        // pelos nomes: o desfazer e o `set_layout` refazem os componentes.
        let (path, names) = before;
        if st.doc.path == path && selection_names(&st.doc) != names {
            let doc = &mut st.doc;
            let ids: Vec<ComponentId> = names.iter().filter_map(|n| if n.is_empty() { Some(doc.root) } else { doc.ui.find_in(doc.root, n) }).collect();
            doc.selection = ids.last().copied();
            doc.selected = ids;
            doc.sync_reveal();
        }
        st.agent_form = st.doc.path.clone();
    }
    let back = match &user.path {
        Some(p) => st.find_tab_path(p),
        None => (user.active < st.tab_count() && st.tab(user.active).is_some_and(|d| d.path.is_none())).then_some(user.active),
    };
    if let Some(i) = back {
        st.switch_to(i);
    }
    st.pending = user.pending;
    st.code_view = user.code_view;
    result
}

/// Os nomes dos selecionados, o principal por último (o form é `""`).
fn selection_names(doc: &crate::document::Document) -> Vec<String> {
    let name = |id: ComponentId| if id == doc.root { String::new() } else { doc.ui.name(id).unwrap_or_default().to_string() };
    let mut names: Vec<String> = doc.selected.iter().copied().filter(|&id| Some(id) != doc.selection).map(name).collect();
    names.extend(doc.selection.map(name));
    names
}

/// Uma ferramenta, na thread da interface (fora do modo ao vivo, as de form no form do agente:
/// [`on_agent_form`]).
pub fn run_tool(ui: &mut Ui, state: &Shared, ids: &Ids, name: &str, args: &Value) -> Result<Value, String> {
    if AGENT_FORM_TOOLS.contains(&name) {
        return on_agent_form(state, || run_tool_on(ui, state, ids, name, args));
    }
    run_tool_on(ui, state, ids, name, args)
}

fn run_tool_on(ui: &mut Ui, state: &Shared, ids: &Ids, name: &str, args: &Value) -> Result<Value, String> {
    // O que mudou no disco por fora entra nos abertos antes de qualquer ferramenta; com
    // alteração dos dois lados, o agente recebe o diff e decide (`resolve_conflict`), e nada
    // mais roda até lá (o relatório do Tabernáculo, M13).
    if !matches!(name, "resolve_conflict" | "status" | "output" | "ide_list" | "session_title") {
        let (_, conflicts) = crate::disk::check(ui, state);
        if !conflicts.is_empty() {
            let list: Vec<String> = conflicts.iter().map(|c| format!("{}:\n{}", c.file.display(), c.diff())).collect();
            return Err(format!(
                "arquivo(s) aberto(s) na IDE mudaram no disco e também têm alterações não salvas na IDE (`-` só na IDE, `+` só no disco). \
                 Resolva cada um com `resolve_conflict` (`file` e `keep`: \"disk\" recarrega do disco, \"ide\" fica com a da IDE), e depois repita a chamada:\n{}",
                list.join("\n")
            ));
        }
    }
    match name {
        "resolve_conflict" => {
            let file = arg(args, "file");
            if file.is_empty() {
                return Err("falta `file`".into());
            }
            let keep_disk = match arg(args, "keep") {
                "disk" => true,
                "ide" => false,
                other => return Err(format!("`keep` é \"disk\" ou \"ide\" (recebido \"{other}\")")),
            };
            let path = state.borrow().project.as_ref().map(|p| p.dir().join(file)).filter(|p| p.exists()).unwrap_or_else(|| std::path::PathBuf::from(file));
            crate::disk::resolve(ui, state, &path, keep_disk)?;
            Ok(Value::String(if keep_disk { "recarregado do disco".into() } else { "fica a versão da IDE (salve para gravar por cima do disco)".into() }))
        }
        "project_info" => {
            let st = state.borrow();
            // Fora do modo ao vivo, o aberto é o form do agente (`live` diz qual vale).
            let open = json!({ "form": st.doc.form_name(), "file": st.doc.path.as_ref().map(|p| p.display().to_string()), "modified": st.doc.modified, "live": st.mcp_live });
            let Some(p) = &st.project else { return Ok(json!({ "project": null, "open": open })) };
            let forms: Vec<Value> = p
                .forms
                .iter()
                .map(|f| {
                    json!({
                        "name": f.name, "file": f.file, "main": f.name == p.main_form, "auto_create": f.auto_create,
                        "data_module": p.is_data_module(&f.name), "variants": p.variants_of(&f.name), "uses": p.uses_of(&f.name),
                    })
                })
                .collect();
            Ok(json!({ "project": p.name, "dir": p.dir().display().to_string(), "language": p.language.name(), "forms": forms, "open": open }))
        }
        "open_form" => {
            let form = arg(args, "name").to_string();
            let variant = Some(arg(args, "variant")).filter(|v| !v.is_empty()).map(str::to_string);
            if state.borrow().project.as_ref().and_then(|p| p.form(&form)).is_none() {
                return Err(format!("o projeto não tem o form '{form}'"));
            }
            crate::actions::open_project_variant(state, &form, variant.as_deref());
            let st = state.borrow();
            if st.status.starts_with('⚠') {
                return Err(st.status.clone());
            }
            Ok(Value::String(format!("aberto: {}", st.doc.title())))
        }
        "list_components" => {
            let st = state.borrow();
            Ok(Value::String(component_tree(&st.doc.ui, &st.doc.tree())))
        }
        "get_component" => {
            let id = component(state, arg(args, "component"))?;
            let st = state.borrow();
            let mut props = st.doc.props_json(id);
            props.insert("class".into(), Value::from(st.doc.ui.class_name(id).unwrap_or_default()));
            Ok(Value::Object(props))
        }
        "set_property" => {
            let id = component(state, arg(args, "component"))?;
            let property = arg(args, "property");
            let value = args.get("value").cloned().unwrap_or(Value::Null);
            // Um lado das bordas (`margins.left`) com o número em texto ("4"; M09 do Tabernáculo).
            let value = match value.as_str().map(str::trim).and_then(|t| t.parse::<f64>().ok()) {
                Some(n) if property.contains('.') => json!(n),
                _ => value,
            };
            // Um evento vazio (`""` ou `null`, que o agente às vezes manda como texto) desliga o
            // handler, como apagar no Object Inspector: antes dava erro ou ligava a um "null".
            let is_event = property.starts_with("on_") || property.starts_with("before_") || property.starts_with("after_");
            let value = if is_event { event_value(value) } else { value };
            if property == "name" {
                // Como renomear no Object Inspector: o designer, e depois o resto do projeto (o
                // código e os outros forms; o relatório do Tabernáculo, M08: só mudava o form).
                let new = value.as_str().unwrap_or_default().to_string();
                let (kind, old) = {
                    let st = state.borrow();
                    let kind = if id == st.doc.root { crate::rename::Renamed::Form } else { crate::rename::Renamed::Component };
                    (kind, st.doc.ui.name(id).unwrap_or_default().to_string())
                };
                if old != new {
                    if let Some(message) = crate::rename::refused_while_loading(state, kind, &old) {
                        return Err(message);
                    }
                }
                {
                    let mut st = state.borrow_mut();
                    st.doc.begin_change();
                    st.doc.rename_component(id, &new)?;
                }
                let started = crate::rename::after_rename(ui, state, ids, kind, &old, &new);
                let status = state.borrow().status.clone();
                return Ok(Value::String(if started && !status.is_empty() { format!("name alterado; {status}") } else { "name alterado".into() }));
            }
            let mut st = state.borrow_mut();
            if let Some(text) = value.as_str() {
                crate::assetdialogs::register_icons_in(&mut st.doc.ui, &format!("\"{text}\""));
            }
            st.doc.begin_change();
            st.doc.set_prop(id, property, &value)?;
            Ok(Value::String(format!("{property} alterado")))
        }
        "add_component" => {
            let class = arg(args, "class");
            let parent = arg(args, "parent");
            let mut st = state.borrow_mut();
            let parent_id = if parent.is_empty() { None } else { Some(st.doc.ui.find_in(st.doc.root, parent).ok_or_else(|| format!("não achei '{parent}'"))?) };
            // O Frame mostra outro form: o componente vai no form dele, não no Frame.
            if parent_id.is_some_and(|p| st.doc.ui.class_name(p) == Some("Frame")) {
                return Err(format!("{parent} é um Frame (mostra o form da propriedade `form`): abra o form dele (open_form) e ponha o componente lá"));
            }
            // O dono escolhido vira a seleção: `add` põe os não visuais nele e os visuais
            // no contêiner sob o ponto (aqui, o canto dele).
            if let Some(p) = parent_id {
                st.doc.select(Some(p));
            }
            let at = parent_id.and_then(|p| st.doc.rect_of(p)).map(|r| aylis_core::PointF::new(r.x + 8.0, r.y + 8.0));
            st.doc.begin_change();
            let id = st.doc.add_in(class, at, parent_id)?;
            let wanted = arg(args, "name");
            if !wanted.is_empty() {
                st.doc.rename_component(id, wanted)?;
            }
            st.doc.select(Some(id));
            Ok(Value::String(st.doc.ui.name(id).unwrap_or_default().to_string()))
        }
        // Várias propriedades em vários componentes numa chamada (M15 do Tabernáculo): cada
        // propriedade é um passo do desfazer, em todos de uma vez.
        "set_properties" => {
            let names: Vec<String> = args.get("components").and_then(Value::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let props = args.get("properties").and_then(Value::as_object).ok_or("informe `properties`: { \"propriedade\": valor, ... }")?;
            let targets: Vec<aylis_core::ComponentId> = if names.is_empty() { vec![component(state, "")?] } else { names.iter().map(|n| component(state, n)).collect::<Result<_, _>>()? };
            let mut done = Vec::new();
            for (property, value) in props {
                if property == "name" {
                    return Err("o `name` muda por set_property (um componente por vez, com o resto do projeto)".into());
                }
                let mut st = state.borrow_mut();
                crate::assetdialogs::register_icons_in(&mut st.doc.ui, &value.to_string());
                st.doc.set_prop_many(&targets, property, value).map_err(|e| format!("{property}: {e}"))?;
                done.push(property.clone());
            }
            Ok(json!({ "components": targets.len(), "properties": done }))
        }
        "move_component" => {
            let id = component(state, arg(args, "component"))?;
            let parent = component(state, arg(args, "parent"))?;
            let index = args.get("index").and_then(Value::as_u64).map(|i| i as usize);
            state.borrow_mut().doc.move_component(id, parent, index)?;
            Ok(Value::String("movido".into()))
        }
        "delete_component" => {
            let id = component(state, arg(args, "component"))?;
            let mut st = state.borrow_mut();
            if id == st.doc.root {
                return Err("o form não pode ser excluído".into());
            }
            st.doc.select(Some(id));
            st.doc.delete_selected();
            Ok(Value::String("excluído".into()))
        }
        "get_layout" => {
            let json = state.borrow().doc.to_json()?;
            Ok(serde_json::from_str(&json).map_err(|e| e.to_string())?)
        }
        "set_layout" => {
            // O layout pelo texto, ou por um arquivo (`layout_file`: um layout grande não precisa
            // ir e voltar inteiro na conversa).
            let layout = match (args.get("layout"), arg(args, "layout_file")) {
                (Some(Value::String(s)), _) => s.clone(),
                (Some(v), _) if !v.is_null() => v.to_string(),
                (_, file) if !file.is_empty() => std::fs::read_to_string(file).map_err(|e| format!("não consegui ler {file}: {e}"))?,
                _ => return Err("falta \"layout\" (ou \"layout_file\")".into()),
            };
            apply_layout(state, &layout, args.get("dry_run").and_then(Value::as_bool).unwrap_or(false))
        }
        "patch_layout" => {
            // Troca só o componente `component` (e os filhos dele) pelo JSON dado, sem mandar o
            // form inteiro.
            let name = arg(args, "component");
            let node: Value = match args.get("layout") {
                Some(Value::String(s)) => serde_json::from_str(s).map_err(|e| format!("JSON inválido: {e}"))?,
                Some(v) if v.is_object() => v.clone(),
                _ => return Err("falta \"layout\" (o objeto do componente, com class, name, propriedades e children)".into()),
            };
            let mut doc: Value = serde_json::from_str(&state.borrow().doc.to_json()?).map_err(|e| e.to_string())?;
            if !replace_node(&mut doc["root"], name, node) {
                return Err(format!("o form aberto não tem o componente '{name}'"));
            }
            apply_layout(state, &doc.to_string(), args.get("dry_run").and_then(Value::as_bool).unwrap_or(false))
        }
        "component_docs" => {
            // A página do componente na documentação (a mesma do site), sob demanda; com
            // `property`, só o que é dela: a linha da tabela e a seção escrita à mão, se houver
            // (decidido com o autor em 11/11: a explicação fica na documentação, e só o essencial
            // vai para o contexto).
            let class = arg(args, "class");
            if !aylis_project::is_identifier(class) {
                return Err("informe a classe (Button, Panel, Chart...)".into());
            }
            // Instalado, em `aylis\docs\referencia` (o instalador não leva os exemplos); no
            // repositório, nas páginas da Landing.
            let root = std::path::PathBuf::from(aylis_project::codegen::aylis_root());
            let dir = [root.join("docs/referencia"), root.join("examples/Landing/assets/docs/componentes")].into_iter().find(|d| d.is_dir()).unwrap_or_default();
            let page = std::fs::read_to_string(dir.join(format!("{class}.md"))).map_err(|_| format!("não achei a documentação do {class} (aylis-tool docs refaz)"))?;
            let property = arg(args, "property");
            if property.is_empty() {
                return Ok(Value::String(page));
            }
            let row = |text: &str| text.lines().find(|l| l.starts_with(&format!("| `{property}` |"))).map(str::to_string);
            // As comuns a todo controle estão na página delas.
            let found = row(&page).or_else(|| std::fs::read_to_string(dir.join("controles.md")).ok().and_then(|t| row(&t)));
            let Some(line) = found else { return Err(format!("o {class} não tem a propriedade '{property}' (class_info lista as que tem)")) };
            let cells: Vec<&str> = line.trim_matches('|').split(" | ").map(str::trim).collect();
            let mut out = format!("{property} ({}; {}): {}", cells.get(1).unwrap_or(&""), cells.get(2).unwrap_or(&""), cells.get(3).filter(|c| !c.is_empty()).unwrap_or(&"(sem explicação ainda)"));
            // A seção `### propriedade` do texto escrito à mão.
            let lines: Vec<&str> = page.lines().collect();
            if let Some(start) = lines.iter().position(|l| l.trim_start_matches('#').trim().trim_matches('`') == property && l.starts_with("###")) {
                let end = lines[start + 1..].iter().position(|l| l.starts_with("##")).map_or(lines.len(), |e| start + 1 + e);
                out.push_str("\n\n");
                out.push_str(lines[start + 1..end].join("\n").trim());
            }
            Ok(Value::String(out))
        }
        "search_icons" => {
            // Os nomes dos pacotes de ícones (`pacote:nome`, como vão no `icon`), pela palavra;
            // lidos uma vez (os arquivos somam ~13 MB). Relatório do InsightDB, 11/11: não havia
            // como achar um ícone pelo MCP.
            static NAMES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
            let names = NAMES.get_or_init(|| {
                let dir = aylis_project::codegen::resources_dir().join("icons");
                let mut out = Vec::new();
                for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                    let path = entry.path();
                    let Some(pack) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else { continue };
                    let Ok(text) = std::fs::read_to_string(&path) else { continue };
                    out.extend(text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('\t')).map(|(name, _)| format!("{pack}:{name}")));
                }
                out
            });
            let words: Vec<String> = arg(args, "query").to_lowercase().split_whitespace().map(str::to_string).collect();
            let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(40) as usize;
            let found: Vec<&String> = names.iter().filter(|n| words.iter().all(|w| n.to_lowercase().contains(w))).take(limit).collect();
            Ok(json!({ "icons": found, "note": "use no `icon` do componente como está (pacote:nome)" }))
        }
        "class_info" => {
            let class = arg(args, "class");
            let st = state.borrow();
            aylis_json::class_info(&st.doc.ui, class, args.get("inherited").and_then(Value::as_bool).unwrap_or(false)).ok_or_else(|| format!("não há a classe '{class}' (list_classes mostra as da paleta)"))
        }
        "list_classes" => {
            let st = state.borrow();
            let mut by_category: std::collections::BTreeMap<String, Vec<Value>> = Default::default();
            for c in st.doc.ui.registry().iter().filter(|c| c.name != "Form" && c.name != "DataModule") {
                let variants: Vec<String> = st.doc.ui.variants_of(c.name).into_iter().map(|v| v.name).collect();
                by_category.entry(c.category.to_string()).or_default().push(json!({ "class": c.name, "variants": variants }));
            }
            Ok(json!(by_category))
        }
        "save" => {
            if args.get("all").and_then(Value::as_bool).unwrap_or(false) {
                let modified = {
                    let st = state.borrow();
                    (0..st.tab_count()).filter(|&i| st.tab(i).is_some_and(|d| d.modified)).count()
                };
                // O save_all devolve os que ficaram sem salvar (forms novos, sem arquivo).
                let unsaved = crate::actions::save_all(state);
                let saved = modified - unsaved.min(modified);
                // E o código alterado nos editores (o do edit_code também).
                let code = crate::codewindow::save_embedded(ui, true);
                Ok(Value::String(if unsaved > 0 {
                    format!("{saved} form(s) e {code} fonte(s) salvo(s); {unsaved} form(s) sem arquivo (salve pela IDE)")
                } else {
                    format!("{saved} form(s) e {code} fonte(s) salvo(s)")
                }))
            } else {
                if state.borrow().doc.path.is_none() {
                    return Err("o form não tem arquivo (sem projeto): salve pela IDE".into());
                }
                crate::actions::save(state, false);
                Ok(Value::String(state.borrow().status.clone()))
            }
        }
        "generate_code" => {
            let files = crate::actions::generate_code(ui, state)?;
            let files: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
            // A classe com nome errado (G02 do Tabernáculo): o agente fica sabendo e corrige.
            let suspicious = state.borrow().project.as_ref().map(aylis_project::bindings::suspicious_classes).unwrap_or_default();
            Ok(if suspicious.is_empty() { json!(files) } else { json!({"files": files, "warnings": suspicious}) })
        }
        "open_project" => {
            let path = std::path::PathBuf::from(arg(args, "path"));
            // Já aberto (outra sessão trouxe esta para cá, ou o usuário abriu): fica como está,
            // sem recarregar e perder o que ainda não foi salvo.
            let open = state.borrow().project.as_ref().is_some_and(|p| aylis_tools::instances::same_path(&p.path, &path));
            if !open {
                crate::actions::open_recent(ui, state, ids, &path);
            }
            let st = state.borrow();
            match &st.project {
                Some(p) => Ok(json!({ "project": p.name, "language": p.language.name(), "status": st.status })),
                None => Err(st.status.clone()),
            }
        }
        "open_code" => {
            let file = match arg(args, "file") {
                "" => code_file(state, arg(args, "form"))?,
                path => source_file(state, path)?,
            };
            let line = args.get("line").and_then(Value::as_u64).unwrap_or(1) as usize;
            crate::codewindow::open(ui, &file, line)?;
            Ok(Value::String(file.display().to_string()))
        }
        "read_code" => {
            let file = code_target(state, args)?;
            let (text, unsaved) = match crate::codewindow::text_of(ui, &file) {
                Some(text) => {
                    let unsaved = crate::codewindow::embedded_tabs(ui).iter().any(|(f, m)| *m && *f == crate::debugger::norm(&file));
                    (text, unsaved)
                }
                None => (std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?, false),
            };
            // Sempre com `\n` (o arquivo inteiro e o trecho), e a quebra do arquivo no `eol`: o
            // `edit_code` acha o trecho com `\n` e grava com a quebra do arquivo.
            let eol = crate::codewindow::line_ending(&text);
            let text = if text.contains('\r') { text.replace("\r\n", "\n") } else { text };
            let total = text.lines().count();
            let from = args.get("start_line").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
            let to = args.get("end_line").and_then(Value::as_u64).map_or(total, |n| n as usize).min(total);
            let part = if from == 1 && to == total { text } else { text.lines().skip(from - 1).take(to.saturating_sub(from - 1)).collect::<Vec<_>>().join("\n") };
            let generated = file.components().any(|c| c.as_os_str() == "generated");
            Ok(json!({ "file": file.display().to_string(), "lines": total, "start_line": from, "end_line": to, "unsaved": unsaved, "read_only": generated, "eol": eol, "text": part }))
        }
        "edit_code" => {
            // Um fonte que ainda não existe, com `old` vazio: é criado com `new` (o arquivo por
            // assunto; relatório do RTSPlayer, 10/11).
            let wanted = arg(args, "file");
            if arg(args, "old").is_empty() && !wanted.is_empty() && source_file(state, wanted).is_err() {
                let project = state.borrow().project.clone().ok_or("abra um projeto antes (open_project)")?;
                let file = crate::actions::new_source(&project, wanted, arg(args, "new"))?;
                let note = if project.language == aylis_project::Language::Rust { "criado; declare o mod dele (no lib.rs ou no módulo pai) com edit_code" } else { "criado" };
                return Ok(json!({ "file": file.display().to_string(), "created": true, "note": note }));
            }
            let file = code_target(state, args)?;
            if file.extension().is_some_and(|e| e == "json") && file.components().any(|c| c.as_os_str() == "forms") {
                return Err("os forms mudam pelo designer: set_property, add_component, set_layout (o arquivo é regravado ao salvar)".into());
            }
            let all = args.get("all").and_then(Value::as_bool).unwrap_or(false);
            let (count, line) = crate::codewindow::edit_text(ui, &file, arg(args, "old"), arg(args, "new"), all)?;
            let saved = if args.get("save").and_then(Value::as_bool).unwrap_or(false) {
                crate::codewindow::save_file(ui, &file).map_err(|e| format!("a troca foi feita no editor ({count} vez(es), linha {line}), mas {e}"))?
            } else {
                false
            };
            Ok(json!({ "file": file.display().to_string(), "replaced": count, "line": line, "saved": saved }))
        }
        "editor_type" => {
            let form = crate::codewindow::code_form(ui).ok_or("a janela de código não está aberta (open_code)")?;
            // O agente digita mesmo no fonte travado para o usuário (a IDE aberta por ele).
            crate::codewindow::as_agent(ui, |ui| ui.text_input(form, arg(args, "text")));
            Ok(crate::codewindow::editor_state(ui))
        }
        "editor_key" => {
            let form = crate::codewindow::code_form(ui).ok_or("a janela de código não está aberta (open_code)")?;
            let (modifiers, key) = aylis_core::parse_shortcut(arg(args, "key")).ok_or("tecla inválida")?;
            let event = aylis_core::KeyEvent { key, modifiers, ..Default::default() };
            crate::codewindow::as_agent(ui, |ui| {
                ui.key_down(form, event);
                ui.key_up(form, event);
            });
            Ok(crate::codewindow::editor_state(ui))
        }
        "editor_hover" => {
            let line = args.get("line").and_then(Value::as_u64).unwrap_or(1) as usize;
            let column = args.get("column").and_then(Value::as_u64).unwrap_or(1) as usize;
            if !crate::codewindow::hover_at(ui, line, column) {
                return Err("a janela de código não está aberta".into());
            }
            Ok(Value::String("pedido".into()))
        }
        "editor_state" => Ok(crate::codewindow::editor_state(ui)),
        "dialog_state" => {
            let form = top_dialog(ui).ok_or("nenhum diálogo aberto")?;
            Ok(dialog_json(ui, form))
        }
        "dialog_check" => {
            let form = automatable_dialog(ui)?;
            let text = arg(args, "text");
            let checked = args.get("checked").and_then(Value::as_bool).unwrap_or(true);
            let mut all = vec![form];
            let mut i = 0;
            while i < all.len() {
                all.extend(ui.children(all[i]).iter().copied());
                i += 1;
            }
            let id = all
                .into_iter()
                .find(|&c| ui.get::<aylis_controls::CheckBox>(c).is_some_and(|b| b.text.eq_ignore_ascii_case(text)))
                .ok_or_else(|| format!("o diálogo não tem a caixa '{text}'"))?;
            let _ = ui.set_prop(id, "checked", checked);
            Ok(dialog_json(ui, form))
        }
        "dialog_select" => {
            let form = automatable_dialog(ui)?;
            let list = args.get("list").cloned().unwrap_or(Value::Null);
            let item = args.get("item").cloned().ok_or("falta `item` (o texto ou o índice)")?;
            dialog_select(ui, form, &list, &item)?;
            Ok(match top_dialog(ui) {
                Some(f) if f == form => dialog_json(ui, f),
                _ => json!({ "closed": true }),
            })
        }
        "dialog_click" => {
            let form = automatable_dialog(ui)?;
            let id = dialog_button(ui, form, args.get("id").and_then(Value::as_u64), arg(args, "text"))?;
            if ui.control(id).is_some_and(|c| !c.enabled()) {
                return Err("o botão está desabilitado".into());
            }
            ui.click(id);
            Ok(match top_dialog(ui) {
                Some(f) if f == form => dialog_json(ui, f),
                _ => json!({ "closed": true }),
            })
        }
        "menu" => {
            // Pelo `id` de `ide_menus` ou pelo caminho (M10 do Tabernáculo).
            let id = match args.get("id").and_then(Value::as_u64) {
                Some(id) => menu_item_by_id(ui, id)?,
                None if arg(args, "path").is_empty() => return Err("informe `path` (o caminho, como ide_menus lista) ou `id`".into()),
                None => menu_item(ui, ids, arg(args, "path"))?,
            };
            if ui.get::<aylis_controls::MenuItem>(id).is_some_and(|m| !m.enabled) {
                return Err("o item está desabilitado".into());
            }
            ui.fire(id, "on_click", &aylis_core::EventArgs::None);
            Ok(json!({ "dialog": top_dialog(ui).map(|f| dialog_json(ui, f)) }))
        }
        "dialog_type" | "dialog_key" => {
            let form = automatable_dialog(ui)?;
            if name == "dialog_type" {
                ui.text_input(form, arg(args, "text"));
            } else {
                let (modifiers, key) = aylis_core::parse_shortcut(arg(args, "key")).ok_or("tecla inválida")?;
                let event = aylis_core::KeyEvent { key, modifiers, ..Default::default() };
                ui.key_down(form, event);
                ui.key_up(form, event);
            }
            Ok(match top_dialog(ui) {
                Some(f) if f == form => dialog_json(ui, f),
                _ => json!({ "closed": true }),
            })
        }
        "sources" => {
            let st = state.borrow();
            let p = st.project.as_ref().ok_or("abra um projeto antes (open_project)")?;
            let dir = p.code_dir();
            let list: Vec<String> = aylis_project::symbols::sources(p)
                .iter()
                .map(|f| f.strip_prefix(&dir).unwrap_or(f).to_string_lossy().replace('\\', "/"))
                .collect();
            Ok(json!({ "dir": dir.display().to_string(), "files": list }))
        }
        "usages" => {
            let project = state.borrow().project.clone().ok_or("abra um projeto antes (open_project)")?;
            let target = match (arg(args, "handler"), arg(args, "form"), arg(args, "component")) {
                (h, _, _) if !h.is_empty() => crate::usages::Target::Handler { name: h.to_string() },
                (_, form, component) if !form.is_empty() && !component.is_empty() => {
                    let entry = project.form(form).ok_or_else(|| format!("o projeto não tem o form '{form}'"))?;
                    let file = project.file(&entry.file);
                    let text = crate::projectsearch::open_forms(state).remove(&file).or_else(|| std::fs::read_to_string(&file).ok());
                    let layout: Value = text.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                    crate::usages::target_of(&layout, form, component)
                }
                _ => return Err("informe `form` e `component`, ou `handler`".into()),
            };
            let results = crate::usages::find(&project, &target, &crate::projectsearch::open_forms(state))?;
            let dir = project.dir();
            let code: Vec<Value> = results.text.iter().map(|h| json!({ "file": h.file.strip_prefix(&dir).unwrap_or(&h.file).to_string_lossy().replace('\\', "/"), "line": h.line + 1, "text": h.text.trim() })).collect();
            let forms: Vec<Value> = results.forms.iter().map(|h| json!({ "form": h.form, "component": h.component, "property": h.property, "value": h.value })).collect();
            Ok(json!({ "target": target.label(), "code": code, "forms": forms }))
        }
        "breakpoint" => {
            let file = code_file(state, arg(args, "file"))?;
            let line = args.get("line").and_then(Value::as_u64).filter(|&l| l > 0).ok_or("falta `line` (a partir de 1)")? as usize;
            let on = args.get("on").and_then(Value::as_bool).unwrap_or(true);
            if crate::debugger::breakpoints_of(state, &file).contains(&line) != on {
                crate::debugger::toggle_breakpoint(ui, state, &file, line);
            }
            Ok(json!({ "file": file.display().to_string(), "lines": crate::debugger::breakpoints_of(state, &file) }))
        }
        "run" => {
            crate::debugger::run(ui, state);
            Ok(Value::String(state.borrow().status.clone()))
        }
        "debug" => {
            restricted(state)?;
            crate::debugger::start(ui, state);
            Ok(Value::String(state.borrow().status.clone()))
        }
        "debug_command" => {
            use crate::debugger::Cmd;
            let cmd = match arg(args, "command") {
                "continue" => Cmd::Continue,
                "step_over" => Cmd::StepOver,
                "step_in" => Cmd::StepIn,
                "step_out" => Cmd::StepOut,
                "pause" => Cmd::Pause,
                "stop" => Cmd::Stop,
                "run_to" => {
                    let file = code_file(state, arg(args, "file"))?;
                    let line = args.get("line").and_then(Value::as_u64).ok_or("falta `line`")? as usize;
                    crate::debugger::run_to_cursor(ui, state, &file, line);
                    return Ok(Value::String(state.borrow().status.clone()));
                }
                other => return Err(format!("comando de depuração desconhecido: {other}")),
            };
            crate::debugger::command(ui, state, cmd);
            Ok(Value::String(state.borrow().status.clone()))
        }
        "debug_state" => Ok(crate::debugger::snapshot(state, Some(arg(args, "evaluate")))),
        "status" => {
            // As chamadas que passaram do prazo, ainda rodando ou com o resultado por ler (M12).
            let tasks = crate::mcp_tasks::list();
            let status = state.borrow().status.clone();
            // A versão da IDE junto, para relatar problemas.
            let version = env!("CARGO_PKG_VERSION");
            Ok(if tasks.as_array().is_some_and(|t| t.is_empty()) { json!({ "status": status, "version": version }) } else { json!({ "status": status, "version": version, "tasks": tasks }) })
        }
        "stop" => {
            crate::actions::stop(state);
            Ok(Value::String("parando".into()))
        }
        "output" => output_json(&state.borrow(), args),
        "ide_menus" => Ok(Value::Array(menu_items(ui, ids))),
        "new_project" => {
            let dir = std::path::PathBuf::from(arg(args, "dir"));
            let language = match arg(args, "language") {
                "" => aylis_project::Language::Rust,
                l => aylis_project::Language::from_name(l).ok_or_else(|| format!("linguagem desconhecida: {l}"))?,
            };
            let kind = match arg(args, "kind") {
                "" => aylis_project::ProjectKind::App,
                k => aylis_project::ProjectKind::parse(k).ok_or_else(|| format!("tipo de projeto desconhecido: {k} (app, console, service ou library)"))?,
            };
            std::fs::create_dir_all(&dir).map_err(|e| format!("não consegui criar {}: {e}", dir.display()))?;
            // `here`: o projeto direto em `dir`, que pode já ter outras coisas (o app dentro de um
            // repositório); sem ele, numa pasta nova `dir/<nome>`.
            let here = args.get("here").and_then(Value::as_bool).unwrap_or(false);
            let project = if here { aylis_project::create_at_kind(&dir, arg(args, "name"), language, kind)? } else { aylis_project::create_kind(&dir, arg(args, "name"), language, kind)? };
            // Criado aqui: confiável (um projeto que já existia não passa por este caminho).
            aylis_tools::trust::trust(&project.dir())?;
            // O guia para agentes, como no Novo projeto (marcado por padrão).
            let guide = if args.get("agent_guide").and_then(Value::as_bool).unwrap_or(true) {
                aylis_project::agents::write_guide(&project, crate::wizard::aylis_tool().as_deref())?
            } else {
                Vec::new()
            };
            crate::actions::open_recent(ui, state, ids, &project.path);
            let mut notes = vec!["Confiável nesta pasta: mover o projeto para outra pasta conta como projeto de fora (modo restrito até o usuário confiar). Para criar onde ele vai ficar, use `here`.".to_string()];
            if !guide.is_empty() {
                let names: Vec<String> = guide.iter().filter_map(|p| p.file_name().map(|n| n.to_string_lossy().to_string())).collect();
                notes.push(format!("Guia para agentes gravado: {} (leia o AGENTS.md: as regras do código deste projeto).", names.join(", ")));
            }
            // O gancho que impede gravar direto nos arquivos que a IDE guarda (com o MCP ligado).
            if project.dir().join(".claude").join("settings.local.json").is_file() {
                notes.push("Criado .claude/settings.local.json: o gancho que impede o agente de gravar direto nos arquivos que a IDE guarda (fora do git, pelo .claude/.gitignore).".into());
            }
            Ok(json!({ "project": project.name, "path": project.path.display().to_string(), "status": state.borrow().status, "notes": notes }))
        }
        "close_project" => {
            if crate::actions::close_project(ui, state) {
                Ok(Value::String("projeto fechado".into()))
            } else {
                // O que não está salvo (o relatório do Tabernáculo, M05: respondia "fechado").
                Err(format!("não fechou: {}. Salve com `save` (`all: true`) ou chame de novo para descartar.", state.borrow().status))
            }
        }
        "new_form" => {
            let form = arg(args, "name").to_string();
            let (folder, file) = (arg(args, "folder"), arg(args, "file"));
            if !folder.is_empty() && !file.is_empty() {
                return Err("use `folder` (a subpasta de forms/) ou `file` (o arquivo inteiro), não os dois".into());
            }
            if state.borrow().project.is_none() {
                return Err("abra um projeto antes (open_project)".into());
            }
            // `folder`: a subpasta de forms/ (M17 do Tabernáculo), como o "Novo form" da IDE.
            crate::actions::create_form(state, &form, args.get("data_module").and_then(Value::as_bool).unwrap_or(false), folder)?;
            // `file`: o arquivo (e a subpasta) do form, em vez do que sai do nome.
            if !file.is_empty() {
                crate::actions::move_form(state, &form, file)?;
            }
            crate::actions::open_project_form(state, &form);
            let path = state.borrow().project.as_ref().and_then(|p| p.form(&form).map(|f| f.file.clone())).unwrap_or_default();
            Ok(Value::String(format!("form {form} criado e aberto ({path})")))
        }
        "move_form" => {
            let form = arg(args, "name").to_string();
            Ok(Value::String(crate::actions::move_form(state, &form, arg(args, "file"))?))
        }
        "remove_form" => {
            let form = arg(args, "name").to_string();
            let mut st = state.borrow_mut();
            let project = st.project.as_mut().ok_or("abra um projeto antes (open_project)")?;
            project.remove_form(&form).and_then(|_| project.save())?;
            if let Some(i) = st.find_tab(&form) {
                st.close_tab(i);
            }
            Ok(Value::String(format!("form {form} removido do projeto")))
        }
        "rename_project" => {
            let name = arg(args, "name");
            let new_identifier = args.get("new_identifier").and_then(Value::as_bool).unwrap_or(false);
            let report = crate::actions::rename_project(ui, state, ids, name, new_identifier)?;
            Ok(json!({ "path": report.path.display().to_string(), "changed": report.changed, "kept": report.kept }))
        }
        "set_main_form" => {
            let form = arg(args, "name");
            if state.borrow().project.as_ref().and_then(|p| p.form(form)).is_none() {
                return Err(format!("o projeto não tem o form '{form}'"));
            }
            crate::actions::set_main_form(state, form);
            Ok(Value::String(state.borrow().status.clone()))
        }
        "project_settings" => {
            let st = state.borrow();
            let p = st.project.as_ref().ok_or("abra um projeto antes (open_project)")?;
            let mut v = serde_json::to_value(p).map_err(|e| e.to_string())?;
            v["path"] = Value::from(p.path.display().to_string());
            // As opções da IDE (não do projeto) que o `set_project_setting` muda com `ide.`.
            v["ide"] = ide_options(&st);
            Ok(v)
        }
        "set_project_setting" => {
            let key = arg(args, "key");
            if key.is_empty() {
                return Err("falta `key`".into());
            }
            let value = args.get("value").cloned().unwrap_or(Value::Null);
            if let Some(option) = key.strip_prefix("ide.") {
                return set_ide_option(state, option, &value);
            }
            let mut st = state.borrow_mut();
            let p = st.project.as_ref().ok_or("abra um projeto antes (open_project)")?;
            let with = |value: Value| -> Result<aylis_project::Project, String> {
                let mut v = serde_json::to_value(p).map_err(|e| e.to_string())?;
                let mut slot = &mut v;
                for part in key.split('.') {
                    if !slot.is_object() {
                        *slot = json!({});
                    }
                    slot = &mut slot[part];
                }
                *slot = value;
                serde_json::from_value(v).map_err(|e| format!("valor inválido para {key}: {e}"))
            };
            // O valor como veio; um texto que é JSON (`"\"Meu App\""`, `"[1,2]"`), também lido como
            // JSON: o agente manda das duas formas (conferência de 08/11).
            let parsed = value.as_str().and_then(|t| serde_json::from_str::<Value>(t).ok());
            let mut updated = match parsed {
                Some(parsed) if value.as_str().is_some_and(|t| t.trim_start().starts_with(['"', '[', '{'])) => with(parsed).or_else(|_| with(value.clone()))?,
                Some(parsed) => with(value.clone()).or_else(|_| with(parsed))?,
                None => with(value)?,
            };
            updated.path = p.path.clone();
            let language_changed = updated.language != p.language;
            updated.save()?;
            // Outra linguagem: o código dela em dia com o visual, e a situação com a nova (dizia
            // ainda "aberto (Free Pascal)" com o projeto em Rust).
            if language_changed {
                crate::codegen::generate(&updated)?;
                st.status = format!("Linguagem: {} (código em {}/)", updated.language.name(), updated.language.folder());
            } else {
                st.status = format!("{key} alterado e salvo");
            }
            st.project = Some(updated);
            Ok(Value::String(st.status.clone()))
        }
        "targets" => {
            let st = state.borrow();
            let list: Vec<Value> = aylis_tools::Target::ALL.iter().map(|t| json!({ "id": format!("{t:?}").to_lowercase(), "name": t.name(), "selected": *t == st.run_target })).collect();
            Ok(Value::Array(list))
        }
        "set_target" => {
            let target = target_of(arg(args, "target"))?;
            state.borrow_mut().run_target = target;
            Ok(Value::String(format!("alvo: {}", target.name())))
        }
        "build" => {
            restricted(state)?;
            crate::codewindow::save_all(ui);
            crate::jobs::build(state, args.get("release").and_then(Value::as_bool).unwrap_or(false));
            Ok(Value::String(state.borrow().status.clone()))
        }
        "run_without_debug" => {
            restricted(state)?;
            if args.get("coverage").and_then(Value::as_bool).unwrap_or(false) {
                // Pela ferramenta de cobertura da linguagem (o `coverage` lê as linhas depois).
                crate::actions::run_coverage(ui, state);
            } else if args.get("release").and_then(Value::as_bool).unwrap_or(false) {
                crate::actions::run_release(ui, state);
            } else {
                crate::actions::run_project(ui, state);
            }
            Ok(Value::String(state.borrow().status.clone()))
        }
        "publish" => {
            let target = match arg(args, "target") {
                "" => state.borrow().run_target,
                t => target_of(t)?,
            };
            let out_dir = Some(arg(args, "out_dir")).filter(|d| !d.is_empty()).map(std::path::PathBuf::from);
            restricted(state)?;
            crate::codewindow::save_all(ui);
            // As opções do diálogo Publicar (o pacote do Android e o instalador do Windows); a
            // senha da chave do Android não passa por aqui: vem do ambiente
            // (`AYLIS_KEYSTORE_PASSWORD`), ou sai com a chave de depuração.
            let flag = |key: &str| args.get(key).and_then(Value::as_bool).unwrap_or(false);
            let abis = args.get("abis").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
            // `sign` false: o Windows sai sem assinar desta vez (o certificado é o das Opções).
            let unsigned = args.get("sign").and_then(Value::as_bool) == Some(false);
            let extras = crate::jobs::PublishExtras { bundle: flag("bundle"), installer: flag("installer"), key_password: None, abis, unsigned };
            crate::jobs::publish_with(state, target, out_dir, extras);
            Ok(Value::String(state.borrow().status.clone()))
        }
        "undo" | "redo" => {
            let mut st = state.borrow_mut();
            let done = if name == "undo" { st.doc.undo() } else { st.doc.redo() };
            Ok(Value::String(if done { format!("{name} feito") } else { "nada a fazer".into() }))
        }
        "select" => {
            let names: Vec<String> = args.get("components").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
            let found = names.iter().map(|n| component(state, n)).collect::<Result<Vec<_>, _>>()?;
            // Fora do modo ao vivo, a seleção é do usuário: o agente só confere os nomes.
            if !state.borrow().mcp_live {
                return Ok(Value::String(format!("{} achado(s); com ide.mcp_live desligado a seleção da IDE não muda", names.len())));
            }
            state.borrow_mut().doc.select_many(found);
            Ok(Value::String(format!("{} selecionado(s)", names.len())))
        }
        "debug_variables" => {
            let reference = args.get("reference").and_then(Value::as_i64).filter(|r| *r > 0).ok_or("falta `reference` (o de uma variável com campos)")?;
            let vars = crate::debugger::children(state, reference)?;
            Ok(Value::Array(vars.iter().take(500).map(|v| json!({ "name": v.name, "value": v.value, "type": v.kind, "reference": v.children })).collect()))
        }
        "debug_frame" => {
            let index = args.get("index").and_then(Value::as_u64).ok_or("falta `index`")? as usize;
            crate::debugger::select_frame(ui, state, index)?;
            Ok(crate::debugger::snapshot(state, None))
        }
        "breakpoint_condition" => {
            let file = code_file(state, arg(args, "file"))?;
            let line = args.get("line").and_then(Value::as_u64).filter(|&l| l > 0).ok_or("falta `line` (a partir de 1)")? as usize;
            crate::debugger::set_condition(ui, state, &file, line, arg(args, "condition"), arg(args, "hits"));
            Ok(json!({ "file": file.display().to_string(), "line": line, "condition": crate::debugger::condition_of(state, &file, line) }))
        }
        // Frame, tema, traduções, ícone, verificação e testes (M18 e M19 do Tabernáculo).
        _ => crate::mcp_project::run(ui, state, ids, name, args).unwrap_or_else(|| Err(format!("ferramenta desconhecida: {name}"))),
    }
}

/// As opções da IDE que valem pelo MCP (`ide.<chave>` no `set_project_setting`).
fn ide_options(st: &crate::state::State) -> Value {
    let mut options = serde_json::Map::new();
    options.insert(MCP_LIVE_OPTION.into(), Value::Bool(st.mcp_live));
    options.insert(aylis_tools::settings::MCP_HEADLESS.into(), Value::Bool(aylis_tools::settings::mcp_headless()));
    options.insert(crate::actions::BACKDROP_OPTION.into(), Value::from(st.backdrop.name()));
    Value::Object(options)
}

/// `set_project_setting` com `ide.<chave>`: uma opção da IDE (as mesmas das Opções → MCP).
fn set_ide_option(state: &Shared, option: &str, value: &Value) -> Result<Value, String> {
    // A única que não é de ligar e desligar.
    if option == crate::actions::BACKDROP_OPTION {
        let backdrop = value.as_str().and_then(crate::surface::Backdrop::from_name).ok_or_else(|| format!("ide.{option}: use checker, white ou black"))?;
        crate::actions::set_backdrop(state, backdrop);
        return Ok(Value::String(format!("ide.{option}: {}", backdrop.name())));
    }
    let on = match value {
        Value::Bool(b) => *b,
        Value::String(t) => match t.trim().to_ascii_lowercase().as_str() {
            "true" | "on" | "1" | "sim" => true,
            "false" | "off" | "0" | "não" | "nao" => false,
            _ => return Err(format!("ide.{option}: use true ou false")),
        },
        _ => return Err(format!("ide.{option}: use true ou false")),
    };
    match option {
        MCP_LIVE_OPTION => set_live(state, on),
        aylis_tools::settings::MCP_HEADLESS => aylis_tools::settings::set_flag(aylis_tools::settings::MCP_HEADLESS, on)?,
        _ => return Err(format!("a IDE não tem a opção '{option}' (as que valem: ide.{MCP_LIVE_OPTION}, ide.{}, ide.{})", aylis_tools::settings::MCP_HEADLESS, crate::actions::BACKDROP_OPTION)),
    }
    let text = format!("ide.{option}: {on}");
    state.borrow_mut().status = text.clone();
    Ok(Value::String(text))
}

/// `output`: as últimas linhas do histórico das mensagens, cada uma com a origem e o nível
/// (M20 do Tabernáculo: vinha o texto puro, com a compilação e o programa misturados, e era
/// limpo ao sair do projeto). Sem `previous`, só as da última execução, como o painel.
pub fn output_json(st: &crate::state::State, args: &Value) -> Result<Value, String> {
    let n = args.get("lines").and_then(Value::as_u64).unwrap_or(50) as usize;
    let source = match arg(args, "source") {
        "" | "all" => None,
        s @ ("build" | "program") => Some(s),
        other => return Err(format!("`source` é all, build ou program (recebido \"{other}\")")),
    };
    let levels: &[&str] = match arg(args, "level") {
        "" | "all" => &[],
        "warning" => &["warning", "error"],
        "error" => &["error"],
        other => return Err(format!("`level` é all, warning ou error (recebido \"{other}\")")),
    };
    let previous = args.get("previous").and_then(Value::as_bool).unwrap_or(false);
    let picked: Vec<&crate::jobs::HistoryLine> = st
        .history
        .iter()
        .filter(|l| previous || l.run == st.run_number)
        .filter(|l| source.is_none_or(|s| l.source() == s))
        .filter(|l| levels.is_empty() || levels.contains(&l.kind.level()))
        .collect();
    let lines: Vec<Value> = picked[picked.len().saturating_sub(n)..]
        .iter()
        .map(|l| {
            let mut v = json!({ "source": l.source(), "level": l.kind.level(), "text": l.text });
            if previous {
                v["run"] = json!(l.run);
                v["project"] = json!(l.project);
            }
            v
        })
        .collect();
    Ok(json!({ "lines": lines, "matching": picked.len(), "run": st.run_number }))
}

/// Compilar, executar, publicar e testar num projeto em modo restrito: o erro, para o agente
/// dizer ao usuário (a confiança é só dele, pelo diálogo da IDE; o MCP não confirma).
pub(crate) fn restricted(state: &Shared) -> Result<(), String> {
    if state.borrow().restricted {
        return Err("o projeto está em modo restrito (não foi criado nem confiado nesta pasta; um projeto movido de pasta também conta como de fora): compilar, executar e publicar ficam desligados até o usuário confiar nele na IDE (o diálogo \"Confiar neste projeto?\" ou Projeto → Opções do projeto → Confiar neste projeto). Peça isso ao usuário; o MCP não confirma.".into());
    }
    Ok(())
}

#[cfg(test)]
mod image_tests {
    /// A captura do app chega em base64 e a comparação a lê de volta.
    #[test]
    fn base64_round_trips() {
        for bytes in [vec![], vec![1u8], vec![1, 2], vec![1, 2, 3], (0..=255u8).collect::<Vec<_>>()] {
            assert_eq!(super::unbase64(&super::base64(&bytes)).unwrap(), bytes);
        }
    }
}
#[cfg(test)]
mod wait_tests {
    use super::*;

    /// `max_wait` acima do prazo do cliente MCP perdia a resposta (relatório do RTSPlayer de
    /// 13/11, item 9): fica no máximo em `MAX_WAIT`.
    #[test]
    fn max_wait_stays_within_the_client_deadline() {
        assert_eq!(args_wait(&serde_json::json!({})), 45);
        assert_eq!(args_wait(&serde_json::json!({ "max_wait": 20 })), 20);
        assert_eq!(args_wait(&serde_json::json!({ "max_wait": 200 })), MAX_WAIT);
    }

    /// O `set_property` de um evento aceita o nome em JSON (`"\"btn_click\""`, como a descrição
    /// da ferramenta diz) e o texto puro; vazio e `null` desligam.
    #[test]
    fn the_event_handler_comes_as_json_or_as_plain_text() {
        use serde_json::json;
        assert_eq!(event_value(json!("\"btn_click\"")), json!("btn_click"));
        assert_eq!(event_value(json!(" \"btn_click\" ")), json!("btn_click"));
        assert_eq!(event_value(json!("btn_click")), json!("btn_click"));
        for off in [json!(""), json!("null"), json!("\"\""), json!("\"null\""), Value::Null] {
            assert_eq!(event_value(off.clone()), Value::Null, "{off}");
        }
        // O que não é texto segue para o set_prop, que recusa com a mensagem dele.
        assert_eq!(event_value(json!(3)), json!(3));
    }
}
