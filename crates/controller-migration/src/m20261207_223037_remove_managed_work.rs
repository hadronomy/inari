use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // ADR-0050 removes Managed Work and Controller commands. Rows that name
        // them can no longer be read, so they leave with their tables.
        manager
            .get_connection()
            .execute_unprepared(
                "DROP TABLE agent_state_observations, managed_payloads, managed_work,
                 managed_work_preflights, commands;
             DELETE FROM publications
                 WHERE message_type IN ('agent.command.accepted', 'agent.command.rejected');
             DELETE FROM audit_events
                 WHERE resource_kind IN ('job', 'managed_work')
                    OR action IN ('job.created', 'job.cancellation_requested',
                                  'managed_work.submitted');
             DELETE FROM agent_verification_keys WHERE purpose = 'agent_state';
             ALTER TABLE agent_verification_keys
                 DROP CONSTRAINT agent_verification_keys_purpose_check;
             ALTER TABLE agent_verification_keys
                 ADD CONSTRAINT agent_verification_keys_purpose_check
                 CHECK (purpose = 'transport_identity');
             ALTER TABLE agents DROP COLUMN dispatch_key, DROP COLUMN controller_actions;",
            )
            .await?;
        Ok(())
    }
}
