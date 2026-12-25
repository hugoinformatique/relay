//! Requêtes vers un service choisi par l'utilisateur : une connexion par requête, réponse bornée.

use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::body::Body;
use hyper::{Request, StatusCode, Uri, header};
use hyper_util::rt::TokioIo;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, RootCertStore};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;

const CONNECT_LIMIT: Duration = Duration::from_secs(8);
const ANSWER_LIMIT: usize = 1 << 20;

#[derive(Debug, thiserror::Error)]
pub enum Trouble {
    #[error("unreachable: {0}")]
    Unreachable(String),
    #[error("no answer in time")]
    TooSlow,
    #[error("unreadable answer: {0}")]
    Unreadable(String),
}

/// Sans chiffrement, seulement là où personne d'autre n'écoute : cette machine, le réseau local, Tailscale.
#[must_use]
pub fn stays_private(host: &str) -> bool {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            let [first, second, ..] = ip.octets();
            ip.is_loopback() || ip.is_private() || (first == 100 && (64..128).contains(&second))
        }
        // `fc00::/7` couvre aussi les adresses de Tailscale.
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || (ip.segments()[0] & 0xFE00) == 0xFC00,
        Err(_) => {
            let host = host.to_ascii_lowercase();
            // Un nom sans point ne se résout que sur le réseau local ou par Tailscale.
            !host.contains('.') || host.ends_with(".local") || host.ends_with(".ts.net")
        }
    }
}

fn tls() -> Result<TlsConnector, Trouble> {
    let mut roots = RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|error| Trouble::Unreachable(error.to_string()))?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(TlsConnector::from(Arc::new(config)))
}

async fn exchange<S>(
    stream: S,
    request: Request<Full<Bytes>>,
) -> Result<(StatusCode, Bytes), Trouble>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let lost = |error: hyper::Error| Trouble::Unreachable(error.to_string());
    let (mut sender, connection) =
        hyper::client::conn::http1::handshake(TokioIo::new(stream)).await.map_err(lost)?;
    let connection = tokio::spawn(connection);
    let response = sender.send_request(request).await.map_err(lost)?;
    let status = response.status();
    if response.body().size_hint().lower() > ANSWER_LIMIT as u64 {
        return Err(Trouble::Unreadable("answer too large".to_owned()));
    }
    let body = Limited::new(response.into_body(), ANSWER_LIMIT).collect().await;
    connection.abort();
    let body = body.map_err(|error| Trouble::Unreadable(error.to_string()))?;
    Ok((status, body.to_bytes()))
}

/// Envoie `body` en POST et rend la réponse, quel que soit son statut. Aucune redirection n'est suivie :
/// la clé ne part qu'à l'adresse choisie.
pub async fn post(
    url: &Uri,
    headers: &[(header::HeaderName, String)],
    body: Bytes,
    limit: Duration,
) -> Result<(StatusCode, Bytes), Trouble> {
    let refused = |error: &dyn std::fmt::Display| Trouble::Unreachable(error.to_string());
    let host = url.host().ok_or_else(|| Trouble::Unreachable("no host".to_owned()))?;
    let secure = url.scheme_str() == Some("https");
    let port = url.port_u16().unwrap_or(if secure { 443 } else { 80 });
    let authority = url.authority().map_or(host, |authority| authority.as_str());
    let mut request = Request::builder()
        .method("POST")
        .uri(url.path_and_query().map_or("/", |path| path.as_str()))
        .header(header::HOST, authority)
        .header(header::USER_AGENT, "relay-agent");
    for (name, value) in headers {
        request = request.header(name, value);
    }
    let request = request.body(Full::new(body)).map_err(|error| refused(&error))?;
    let bare = host.trim_start_matches('[').trim_end_matches(']').to_owned();
    let work = async {
        let dialing =
            tokio::time::timeout(CONNECT_LIMIT, TcpStream::connect((bare.as_str(), port)));
        let stream =
            dialing.await.map_err(|_| Trouble::TooSlow)?.map_err(|error| refused(&error))?;
        if secure {
            let name = ServerName::try_from(bare.clone()).map_err(|error| refused(&error))?;
            let stream = tls()?.connect(name, stream).await.map_err(|error| refused(&error))?;
            exchange(stream, request).await
        } else {
            exchange(stream, request).await
        }
    };
    tokio::time::timeout(limit, work).await.unwrap_or(Err(Trouble::TooSlow))
}

#[cfg(test)]
mod tests {
    use super::stays_private;

    #[test]
    fn plain_http_never_leaves_private_networks() {
        for host in ["127.0.0.1", "[::1]", "192.168.1.9", "10.0.0.2", "100.101.102.103"] {
            assert!(stays_private(host), "{host}");
        }
        for host in ["localhost", "studio", "studio.local", "studio.tail1234.ts.net", "[fd7a::1]"] {
            assert!(stays_private(host), "{host}");
        }
        for host in ["203.0.113.9", "100.128.0.1", "whisper.example.com", "[2001:db8::1]"] {
            assert!(!stays_private(host), "{host}");
        }
    }
}
