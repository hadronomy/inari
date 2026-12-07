"""Remove Controller commands, managed dispatch, and Agent State commits."""

from alembic import op
import sqlalchemy as sa


revision = "20261207_0020"
down_revision = "20261008_0019"
branch_labels = None
depends_on = None


def upgrade() -> None:
    # Pending command replies and signed Print Job observations have no
    # Controller endpoint left, so they would wait in the outbox forever.
    op.execute("""
        DELETE FROM gateway_outbox
        WHERE message_type IN ('agent.command.accepted', 'agent.command.rejected')
           OR (
               message_type = 'agent.runtime.event'
               AND json_extract(payload_json, '$.event.resource_kind') = 'print_job'
           )
    """)
    # Earlier Agents wrote `command_id` and `job_id` on every runtime event and
    # error, even when null. The publication models now forbid both fields, so
    # a surviving row would fail validation on each flush and block the outbox.
    op.execute("""
        UPDATE gateway_outbox
        SET payload_json = json_remove(payload_json, '$.command_id', '$.job_id')
        WHERE message_type IN ('agent.runtime.event', 'agent.error')
          AND json_valid(payload_json)
    """)
    op.drop_column("gateway_outbox", "recipient_scope")
    op.drop_table("gateway_print_job_cursors")
    op.drop_table("gateway_managed_dispatch_state")
    op.drop_table("gateway_inbound_commands")


def downgrade() -> None:
    # Restores the empty structures only. The deleted rows do not come back.
    op.create_table(
        "gateway_inbound_commands",
        sa.Column("command_id", sa.String(), primary_key=True),
        sa.Column("message_id", sa.String(), nullable=False),
        sa.Column("sequence", sa.Integer()),
        sa.Column("dispatch_epoch", sa.Integer()),
        sa.Column("message_type", sa.String(), nullable=False),
        sa.Column("state", sa.String(), nullable=False),
        sa.Column("payload_json", sa.Text(), nullable=False),
        sa.Column("response_json", sa.Text()),
        sa.Column("error_code", sa.String()),
        sa.Column("error_detail", sa.Text()),
        sa.Column("job_id", sa.String()),
        sa.Column("received_at", sa.String(), nullable=False),
        sa.Column("updated_at", sa.String(), nullable=False),
    )
    op.execute("""
        CREATE INDEX idx_gateway_inbound_job_id
        ON gateway_inbound_commands (job_id, updated_at DESC)
    """)
    op.execute("""
        CREATE UNIQUE INDEX idx_gateway_inbound_sequence
        ON gateway_inbound_commands (sequence) WHERE sequence IS NOT NULL
    """)
    op.execute("""
        CREATE UNIQUE INDEX uq_gateway_inbound_dispatch_epoch_sequence
        ON gateway_inbound_commands (dispatch_epoch, sequence)
        WHERE dispatch_epoch IS NOT NULL
    """)
    op.execute("""
        CREATE INDEX idx_gateway_inbound_managed_work ON gateway_inbound_commands (
            json_extract(payload_json, '$.payload.managed_work_id')
        ) WHERE message_type = 'controller.command.dispatch_device_work'
    """)
    op.create_table(
        "gateway_managed_dispatch_state",
        sa.Column("id", sa.Integer(), primary_key=True),
        sa.Column("dispatch_epoch", sa.Integer(), nullable=False),
        sa.Column("last_sequence", sa.Integer(), nullable=False),
        sa.Column("updated_at", sa.String(), nullable=False),
        sa.CheckConstraint(
            "id = 1", name="ck_gateway_managed_dispatch_state_singleton"
        ),
        sa.CheckConstraint(
            "dispatch_epoch > 0 AND last_sequence >= 0",
            name="ck_gateway_managed_dispatch_state_position",
        ),
    )
    op.create_table(
        "gateway_print_job_cursors",
        sa.Column("recipient_scope", sa.Text(), primary_key=True),
        sa.Column("last_sequence", sa.Integer(), nullable=False),
        sa.CheckConstraint(
            "last_sequence BETWEEN 0 AND 9007199254740991",
            name="ck_gateway_print_job_cursor_sequence",
        ),
    )
    op.add_column("gateway_outbox", sa.Column("recipient_scope", sa.Text()))
