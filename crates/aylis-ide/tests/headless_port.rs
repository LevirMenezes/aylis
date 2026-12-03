//! `aylis-ide --headless` sem `--mcp-stdio`: a IDE sem janela que a ponte do MCP abre com a opção
//! `mcp_headless`. Sobe de verdade, com as pastas do usuário num diretório temporário (o registro
//! das IDEs e o token não se misturam com os desta máquina): entra no registro marcada como sem
//! janela, com o servidor MCP numa porta, responde uma chamada (a foto do designer inclusive, pelo
//! Skia sem janela) e fecha quando a sessão que a abriu sai.
#![cfg(feature = "desktop")]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

/// O registro desta IDE (`<LOCALAPPDATA>/aylis/instances/<pid>.json`), quando o servidor MCP ligou.
fn registered(local: &Path, pid: u32) -> Option<Value> {
    let text = std::fs::read_to_string(local.join("aylis").join("instances").join(format!("{pid}.json"))).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    v["mcp_port"].as_u64().is_some().then_some(v)
}

#[test]
fn the_headless_ide_of_the_bridge_serves_mcp_and_ends_with_the_session() {
    let base = std::env::temp_dir().join(format!("aylis_ide_headless_port_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (local, roaming, home) = (base.join("Local"), base.join("Roaming"), base.join("Home"));
    std::fs::create_dir_all(&local).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&roaming).unwrap();
    // A sessão é deste teste (o pid na frente): viva enquanto ele roda.
    let session = format!("{}-teste", std::process::id());
    let mut child = std::process::Command::new(env!("CARGO_BIN_EXE_aylis-ide"))
        .arg("--headless")
        .env("LOCALAPPDATA", &local)
        .env("APPDATA", &roaming)
        // A configuração do cargo, as ferramentas e a pasta de compilação também ficam de fora.
        .env("USERPROFILE", &home)
        .env("HOME", &home)
        .env("CARGO_HOME", home.join(".cargo"))
        .env("AYLIS_IDE_MCP", "0")
        .env("AYLIS_IDE_MCP_SESSION", &session)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let pid = child.id();
    let finish = |child: &mut std::process::Child| {
        let _ = child.kill();
        let _ = child.wait();
    };

    let deadline = Instant::now() + Duration::from_secs(120);
    let instance = loop {
        if let Some(v) = registered(&local, pid) {
            break v;
        }
        if let Ok(Some(status)) = child.try_wait() {
            let mut err = String::new();
            let _ = std::io::Read::read_to_string(child.stderr.as_mut().unwrap(), &mut err);
            panic!("a IDE sem janela saiu antes de ficar pronta ({status}): {err}");
        }
        if Instant::now() > deadline {
            finish(&mut child);
            panic!("a IDE sem janela não entrou no registro em 120 s");
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    assert_eq!(instance["headless"], true, "{instance}");
    assert_eq!(instance["sessions"], json!([session]), "{instance}");

    // O token é o de sempre (o mcp.json da pasta do usuário), como na IDE com janela.
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(local.join("aylis").join("mcp.json")).unwrap()).unwrap();
    let access = aylis_tools::mcp::Access { port: instance["mcp_port"].as_u64().unwrap() as u16, token: saved["token"].as_str().unwrap().to_string() };
    let call = |name: &str, args: Value| -> Value {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": name, "arguments": args } }).to_string();
        let reply = aylis_tools::mcp::post(&access, &body).unwrap().unwrap();
        serde_json::from_str::<Value>(&reply).unwrap()["result"].clone()
    };
    let info = call("project_info", json!({}));
    assert_eq!(info["isError"], false, "{info}");
    let shot = call("designer_snapshot", json!({}));
    assert_eq!(shot["isError"], false, "{shot}");
    assert!(shot["content"].as_array().unwrap().iter().any(|c| c["type"] == "image"), "a foto do designer sem janela: {shot}");

    // A ponte sai (avisa a IDE): a IDE sem janela fecha e sai do registro.
    let bye = json!({ "jsonrpc": "2.0", "id": "session", "method": "aylis/session", "params": { "session": session, "connected": false } }).to_string();
    aylis_tools::mcp::post(&access, &bye).unwrap();
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            assert!(status.success(), "{status}");
            break;
        }
        if Instant::now() > deadline {
            finish(&mut child);
            panic!("a IDE sem janela não fechou em 30 s depois que a sessão saiu");
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let file: PathBuf = local.join("aylis").join("instances").join(format!("{pid}.json"));
    assert!(!file.exists(), "saiu do registro");
    let _ = std::fs::remove_dir_all(&base);
}
