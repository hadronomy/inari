use controller_domain::protocol::AgentPublication;
use zenoh::sample::SampleKind;

use super::ManagedGatewayController;
use crate::error::{AppError, AppResult};
use crate::shutdown::ShutdownCoordinator;
use crate::zenoh::CurrentSession;

impl ManagedGatewayController {
    pub async fn run_data_plane(self, shutdown: ShutdownCoordinator) -> AppResult<()> {
        tokio::try_join!(self.run_transport(shutdown.clone()), self.run_router_policy(shutdown))?;
        Ok(())
    }

    async fn run_router_policy(&self, shutdown: ShutdownCoordinator) -> AppResult<()> {
        if let Some(admission) = &self.inner.router_admission {
            admission.run(shutdown).await
        } else {
            shutdown.wait_for_shutdown().await;
            Ok(())
        }
    }

    async fn run_transport(&self, shutdown: ShutdownCoordinator) -> AppResult<()> {
        if !self.inner.config.enabled || !self.inner.zenoh_config.enabled {
            shutdown.wait_for_shutdown().await;
            return Ok(());
        }

        let mut sessions = self.inner.zenoh.subscribe_session();

        loop {
            let current = sessions.borrow_and_update().clone();
            let Some(session) = current else {
                tokio::select! {
                    _ = shutdown.wait_for_shutdown() => return Ok(()),
                    changed = sessions.changed() => {
                        if changed.is_err() {
                            return Err(AppError::service_unavailable(
                                "Zenoh session supervisor stopped.",
                            ));
                        }
                    },
                }
                continue;
            };
            let workers = self.run_session_workers(session);
            tokio::pin!(workers);
            tokio::select! {
                _ = shutdown.wait_for_shutdown() => return Ok(()),
                changed = sessions.changed() => {
                    if changed.is_err() {
                        return Err(AppError::service_unavailable(
                            "Zenoh session supervisor stopped.",
                        ));
                    }
                },
                result = &mut workers => {
                    if let Err(error) = result {
                        tracing::warn!(error = %error, "managed gateway Zenoh workers stopped");
                    }
                    sessions.changed().await.map_err(|_| {
                        AppError::service_unavailable("Zenoh session supervisor stopped.")
                    })?;
                },
            }
        }
    }

    async fn run_session_workers(&self, session: CurrentSession) -> AppResult<()> {
        let publications_key = self.publications_key()?;
        let publication_subscriber = session
            .session()
            .declare_subscriber(publications_key.as_str())
            .await
            .map_err(|source| {
                AppError::service_unavailable(format!(
                    "Failed to declare managed publication subscriber: {source}"
                ))
            })?;

        loop {
            let sample = publication_subscriber
                .recv_async()
                .await
                .map_err(|source| {
                    AppError::service_unavailable(format!(
                        "Managed publication subscriber stopped: {source}"
                    ))
                })?;
            if sample.kind() != SampleKind::Put {
                continue;
            }
            let key = sample.key_expr().as_str().to_owned();
            let bytes = sample.payload().to_bytes();
            match serde_json::from_slice::<AgentPublication>(bytes.as_ref()) {
                Ok(message) => {
                    if let Err(error) = self
                        .record_publication_from_key(&key, message)
                        .await
                    {
                        tracing::warn!(error = %error, key, "rejected agent publication");
                    }
                },
                Err(error) => {
                    tracing::debug!(error = %error, key, "ignored non-JSON agent publication");
                },
            }
        }
    }

    async fn record_publication_from_key(
        &self,
        key: &str,
        message: AgentPublication,
    ) -> AppResult<()> {
        let Some(agent_id) = self.agent_id_from_key(key) else {
            return Ok(());
        };
        self.inner
            .store
            .record_publication(agent_id, key.to_owned(), message)
            .await
    }
}
