use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::time::Duration;

use image::DynamicImage;
use ureq::tls::{TlsConfig, TlsProvider};

use crate::message::Message;

const MAX_THUMBNAIL_BYTES: usize = 4 * 1024 * 1024;

/// A single background worker downloads and decodes thumbnails. Requests are
/// tiny, so one thread is plenty and keeps memory use flat.
pub fn spawn_worker(tx: Sender<Message>) -> Sender<(String, String)> {
    let (request_tx, request_rx) = mpsc::channel::<(String, String)>();

    std::thread::spawn(move || {
        // rustls with the ring provider: no cmake/OpenSSL build dependency.
        #[allow(deprecated)] // ring provider is flagged for lacking post-quantum KEX
        let crypto = Arc::new(rustls::crypto::ring::default_provider());
        let tls = TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(crypto)
            .build();
        let config = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .user_agent("Mozilla/5.0 (X11; Linux x86_64) audiotube/0.1")
            .tls_config(tls)
            .build();
        let agent: ureq::Agent = config.into();

        while let Ok((id, url)) = request_rx.recv() {
            let result = fetch(&agent, &url);
            if tx.send(Message::ThumbDone { id, result }).is_err() {
                break;
            }
        }
    });

    request_tx
}

fn fetch(agent: &ureq::Agent, url: &str) -> Result<DynamicImage, String> {
    let mut response = agent
        .get(url)
        .call()
        .map_err(|e| format!("thumbnail download failed: {e}"))?;

    let bytes = response
        .body_mut()
        .read_to_vec()
        .map_err(|e| format!("thumbnail download failed: {e}"))?;

    if bytes.len() > MAX_THUMBNAIL_BYTES {
        return Err("thumbnail is too large".to_string());
    }

    image::load_from_memory(&bytes).map_err(|e| format!("thumbnail decode failed: {e}"))
}
