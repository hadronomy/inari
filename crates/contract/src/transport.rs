use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use iroh::endpoint::{BindError, Builder, InvalidSocketAddr, QuicTransportConfig, VarInt, presets};
use iroh::{Endpoint, RelayMode, SecretKey};
use rustls::crypto::{CryptoProvider, aws_lc_rs};

const KEEP_ALIVE: Duration = Duration::from_secs(1);
/// A peer that died without a goodbye looks alive for this long. Callers wait
/// longer than this for an answer, so they see the loss and not a deadline.
const MAX_SILENCE: Duration = Duration::from_secs(4);
const MAX_OPEN_REQUESTS: u32 = 8;
const CONNECTION_WINDOW: u32 = 256 * 1024;

#[derive(Debug, thiserror::Error)]
#[error("failed to bind the loopback endpoint")]
pub struct LoopbackError(#[source] Box<dyn std::error::Error + Send + Sync>);

impl From<InvalidSocketAddr> for LoopbackError {
    fn from(error: InvalidSocketAddr) -> Self {
        Self(error.into())
    }
}

impl From<BindError> for LoopbackError {
    fn from(error: BindError) -> Self {
        Self(error.into())
    }
}

/// Binds an endpoint that only processes on this host can reach.
///
/// It has no relay and no address lookup, so a peer needs its address and its
/// key. It speaks only X25519MLKEM768, so a peer without a post-quantum key
/// exchange cannot connect. Both ends of a local connection use this function,
/// which keeps their timeouts and limits equal.
pub async fn loopback_endpoint(key: SecretKey) -> Result<Endpoint, LoopbackError> {
    Ok(builder(key, post_quantum_provider())?
        .bind()
        .await?)
}

fn builder(key: SecretKey, provider: CryptoProvider) -> Result<Builder, InvalidSocketAddr> {
    let transport = QuicTransportConfig::builder()
        .max_concurrent_bidi_streams(VarInt::from_u32(MAX_OPEN_REQUESTS))
        // irpc opens only bidirectional streams.
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .receive_window(VarInt::from_u32(CONNECTION_WINDOW))
        .keep_alive_interval(KEEP_ALIVE)
        .max_idle_timeout(MAX_SILENCE.try_into().ok())
        .build();
    Endpoint::builder(presets::Empty)
        .crypto_provider(Arc::new(provider))
        .secret_key(key)
        .relay_mode(RelayMode::Disabled)
        .transport_config(transport)
        .clear_ip_transports()
        .bind_addr(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
}

fn post_quantum_provider() -> CryptoProvider {
    CryptoProvider {
        kx_groups: vec![aws_lc_rs::kx_group::X25519MLKEM768],
        ..aws_lc_rs::default_provider()
    }
}

#[cfg(test)]
mod tests {
    use iroh::EndpointAddr;

    use super::*;

    const ALPN: &[u8] = b"inari/test/1";

    fn address(endpoint: &Endpoint) -> EndpointAddr {
        let sockets = endpoint.bound_sockets();
        assert!(
            sockets
                .iter()
                .all(|socket| socket.ip().is_loopback()),
            "{sockets:?}"
        );
        sockets
            .into_iter()
            .fold(EndpointAddr::new(endpoint.id()), EndpointAddr::with_ip_addr)
    }

    async fn connects(client: Endpoint) -> bool {
        let agent = loopback_endpoint(SecretKey::generate())
            .await
            .unwrap();
        agent.set_alpns(vec![ALPN.to_vec()]);
        let address = address(&agent);
        let accept = tokio::spawn({
            let agent = agent.clone();
            async move {
                agent
                    .accept()
                    .await
                    .unwrap()
                    .await
                    .is_ok()
            }
        });
        let connected = client
            .connect(address, ALPN)
            .await
            .is_ok();
        assert_eq!(accept.await.unwrap(), connected);
        connected
    }

    #[tokio::test]
    async fn connects_two_post_quantum_endpoints() {
        let client = loopback_endpoint(SecretKey::generate())
            .await
            .unwrap();
        assert!(connects(client).await);
    }

    #[tokio::test]
    async fn refuses_a_classical_key_exchange() {
        let classical = CryptoProvider {
            kx_groups: vec![aws_lc_rs::kx_group::X25519],
            ..aws_lc_rs::default_provider()
        };
        let client = builder(SecretKey::generate(), classical)
            .unwrap()
            .bind()
            .await
            .unwrap();
        assert!(!connects(client).await);
    }
}
