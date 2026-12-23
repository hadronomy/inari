use chrono::Utc;
use controller_domain::GatewayRepository;
use controller_domain::protocol::{
    AgentId, AgentStatus, AgentSummary, DeviceSummary, OrganizationId, SiteId, SiteSummary,
};

use super::models::AgentPublicationList;
use crate::error::{AppError, AppResult};

pub(super) struct ManagedGatewayStore {
    repository: Option<GatewayRepository>,
}

impl ManagedGatewayStore {
    pub(super) fn new(repository: Option<GatewayRepository>) -> Self {
        Self { repository }
    }

    pub(super) const fn is_available(&self) -> bool {
        self.repository.is_some()
    }

    pub(super) fn repository(&self) -> AppResult<&GatewayRepository> {
        self.repository.as_ref().ok_or_else(|| {
            AppError::service_unavailable("Managed gateway persistence is not enabled.")
        })
    }

    pub(super) async fn sites(
        &self,
        organization_id: &OrganizationId,
    ) -> AppResult<Vec<SiteSummary>> {
        self.repository()?
            .sites(organization_id)
            .await
            .map_err(Into::into)
    }

    pub(super) async fn agents(
        &self,
        organization_id: &OrganizationId,
        site_id: Option<&SiteId>,
    ) -> AppResult<Vec<AgentSummary>> {
        self.repository()?
            .agents(organization_id, site_id)
            .await
            .map_err(Into::into)
    }

    pub(super) async fn devices(&self, agent_id: &AgentId) -> AppResult<Vec<DeviceSummary>> {
        self.repository()?
            .devices(agent_id)
            .await
            .map_err(Into::into)
    }

    pub(super) async fn record_publication(
        &self,
        agent_id: String,
        key: String,
        message: controller_domain::protocol::AgentPublication,
    ) -> AppResult<()> {
        self.repository()?
            .record_publication(&agent_id, &key, &message, Utc::now())
            .await?;
        Ok(())
    }

    pub(super) async fn list_publications(
        &self,
        agent_id: &str,
    ) -> AppResult<AgentPublicationList> {
        let publications = self
            .repository()?
            .publications(agent_id)
            .await?
            .into_iter()
            .map(|publication| controller_domain::protocol::StoredAgentPublication {
                key: publication.key,
                received_at: publication.received_at,
                message: publication.message,
            })
            .collect();
        Ok(AgentPublicationList { publications })
    }

    pub(super) async fn latest_status(&self, agent_id: &AgentId) -> AppResult<Option<AgentStatus>> {
        self.repository()?
            .latest_status(agent_id.as_str())
            .await
            .map(|status| {
                status.map(|status| AgentStatus {
                    agent_id: agent_id.clone(),
                    message_id: status.message_id,
                    received_at: status.received_at,
                    snapshot: status.snapshot,
                })
            })
            .map_err(AppError::from)
    }
}
