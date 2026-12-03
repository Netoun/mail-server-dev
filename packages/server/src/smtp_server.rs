use crate::mail_handler::MailinHandler;
use crate::models::MailEvent;
use mailin_embedded::Server;
use std::net::TcpListener;
use std::path::PathBuf;
use tokio::{sync::broadcast, task};

pub struct SmtpServer {
    db_path: String,
    attachments_dir: PathBuf,
    sender: broadcast::Sender<MailEvent>,
}

impl SmtpServer {
    pub fn new(
        db_path: String,
        attachments_dir: PathBuf,
        sender: broadcast::Sender<MailEvent>,
    ) -> Self {
        Self {
            db_path,
            attachments_dir,
            sender,
        }
    }

    pub async fn run(&self) {
        let db_path = self.db_path.clone();
        let attachments_dir = self.attachments_dir.clone();
        let sender = self.sender.clone();
        let smtp_port = std::env::var("SMTP_PORT").unwrap_or_else(|_| "1025".to_string());
        task::spawn_blocking(move || {
            let handler = MailinHandler::new(db_path, sender).with_attachments_dir(attachments_dir);
            let mut server = Server::new(handler);
            let bind_addr = format!("0.0.0.0:{}", smtp_port);
            let listener = TcpListener::bind(&bind_addr).unwrap();
            server.with_name("example.com").with_tcp_listener(listener);
            crate::log::Logger::global().info(format!("SMTP server listening on {bind_addr}"));
            if let Err(e) = server.serve() {
                crate::log::Logger::global().error(format!("Error: {e}"));
            }
        })
        .await
        .unwrap();
    }
}
