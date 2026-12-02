//! O [`HttpService`](aylis_core::platform::HttpService): GET sem travar a interface.
//!
//! - Fora do navegador: `ureq` (rustls, sem OpenSSL) em 4 threads de download (um mapa pede
//!   dezenas de blocos de uma vez; mais que isso só sobrecarrega o servidor).
//! - No navegador: o `fetch` do próprio navegador.

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::NativeHttp;
#[cfg(target_arch = "wasm32")]
pub(crate) use web::WebHttp;

type Done = Box<dyn FnOnce(Result<Vec<u8>, String>) + Send>;

/// O User-Agent do agente, que cada pedido troca pelo do app
/// ([`aylis_core::providers::http_user_agent`]: o nome e a versão do projeto). Servidores de
/// mapas pedem que o app se identifique; no navegador, quem manda é o próprio navegador.
#[cfg(not(target_arch = "wasm32"))]
const USER_AGENT: &str = concat!("aylis/", env!("CARGO_PKG_VERSION"), " (+https://github.com/e-rust/aylis)");

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::io::Read;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};

    use super::{Done, USER_AGENT};

    const WORKERS: usize = 4;
    /// Maior resposta aceita (64 MB).
    const MAX_BODY: u64 = 64 * 1024 * 1024;

    #[derive(Default)]
    pub(crate) struct NativeHttp {
        queue: Option<Sender<(String, Done)>>,
    }

    impl NativeHttp {
        fn sender(&mut self) -> &Sender<(String, Done)> {
            self.queue.get_or_insert_with(|| {
                let (tx, rx) = channel::<(String, Done)>();
                let rx = Arc::new(Mutex::new(rx));
                for i in 0..WORKERS {
                    let rx = rx.clone();
                    let _ = std::thread::Builder::new().name(format!("aylis-http-{i}")).spawn(move || worker(&rx));
                }
                tx
            })
        }
    }

    fn worker(rx: &Mutex<Receiver<(String, Done)>>) {
        let mut system_roots = aylis_core::providers::system_roots();
        let mut client = agent(system_roots);
        loop {
            let job = match rx.lock() {
                Ok(r) => r.recv(),
                Err(_) => return,
            };
            let Ok((url, done)) = job else { return };
            // O app ligou ou desligou as raízes do sistema depois do primeiro pedido.
            if aylis_core::providers::system_roots() != system_roots {
                system_roots = !system_roots;
                client = agent(system_roots);
            }
            done(fetch(&client, &url));
        }
    }

    /// O agente, com as raízes do sistema ([`aylis_core::providers::set_system_roots`]) ou as
    /// do Mozilla embutidas.
    fn agent(system_roots: bool) -> ureq::Agent {
        let tls = ureq::tls::TlsConfig::builder().root_certs(root_certs(system_roots)).build();
        ureq::Agent::config_builder().user_agent(USER_AGENT).tls_config(tls).build().into()
    }

    /// O verificador do sistema no Windows, no macOS e no Linux; no Android (lá ele exige o JNI)
    /// e no iOS ficam as raízes embutidas.
    fn root_certs(system_roots: bool) -> ureq::tls::RootCerts {
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        if system_roots {
            return ureq::tls::RootCerts::PlatformVerifier;
        }
        let _ = system_roots;
        ureq::tls::RootCerts::WebPki
    }

    fn fetch(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
        // O nome e a versão do app (`MeuApp/1.2.0`), ou o que ele pôs em execução.
        let agent_name = aylis_core::providers::http_user_agent();
        let response = agent.get(url).header("User-Agent", agent_name.as_str()).call().map_err(|e| e.to_string())?;
        let mut body = Vec::new();
        response.into_body().into_reader().take(MAX_BODY).read_to_end(&mut body).map_err(|e| e.to_string())?;
        Ok(body)
    }

    #[cfg(test)]
    pub(super) fn agent_for_test(system_roots: bool) -> ureq::Agent {
        agent(system_roots)
    }

    #[cfg(test)]
    pub(super) fn fetch_for_test(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, String> {
        fetch(agent, url)
    }

    impl aylis_core::platform::HttpService for NativeHttp {
        fn get(&mut self, url: &str, done: Done) {
            if let Err(e) = self.sender().send((url.to_string(), done)) {
                let (_, done) = e.0;
                done(Err("HTTP: sem threads de download".into()));
            }
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use wasm_bindgen::JsCast;

    use super::Done;

    pub(crate) struct WebHttp;

    async fn fetch(url: String) -> Result<Vec<u8>, String> {
        let window = web_sys::window().ok_or("sem window")?;
        let response = wasm_bindgen_futures::JsFuture::from(window.fetch_with_str(&url)).await.map_err(|e| format!("{e:?}"))?;
        let response: web_sys::Response = response.dyn_into().map_err(|_| "resposta")?;
        if !response.ok() {
            return Err(format!("HTTP {}", response.status()));
        }
        let buffer = wasm_bindgen_futures::JsFuture::from(response.array_buffer().map_err(|e| format!("{e:?}"))?).await.map_err(|e| format!("{e:?}"))?;
        Ok(js_sys::Uint8Array::new(&buffer).to_vec())
    }

    impl aylis_core::platform::HttpService for WebHttp {
        fn get(&mut self, url: &str, done: Done) {
            let url = url.to_string();
            wasm_bindgen_futures::spawn_local(async move { done(fetch(url).await) });
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    /// Com as raízes do sistema ligadas, o pedido chega ao TLS sem pânico (o `ureq` sem o
    /// verificador da plataforma entra em pânico ao montar o TLS), e a falha volta como erro.
    #[test]
    fn the_system_roots_switch_picks_the_platform_verifier() {
        let embedded = super::native::agent_for_test(false);
        assert!(matches!(embedded.config().tls_config().root_certs(), ureq::tls::RootCerts::WebPki));
        let system = super::native::agent_for_test(true);
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        assert!(matches!(system.config().tls_config().root_certs(), ureq::tls::RootCerts::PlatformVerifier));
        #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
        assert!(matches!(system.config().tls_config().root_certs(), ureq::tls::RootCerts::WebPki));
        // Um servidor que aceita a conexão e fecha: o TLS é montado e o aperto de mão falha.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || drop(listener.accept()));
        let result = super::native::fetch_for_test(&system, &format!("https://127.0.0.1:{port}/"));
        assert!(result.is_err(), "{result:?}");
        let _ = server.join();
    }
}
