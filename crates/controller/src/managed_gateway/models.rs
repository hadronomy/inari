pub use controller_domain::protocol::{
    AgentPublicationList, CommandHistory, JobList, JobReceipt, JobRequest,
};

#[derive(Debug, Clone)]
pub(super) struct StoredControllerCommand {
    pub(super) agent_id: controller_domain::protocol::AgentId,
    pub(super) namespace: String,
    pub(super) command_id: controller_domain::protocol::JobId,
    pub(super) command: controller_domain::CommandContent,
}
