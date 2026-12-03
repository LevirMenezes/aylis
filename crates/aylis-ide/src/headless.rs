//! `aylis-ide --headless --mcp-stdio`: a IDE sem janela, com o MCP no stdio (item 38, 1d). Um
//! agente (ou um roteiro fixo, como o `aylis-tool ide-script`) cria um projeto, põe componentes,
//! gera, compila, executa e comanda o app, testando a IDE de ponta a ponta como um usuário, na
//! CI inclusive.
//!
//! As mensagens são as do servidor MCP da IDE ([`crate::mcp`]), sem cópia: esta IDE liga o
//! servidor só para si (em `127.0.0.1`, numa porta livre, com um token novo que não sai do
//! processo) e cada linha do stdin vai para ele; a resposta volta no stdout, uma por linha. Ela
//! não entra no registro das IDEs abertas (a ponte `aylis-tool mcp` e o duplo clique não a acham)
//! e não abre a tela inicial, a recuperação nem a consulta de versão nova.
//!
//! O laço da interface é o daqui: roda o que as chamadas do MCP agendam, os timers e a bomba da
//! IDE ([`crate::actions::pump_with`]: as compilações, o app em execução), e termina quando o
//! stdin fecha e não há chamada em andamento.
//!
//! `aylis-ide --headless` (sem `--mcp-stdio`, [`run_mcp_port`]) é a IDE sem janela da ponte
//! `aylis-tool mcp` (a opção `mcp_headless`): o servidor MCP numa porta, com o token de sempre,
//! como a IDE com janela; entra no registro das IDEs (marcada como sem janela: o duplo clique não
//! manda projeto para ela) e termina quando a sessão que a abriu acaba (a ponte avisa ao sair, ou
//! o processo dela some).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::task::Wake;

use crate::app::Ide;

/// Acorda o laço (uma tarefa da IDE andou).
struct Flag(Arc<AtomicBool>);

impl Wake for Flag {
    fn wake(self: Arc<Self>) {
        self.0.store(true, Ordering::Release);
    }
}

/// Roda a IDE sem janela, com o MCP no stdin e no stdout, até o stdin fechar.
pub fn run_mcp_stdio(mut ide: Ide) -> Result<(), String> {
    // O servidor de sempre (ligado nas Opções) fica desligado: esta IDE só fala pelo stdio.
    if let Some(server) = ide.state.borrow_mut().mcp.take() {
        server.stop();
    }
    let renderer = aylis_skia::SkiaRenderer::new();
    ide.ui.services_mut().text = Some(Box::new(renderer.text_service()));
    let mut token = [0u8; 32];
    aylis_tools::random_bytes(&mut token)?;
    let token: String = token.iter().map(|b| format!("{b:02x}")).collect();
    let server = crate::mcp::start(ide.ui.poster(), 0, token.clone())?;
    let access = aylis_tools::mcp::Access { port: server.port(), token };

    // O stdin numa thread: cada linha vai ao servidor (que agenda a chamada nesta thread, a da
    // interface, e espera a resposta); a resposta sai no stdout.
    let closed = Arc::new(AtomicBool::new(false));
    let busy = Arc::new(AtomicUsize::new(0));
    let woke = Arc::new(AtomicBool::new(true));
    {
        let (closed, busy, woke) = (closed.clone(), busy.clone(), woke.clone());
        std::thread::spawn(move || {
            use std::io::{BufRead, Write};
            let stdin = std::io::stdin();
            for line in stdin.lock().lines() {
                let Ok(line) = line else { break };
                if line.trim().is_empty() {
                    continue;
                }
                busy.fetch_add(1, Ordering::AcqRel);
                woke.store(true, Ordering::Release);
                let reply = aylis_tools::mcp::post(&access, &line);
                busy.fetch_sub(1, Ordering::AcqRel);
                let mut out = std::io::stdout().lock();
                match reply {
                    Ok(Some(body)) => {
                        let _ = writeln!(out, "{}", body.trim_end());
                    }
                    Ok(None) => {}
                    // Um pedido (com `id`) sempre tem resposta, mesmo de erro.
                    Err(e) => {
                        if let Some(id) = serde_json::from_str::<serde_json::Value>(&line).ok().and_then(|v| v.get("id").cloned()) {
                            let _ = writeln!(out, "{}", serde_json::json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": e } }));
                        }
                    }
                }
                let _ = out.flush();
            }
            closed.store(true, Ordering::Release);
        });
    }

    run_loop(&mut ide, &woke, || busy.load(Ordering::Acquire) > 0, || closed.load(Ordering::Acquire) && busy.load(Ordering::Acquire) == 0);
    server.stop();
    Ok(())
}

/// O laço sem janela: o que as chamadas do MCP agendam, os timers e a bomba da IDE, até `done`.
/// `busy`: há chamada em andamento (o laço volta logo).
fn run_loop(ide: &mut Ide, woke: &Arc<AtomicBool>, busy: impl Fn() -> bool, mut done: impl FnMut() -> bool) {
    let waker = std::task::Waker::from(Arc::new(Flag(woke.clone())));
    let mut pump = crate::actions::pump_with(ide.state.clone(), ide.ids.clone(), waker);
    let started = std::time::Instant::now();
    ide.ui.layout();
    loop {
        if done() {
            break;
        }
        ide.ui.set_time(started.elapsed().as_secs_f64());
        let ran = ide.ui.process_posted();
        ide.ui.run_timers();
        pump(&mut ide.ui);
        ide.ui.layout();
        // Parado, dorme mais; com trabalho (uma chamada, uma tarefa que andou), volta logo.
        let active = ran > 0 || woke.swap(false, Ordering::AcqRel) || busy();
        std::thread::sleep(std::time::Duration::from_millis(if active { 2 } else { 20 }));
    }
}

/// Roda a IDE sem janela para a ponte do MCP: o servidor numa porta (a do `AYLIS_IDE_MCP`, ligado
/// ao montar a IDE, ou a padrão), no registro das IDEs, até não sobrar sessão de agente viva.
pub fn run_mcp_port(mut ide: Ide) -> Result<(), String> {
    // A foto do designer (`screenshot`, `designer_snapshot`) sai pelo Skia, sem janela.
    let renderer = aylis_skia::SkiaRenderer::new();
    ide.ui.services_mut().text = Some(Box::new(renderer.text_service()));
    if ide.state.borrow().mcp.is_none() {
        crate::actions::set_mcp(&mut ide.ui, &ide.state, true, 0, false);
    }
    if ide.state.borrow().mcp.is_none() {
        return Err(format!("o servidor MCP não ligou: {}", ide.state.borrow().status));
    }
    crate::instance::start(&mut ide.ui, &ide.state, &ide.ids, true);
    let woke = Arc::new(AtomicBool::new(true));
    // As sessões são conferidas a cada segundo (a ponte que sai avisa pelo `aylis/session`; a
    // encerrada à força, pelo processo que sumiu).
    let mut checked = std::time::Instant::now();
    run_loop(&mut ide, &woke, || false, || {
        if checked.elapsed() < std::time::Duration::from_secs(1) {
            return false;
        }
        checked = std::time::Instant::now();
        crate::instance::live_sessions().is_empty()
    });
    if let Some(server) = ide.state.borrow_mut().mcp.take() {
        server.stop();
    }
    crate::instance::stop();
    Ok(())
}
