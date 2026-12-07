use std::io::{self, Write};
use std::path::PathBuf;

use toml::Value;

use crate::config::Origin;
use crate::database::ControllerDatabase;
use crate::{AppError, AppResult, LoadedConfig};

// unknown_flags = "error" restores clap's strictness: usage parses unknown
// flag-like words as values by default, which suits wrapper CLIs, not this one.
#[derive(Debug, usage::Cli)]
#[usage(
    bin = "inari-server",
    version,
    about = "Inari managed device controller",
    unknown_flags = "error"
)]
pub struct Cli {
    #[usage(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, usage::Subcommands)]
enum Command {
    /// Sign an operator-approved Device authority bundle through OpenBao.
    Authority {
        #[usage(subcommand)]
        command: AuthorityCommand,
    },
    /// Inspect and validate the effective controller configuration.
    Config {
        #[usage(subcommand)]
        command: ConfigCommand,
    },
    /// Manage the controller database lifecycle.
    Database {
        #[usage(subcommand)]
        command: DatabaseCommand,
    },
}

#[derive(Debug, usage::Subcommands)]
enum AuthorityCommand {
    /// Create a signed bundle without replacing an existing output file.
    SignBundle {
        #[usage(long = "draft")]
        draft: PathBuf,
        #[usage(long = "approval")]
        approval: PathBuf,
        #[usage(long = "output")]
        output: PathBuf,
    },
}

#[derive(Debug, usage::Subcommands)]
enum DatabaseCommand {
    /// Apply all embedded PostgreSQL migrations and exit.
    Migrate,
    /// Report whether the controller schema is current and exit.
    Status,
}

#[derive(Debug, usage::Subcommands)]
enum ConfigCommand {
    /// Validate the complete layered configuration.
    Validate,
    /// Explain configuration sources, precedence, and secret handling.
    Explain,
    /// Print the effective configuration as TOML.
    PrintEffective {
        /// Include configured secret values. Never use this in support bundles or logs.
        ///
        /// `negate` gives the pair `--redact` / `--no-redact`. Redaction is on
        /// unless it is switched off explicitly, and the positive flag can only
        /// ever ask for the safe state.
        #[usage(long = "redact", negate = "--no-redact", default = "true")]
        redact: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommandOutcome {
    Serve,
    MigrateDatabase,
    DatabaseStatus,
    Complete,
    SignAuthorityBundle { draft: PathBuf, approval: PathBuf, output: PathBuf },
}

impl Cli {
    pub fn execute(self) -> AppResult<CommandOutcome> {
        let Some(command) = self.command else {
            return Ok(CommandOutcome::Serve);
        };
        match command {
            Command::Authority {
                command: AuthorityCommand::SignBundle { draft, approval, output },
            } => Ok(CommandOutcome::SignAuthorityBundle { draft, approval, output }),
            Command::Config { command } => {
                let loaded = LoadedConfig::load()?;
                match command {
                    ConfigCommand::Validate => {
                        write_stdout(&format!("Configuration is valid ({}).\n", loaded.origin))?;
                    },
                    ConfigCommand::Explain => write_stdout(&explanation(&loaded))?,
                    ConfigCommand::PrintEffective { redact } => {
                        if !redact {
                            write_output(
                                &mut io::stderr().lock(),
                                "WARNING: effective configuration output includes sensitive values; handle it as a secret.\n",
                            )?;
                        }
                        write_stdout(&format!("{}\n", effective_toml(&loaded, redact)?))?;
                    },
                }
                Ok(CommandOutcome::Complete)
            },
            Command::Database { command } => Ok(match command {
                DatabaseCommand::Migrate => CommandOutcome::MigrateDatabase,
                DatabaseCommand::Status => CommandOutcome::DatabaseStatus,
            }),
        }
    }
}

pub async fn migrate_database(loaded: &LoadedConfig) -> AppResult<()> {
    let database = ControllerDatabase::connect(&loaded.settings.database).await?;
    let report = database.migrate().await?;
    write_stdout(&format!(
        "Controller database migrations are current ({} applied, {} pending).\n",
        report.applied.len(),
        report.pending.len(),
    ))
}

pub async fn database_status(loaded: &LoadedConfig) -> AppResult<()> {
    let database = ControllerDatabase::connect(&loaded.settings.database).await?;
    let report = database.status().await?;
    if report.pending.is_empty() {
        return write_stdout("Controller database migrations are current.\n");
    }
    Err(AppError::internal(
        "database_migrations_pending",
        format!("{} controller database migration(s) are pending.", report.pending.len()),
    ))
}

/// Writes command output to stdout. A closed pipe or a full disk fails the
/// command; the output is the command's only result.
pub fn write_stdout(text: &str) -> AppResult<()> {
    write_output(&mut io::stdout().lock(), text)
}

fn write_output(stream: &mut impl Write, text: &str) -> AppResult<()> {
    stream
        .write_all(text.as_bytes())
        .and_then(|()| stream.flush())
        .map_err(|source| {
            AppError::internal("command_output", "The command output could not be written.")
                .with_source(source)
        })
}

fn explanation(loaded: &LoadedConfig) -> String {
    let mut lines = vec![
        format!("Effective configuration source: {}", loaded.origin),
        "Precedence (lowest to highest): built-in defaults, TOML files, INARI_SERVER_* environment variables.".to_owned(),
        "Secret-bearing output is redacted unless `config print-effective --no-redact` is used explicitly.".to_owned(),
        String::new(),
    ];

    // Read from the value `config` actually merged, not asserted here, so this
    // cannot describe a precedence the loader no longer implements.
    let provenance = loaded.provenance();
    let overridden = provenance.overrides();
    let total = provenance.all().len();

    if overridden.is_empty() {
        lines.push(format!("All {total} settings hold their built-in default."));
    } else {
        lines.push(format!("{} of {total} settings are overridden:", overridden.len()));
    }
    let width = overridden
        .iter()
        .map(|(key, _)| key.len())
        .max()
        .unwrap_or_default();
    for (key, origin) in overridden {
        // `config` reports the path it resolved, relative to the working
        // directory. Absolute reads the same whichever directory the command
        // ran from. Done here because `Origin` borrows and cannot allocate.
        let line = match origin {
            Origin::File(path) => {
                let shown = path.canonicalize();
                let shown = shown.as_deref().unwrap_or(path);
                format!("  {key:width$}  {}", shown.display())
            },
            Origin::Default | Origin::Environment | Origin::Unknown(_) => {
                format!("  {key:width$}  {origin}")
            },
        };
        lines.push(line);
    }
    lines.push(String::new());
    lines.join("\n")
}

fn effective_toml(loaded: &LoadedConfig, redact: bool) -> AppResult<String> {
    let mut value = Value::try_from(&loaded.settings).map_err(|source| {
        AppError::internal(
            "effective_config_serialization",
            "The effective configuration could not be serialized.",
        )
        .with_source(source)
    })?;
    let mut resolved_secrets = toml::map::Map::new();
    for (name, path) in resolved_secret_files(loaded) {
        let secret = if redact {
            "<redacted>".to_owned()
        } else {
            std::fs::read_to_string(path)
                .map_err(|source| {
                    AppError::internal(
                        "effective_config_secret",
                        format!("The resolved secret {name:?} could not be read."),
                    )
                    .with_source(source)
                })?
                .trim()
                .to_owned()
        };
        resolved_secrets.insert(name.to_owned(), Value::String(secret));
    }
    if !resolved_secrets.is_empty() {
        value
            .as_table_mut()
            .expect("serialized application configuration must be a TOML table")
            .insert("resolved_secrets".into(), Value::Table(resolved_secrets));
    }
    toml::to_string_pretty(&value).map_err(|source| {
        AppError::internal(
            "effective_config_serialization",
            "The effective configuration could not be rendered.",
        )
        .with_source(source)
    })
}

fn resolved_secret_files(loaded: &LoadedConfig) -> Vec<(&'static str, &std::path::Path)> {
    let settings = &loaded.settings;
    let mut files = Vec::with_capacity(3);
    if settings.managed_gateway.enabled || settings.identity.oidc.enabled {
        files.push(("database_url", settings.database.url_file.as_path()));
    }
    if settings.identity.oidc.enabled
        && let Some(path) = &settings
            .identity
            .oidc
            .client_secret_file
    {
        files.push(("oidc_client_secret", path.as_path()));
    }
    if settings
        .managed_gateway
        .certificate
        .mode
        == crate::config::ManagedGatewayCertificateMode::StepCa
        && let Some(path) = &settings
            .managed_gateway
            .certificate
            .step_ca_signing_key_file
    {
        files.push(("step_ca_provisioner_key", path.as_path()));
    }
    if settings
        .managed_gateway
        .dispatch
        .enabled
        && let Some(path) = &settings
            .managed_gateway
            .dispatch
            .signing_key_file
    {
        files.push(("managed_dispatch_key", path.as_path()));
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    fn argv<'a>(words: &'a [&'a str]) -> Vec<&'a OsStr> {
        words.iter().map(OsStr::new).collect()
    }

    fn print_effective_redaction(arguments: &[&str]) -> bool {
        let cli = Cli::try_parse_from(&argv(arguments)).expect("CLI arguments should parse");
        let Some(Command::Config { command: ConfigCommand::PrintEffective { redact } }) =
            cli.command
        else {
            panic!("arguments should select config print-effective");
        };
        redact
    }

    #[test]
    fn print_effective_redacts_by_default() {
        assert!(print_effective_redaction(&["inari-server", "config", "print-effective",]));
    }

    #[test]
    fn no_redact_disables_redaction() {
        assert!(!print_effective_redaction(&[
            "inari-server",
            "config",
            "print-effective",
            "--no-redact",
        ]));
    }

    // `negate` pairs --redact with --no-redact, so unlike the clap version the
    // positive flag exists. It can only ask for the state redaction already
    // defaults to, so the property worth protecting is unchanged: nothing but
    // --no-redact discloses secrets.
    #[test]
    fn the_positive_flag_can_only_ask_for_redaction() {
        assert!(print_effective_redaction(&[
            "inari-server",
            "config",
            "print-effective",
            "--redact"
        ]));
    }

    #[test]
    fn effective_configuration_is_redacted_by_default() {
        let mut loaded = LoadedConfig::default();
        loaded.settings.managed_gateway.enabled = true;
        let rendered = effective_toml(&loaded, true).expect("config should render");
        assert!(rendered.contains("<redacted>"));
        assert!(!rendered.contains("postgresql://"));
    }

    #[test]
    fn no_redact_resolves_secret_file_values() {
        let directory = tempfile::tempdir().expect("temporary directory should be created");
        let database_url = directory.path().join("database-url");
        std::fs::write(&database_url, "postgresql://secret@database/inari\n")
            .expect("test secret should be written");
        let mut loaded = LoadedConfig::default();
        loaded.settings.managed_gateway.enabled = true;
        loaded.settings.database.url_file = database_url;
        let rendered = effective_toml(&loaded, false).expect("config should render");
        assert!(rendered.contains("postgresql://secret@database/inari"));
    }
}
