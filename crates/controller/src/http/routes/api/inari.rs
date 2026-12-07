use axum::extract::{Extension, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use axum_extra::TypedHeader;
use axum_extra::headers::Authorization;
use axum_extra::headers::authorization::Bearer;
use controller_domain::audit::{AuditContext, AuditEvent};
use controller_domain::onboarding::InvitationId;
use controller_domain::protocol::{
    AgentDetail, AgentId, AgentSummary, DeviceSummary, EnrollmentRequest, EnrollmentResponse,
    OrganizationWorkloadScope, SiteId, SiteSummary, WorkloadInventory,
};
use controller_web::InvitationPreview;
use tower_http::request_id::RequestId;

use super::extract::{ApiJson, ApiPath, ApiQuery};
use crate::error::AppError;
use crate::identity::{Permission, Principal, WorkloadPrincipal};
use crate::state::AppState;

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/enrollments", post(enroll))
        .route("/invitations/{invitation_id}", get(preview_invitation))
        .route("/sites", get(list_sites))
        .route("/agents", get(list_agents))
        .route("/agents/{agent_id}", get(get_agent))
        .route("/agents/{agent_id}/credential-retirement", put(retire_agent_credentials))
        .route("/agents/{agent_id}/devices", get(list_devices))
        .route("/workload/inventory", get(get_workload_inventory))
        .route("/audit-events", get(list_audit_events))
}

async fn get_workload_inventory(
    principal: WorkloadPrincipal,
    State(state): State<AppState>,
) -> Result<Json<WorkloadInventory>, AppError> {
    principal.require("inventory:read")?;
    let identity = principal.identity();
    let scope = OrganizationWorkloadScope {
        database: identity.database.clone(),
        company_id: identity.company_id.clone(),
        organization_id: identity.organization_id.clone(),
    };
    let _permit = state.acquire_inari_api_permit().await?;
    state
        .managed_gateway()
        .workload_inventory(&scope)
        .await
        .map(Json)
}

async fn retire_agent_credentials(
    principal: Principal,
    State(state): State<AppState>,
    ApiPath(agent_id): ApiPath<AgentId>,
    request_id: Option<Extension<RequestId>>,
) -> Result<StatusCode, AppError> {
    principal.require(Permission::EnrollmentManage)?;
    let _permit = state.acquire_inari_api_permit().await?;
    let audit =
        AuditContext::new(principal.identity().actor_id.clone(), request_id_value(request_id));
    state
        .managed_gateway()
        .retire_agent_credentials(&agent_id, &audit)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, serde::Deserialize)]
struct AuditFilter {
    before: Option<i64>,
    #[serde(default = "default_audit_limit")]
    limit: u16,
}

const fn default_audit_limit() -> u16 {
    100
}

async fn list_audit_events(
    principal: Principal,
    State(state): State<AppState>,
    ApiQuery(filter): ApiQuery<AuditFilter>,
) -> Result<Json<Vec<AuditEvent>>, AppError> {
    principal.require(Permission::AuditRead)?;
    if filter.limit == 0 || filter.limit > 200 {
        return Err(AppError::bad_request("Audit event limit must be between 1 and 200."));
    }
    let _permit = state.acquire_inari_api_permit().await?;
    state
        .managed_gateway()
        .audit_events(filter.before, filter.limit)
        .await
        .map(Json)
}

async fn list_sites(
    principal: Principal,
    State(state): State<AppState>,
) -> Result<Json<Vec<SiteSummary>>, AppError> {
    principal.require(Permission::FleetRead)?;
    let _permit = state.acquire_inari_api_permit().await?;
    state
        .managed_gateway()
        .sites()
        .await
        .map(Json)
}

#[derive(Debug, serde::Deserialize)]
struct AgentFilter {
    site_id: Option<SiteId>,
}

async fn list_agents(
    principal: Principal,
    State(state): State<AppState>,
    ApiQuery(filter): ApiQuery<AgentFilter>,
) -> Result<Json<Vec<AgentSummary>>, AppError> {
    principal.require(Permission::FleetRead)?;
    let _permit = state.acquire_inari_api_permit().await?;
    state
        .managed_gateway()
        .agents(filter.site_id.as_ref())
        .await
        .map(Json)
}

async fn get_agent(
    principal: Principal,
    State(state): State<AppState>,
    ApiPath(agent_id): ApiPath<AgentId>,
) -> Result<Json<AgentDetail>, AppError> {
    principal.require(Permission::FleetRead)?;
    let _permit = state.acquire_inari_api_permit().await?;
    state
        .managed_gateway()
        .agent(&agent_id)
        .await
        .map(Json)
}

async fn list_devices(
    principal: Principal,
    State(state): State<AppState>,
    ApiPath(agent_id): ApiPath<AgentId>,
) -> Result<Json<Vec<DeviceSummary>>, AppError> {
    principal.require(Permission::FleetRead)?;
    let _permit = state.acquire_inari_api_permit().await?;
    state
        .managed_gateway()
        .devices(&agent_id)
        .await
        .map(Json)
}

fn request_id_value(request_id: Option<Extension<RequestId>>) -> Option<String> {
    request_id.and_then(|Extension(request_id)| {
        request_id
            .header_value()
            .to_str()
            .ok()
            .map(str::to_owned)
    })
}

async fn enroll(
    State(state): State<AppState>,
    authorization: Option<TypedHeader<Authorization<Bearer>>>,
    ApiJson(request): ApiJson<EnrollmentRequest>,
) -> Result<Json<EnrollmentResponse>, AppError> {
    let bearer_token = authorization
        .as_ref()
        .map(|TypedHeader(authorization)| authorization.token());
    state
        .managed_gateway()
        .enroll(bearer_token, request)
        .await
        .map(Json)
}

async fn preview_invitation(
    State(state): State<AppState>,
    ApiPath(invitation_id): ApiPath<InvitationId>,
) -> Result<Json<InvitationPreview>, AppError> {
    let onboarding = state.onboarding().ok_or_else(|| {
        AppError::service_unavailable("Managed gateway onboarding is not enabled.")
    })?;
    onboarding
        .invitation_preview(&invitation_id)
        .await
        .map(InvitationPreview::from)
        .map(Json)
        .map_err(Into::into)
}
