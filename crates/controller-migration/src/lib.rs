#![forbid(unsafe_code)]

use sea_orm_migration::MigrationTrait;
pub use sea_orm_migration::MigratorTrait;

mod m20260712_223023_create_fleet;
mod m20260712_223024_create_enrollment;
mod m20260712_223026_create_gateway_data;
mod m20260712_223027_create_sessions;
mod m20260903_223028_create_managed_work;
mod m20260905_223029_protect_managed_payloads;
mod m20260906_223030_register_agent_verification_keys;
mod m20260906_223031_store_agent_state_observations;
mod m20261002_223032_retire_agent_verification_keys;
mod m20261003_223033_remove_agent_certificate;
mod m20261003_223034_atomic_enrollment;
mod m20261003_223035_router_admission;
mod m20261005_223036_project_device_inventory;
mod m20261207_223037_remove_managed_work;

pub struct Migrator;

#[sea_orm_migration::async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20260712_223023_create_fleet::Migration),
            Box::new(m20260712_223024_create_enrollment::Migration),
            Box::new(m20260712_223026_create_gateway_data::Migration),
            Box::new(m20260712_223027_create_sessions::Migration),
            Box::new(m20260903_223028_create_managed_work::Migration),
            Box::new(m20260905_223029_protect_managed_payloads::Migration),
            Box::new(m20260906_223030_register_agent_verification_keys::Migration),
            Box::new(m20260906_223031_store_agent_state_observations::Migration),
            Box::new(m20261002_223032_retire_agent_verification_keys::Migration),
            Box::new(m20261003_223033_remove_agent_certificate::Migration),
            Box::new(m20261003_223034_atomic_enrollment::Migration),
            Box::new(m20261003_223035_router_admission::Migration),
            Box::new(m20261005_223036_project_device_inventory::Migration),
            Box::new(m20261207_223037_remove_managed_work::Migration),
        ]
    }
}
