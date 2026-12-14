//! Os arquivos que registram um projeto de serviço (`kind: service`) no Linux e no macOS: a
//! unidade do systemd e o `.plist` do launchd. O executável grava no `--install`
//! (`aylis::service`), e a publicação põe uma cópia ao lado dele, para quem registra à mão.

use crate::{Project, ServiceStart};

/// A unidade do systemd (`/etc/systemd/system/<nome>.service`) que roda `exe`.
pub fn systemd_unit(project: &Project, exe: &str) -> String {
    let description = if project.service.description.trim().is_empty() { project.service_display_name().to_string() } else { project.service.description.trim().to_string() };
    let dir = std::path::Path::new(exe).parent().map(|d| d.display().to_string()).unwrap_or_else(|| "/".into());
    let wanted = if project.service.start == ServiceStart::Auto { "multi-user.target" } else { "default.target" };
    format!(
        "# Gerado pelo Aylis: o serviço {name}.\n\
         [Unit]\nDescription={description}\nAfter=network.target\n\n\
         [Service]\nType=simple\nExecStart=\"{exe}\"\nWorkingDirectory={dir}\nRestart=on-failure\n\
         # O on_stop do ServiceEvents roda com o SIGTERM do `systemctl stop`.\nKillSignal=SIGTERM\nTimeoutStopSec=30\n\n\
         [Install]\nWantedBy={wanted}\n",
        name = project.service_name(),
        description = one_line(&description),
    )
}

/// O `.plist` do launchd (`/Library/LaunchDaemons/<nome>.plist`) que roda `exe`.
pub fn launchd_plist(project: &Project, exe: &str) -> String {
    let auto = project.service.start == ServiceStart::Auto;
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n\
         \x20   <key>Label</key>\n    <string>{label}</string>\n\
         \x20   <key>ProgramArguments</key>\n    <array>\n        <string>{exe}</string>\n    </array>\n\
         \x20   <key>RunAtLoad</key>\n    <{auto}/>\n\
         \x20   <key>KeepAlive</key>\n    <dict>\n        <key>SuccessfulExit</key>\n        <false/>\n    </dict>\n\
         </dict>\n</plist>\n",
        label = xml(&project.service_name()),
        exe = xml(exe),
        auto = if auto { "true" } else { "false" },
    )
}

fn one_line(text: &str) -> String {
    text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
