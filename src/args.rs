use crate::{
    aerocloud::{
        NEW_TOKEN_URL,
        types::{
            FileStatusV8, FileUnitV8, FluidSpeed, Id, ProjectStatus,
            ProjectV8Mode, ProjectV8Profile, SimulationQuality,
            SimulationQualityV8, SimulationStatusV8, SimulationsV6ListStatus,
            SimulationsV7ListStatus, SimulationsV8ListMetadata, YawAngle,
        },
    },
    config::{Config, Token},
};
use bytesize::ByteSize;
use clap::{
    CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum,
    builder::styling::{AnsiColor, Styles},
    parser::ValueSource,
};
use clap_complete::aot::Shell;
use clap_stdin::{FileOrStdin, MaybeStdin};
use reqwest::Url;
use std::{num::NonZeroUsize, path::PathBuf, time::Duration};

const STYLES: Styles = Styles::styled()
    .header(AnsiColor::Green.on_default().bold())
    .usage(AnsiColor::Green.on_default().bold())
    .placeholder(AnsiColor::Blue.on_default());

#[derive(Parser, Debug)]
#[command(version, about, long_about = None, styles = STYLES)]
pub struct Args {
    #[arg(
        short,
        long,
        env = "NF_DEBUG",
        help = "Increase logging for debugging"
    )]
    pub debug: bool,

    #[arg(
        short,
        long,
        env = "NF_LOG_TO_PATH",
        help = "Write logs to the given [PATH] instead of stderr"
    )]
    pub log_to_path: Option<PathBuf>,

    #[arg(
        short,
        long,
        env = "NF_JSON",
        help = "Output in JSON instead of human-friendly tables to allow external tools to integrate"
    )]
    pub json: bool,

    #[arg(
        short = 't',
        long,
        env = "NF_HTTP_TIMEOUT_SECS",
        default_value_t = 360,
        help = "Maximum amount in seconds to wait for HTTP responses to arrive"
    )]
    pub api_http_timeout_secs: u64,

    #[arg(
        long,
        env = "NF_FILE_UPLOAD_TIMEOUT_SECS",
        default_value_t = Duration::from_hours(6).as_secs(),
        help = "Maximum amount in seconds to wait for a single file upload to complete"
    )]
    pub file_upload_http_timeout_secs: u64,

    #[arg(
        long,
        env = "NF_FILE_UPLOAD_CONCURRENCY",
        default_value_t = NonZeroUsize::new(8).unwrap(),
        help = "How many small files to upload concurrently (see `--large-file-threshold`)"
    )]
    pub file_upload_concurrency: NonZeroUsize,

    #[arg(
        long,
        env = "NF_LARGE_FILE_UPLOAD_CONCURRENCY",
        default_value_t = NonZeroUsize::MIN,
        help = "How many large files to upload concurrently (see `--large-file-threshold`). Large files tend to saturate bandwidth, so uploading them concurrently rarely helps"
    )]
    pub large_file_upload_concurrency: NonZeroUsize,

    #[arg(
        long,
        env = "NF_LARGE_FILE_THRESHOLD",
        default_value_t = ByteSize::mib(64),
        help = "Files of this size or larger are considered large (e.g. `64MiB`, `1GB`)"
    )]
    pub large_file_threshold: ByteSize,

    #[arg(
        long,
        env = "NF_API_REQUEST_CONCURRENCY",
        default_value_t = NonZeroUsize::new(16).unwrap(),
        help = "How many API requests can be in-flight at the same time when creating models and simulations. Finalising models is not limited. Increasing this might hit API server rate-limiting."
    )]
    pub api_request_concurrency: NonZeroUsize,

    #[arg(
        short = 'H',
        long,
        value_name = "URI",
        env = "NF_HOSTNAME",
        help = "Host to connect to. When specified, it will take precedence over the one set in the config"
    )]
    pub hostname: Option<Url>,

    #[arg(
        long,
        env = "NF_AEROCLOUD_AUTH_TOKEN",
        value_name = "AEROCLOUD_AUTH_TOKEN",
        help = "AeroCloud auth token to use during requests. When specified, it will take precedence over the one set in config"
    )]
    pub aerocloud_auth_token: Option<Token>,

    /// Whether `aerocloud_auth_token` came from the command line or the env.
    #[arg(skip)]
    pub aerocloud_auth_token_source: Option<ValueSource>,

    #[arg(
        short,
        long,
        default_value_os_t = Config::default_path().expect("failed to determine default config dir"),
        value_name = "CONFIGPATH",
        env = "NF_CONFIGPATH",
        help = "Configuration file. When specified, it will take precedence over the default on this platform"
    )]
    pub config_path: PathBuf,

    #[arg(
        short,
        long,
        default_value_t = false,
        env = "NF_SKIP_UPDATE_CHECK",
        help = "Skip checking for latest version of this program."
    )]
    pub skip_update_check: bool,

    #[command(subcommand)]
    pub scope: Scope,
}

impl Args {
    /// Like [`Parser::parse`], also recording where some values came from.
    pub fn parse_with_sources() -> Self {
        let matches = Self::command().get_matches();
        let mut args =
            Self::from_arg_matches(&matches).unwrap_or_else(|err| err.exit());

        args.aerocloud_auth_token_source =
            matches.value_source("aerocloud_auth_token");

        args
    }

    /// Whether the command takes over the terminal with an interactive UI.
    pub const fn is_interactive_ui(&self) -> bool {
        matches!(
            self.scope,
            Scope::AeroCloud {
                command: AeroCloudScope::V7 {
                    command: AeroCloudV7Command::Batch { .. },
                    ..
                } | AeroCloudScope::V8 {
                    command: AeroCloudV8Command::Batch { .. },
                    ..
                }
            }
        )
    }

    pub const fn api_http_timeout(&self) -> Duration {
        Duration::from_secs(self.api_http_timeout_secs)
    }

    pub const fn file_upload_http_timeout(&self) -> Duration {
        Duration::from_secs(self.file_upload_http_timeout_secs)
    }
}

#[derive(Subcommand, Debug)]
pub enum Scope {
    Config {
        #[command(subcommand)]
        command: ConfigScope,
    },

    #[command(name = "aerocloud")]
    AeroCloud {
        #[command(subcommand)]
        command: AeroCloudScope,
    },

    #[command(
        about = "Generate completions for major shells (bash, elvish, fish, powershell, zsh)"
    )]
    GenerateCompletions { shell: Shell },

    #[command(about = "Generate man page")]
    GenerateManpage { dest: PathBuf },
}

#[derive(Subcommand, Debug)]
#[command(about = "Actions on AeroCloud")]
pub enum AeroCloudScope {
    #[command(about = "Get information about the current user")]
    CurrentUser,

    #[command(about = "Get information about the token in use")]
    CurrentToken,

    #[command(
        about = format!("Set a new auth token. Generate one here `{}`", NEW_TOKEN_URL)
    )]
    SetAuthToken {
        #[arg(value_name = "TOKEN", help = "Token to set in config")]
        token: MaybeStdin<Token>,
    },

    #[command(
        about = "Set the organisation AeroCloud v7 commands operate within by default"
    )]
    SetOrg {
        #[arg(
            value_name = "ORG_ID",
            help = "An organisation id from `nf aerocloud org list`"
        )]
        org_id: Id,
    },

    #[command(
        about = "Unset the default organisation, operating within your personal workspace"
    )]
    UnsetOrg,

    #[command(about = "Operate on organisations")]
    Org {
        #[command(subcommand)]
        command: AeroCloudOrgCommand,
    },

    #[command(about = "Operate on AeroCloud v6 (end-of-life, read-only)")]
    V6 {
        #[command(subcommand)]
        command: AeroCloudV6Command,
    },

    #[command(about = "Operate on AeroCloud v7")]
    V7 {
        #[arg(
            long,
            global = true,
            value_name = "ORG_ID",
            env = "NF_AEROCLOUD_ORG",
            help = "Operate within an organisation, from `nf aerocloud org list`, instead of your personal workspace. Takes precedence over the one set with `nf aerocloud set-org`"
        )]
        org: Option<Id>,

        #[arg(
            long,
            global = true,
            help = "Operate within your personal workspace, ignoring `--org` and the organisation set with `nf aerocloud set-org`"
        )]
        personal: bool,

        #[command(subcommand)]
        command: AeroCloudV7Command,
    },

    #[command(about = "Operate on AeroCloud v8")]
    V8 {
        #[arg(
            long,
            global = true,
            value_name = "ORG_ID",
            env = "NF_AEROCLOUD_ORG",
            help = "Operate within an organisation, from `nf aerocloud org list`, instead of your personal workspace. Takes precedence over the one set with `nf aerocloud set-org`"
        )]
        org: Option<Id>,

        #[arg(
            long,
            global = true,
            help = "Operate within your personal workspace, ignoring `--org` and the organisation set with `nf aerocloud set-org`"
        )]
        personal: bool,

        #[command(subcommand)]
        command: AeroCloudV8Command,
    },
}

#[derive(Subcommand, Debug)]
#[command(about = "Make changes to the config")]
pub enum ConfigScope {
    #[command(about = "Change the API hostname")]
    SetHostname {
        #[arg(value_name = "HOSTNAME", help = "Hostname to set in config")]
        hostname: Url,
    },

    #[command(about = "Unset a custom API hostname")]
    UnsetHostname,

    #[command(about = "Show the config")]
    Show,
}

#[derive(Subcommand, Debug)]
pub enum AeroCloudOrgCommand {
    #[command(about = "List organisations the current user is a member of")]
    List {
        #[arg(
            short = 'm',
            long,
            help = "Also show each organisation's members (ignored with `--json`)"
        )]
        members: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum AeroCloudV6Command {
    #[command(about = "List projects")]
    ListProjects {
        #[arg(short = 's', long, help = "Filter by project status")]
        status: Option<ProjectStatus>,
    },

    #[command(about = "List simulations")]
    ListSimulations {
        #[arg(help = "A project id from `nf aerocloud v6 list-projects`")]
        project_id: Id,

        #[arg(
            short = 'r',
            long,
            default_value = "false",
            help = "Display only completed simulations with their results"
        )]
        show_results: bool,

        #[arg(short = 't', long, help = "Filter by status")]
        status: Option<SimulationsV6ListStatus>,

        #[arg(short = 's', long, help = "Filter by fluid speed")]
        fluid_speed: Option<FluidSpeed>,

        #[arg(short = 'q', long, help = "Filter by quality")]
        quality: Option<SimulationQuality>,

        #[arg(short = 'y', long, help = "Filter by yaw angle")]
        yaw_angle: Option<YawAngle>,
    },

    #[command(about = "Delete simulations")]
    DeleteSimulations {
        #[arg(
            required = true,
            help = "A list of simulation ids from `nf aerocloud v6 list-simulations`"
        )]
        simulation_ids: Vec<Id>,
    },

    #[command(about = "Create a new project")]
    CreateProject {
        #[arg(help = "Name of the project")]
        name: String,

        #[arg(
            short = 'd',
            long,
            help = "An optional description for the project"
        )]
        description: Option<String>,
    },

    #[command(about = "Delete projects")]
    DeleteProjects {
        #[arg(
            required = true,
            help = "A project id from `nf aerocloud v6 list-projects`"
        )]
        project_ids: Vec<Id>,
    },
}

#[derive(Subcommand, Debug)]
pub enum AeroCloudV7Command {
    #[command(about = "List projects")]
    ListProjects {
        #[arg(short = 's', long, help = "Filter by project status")]
        status: Option<ProjectStatus>,
    },

    #[command(about = "List simulations")]
    ListSimulations {
        #[arg(help = "A project id from `nf aerocloud v7 list-projects`")]
        project_id: Id,

        #[arg(
            short = 'r',
            long,
            default_value = "false",
            help = "Display only completed simulations with their results"
        )]
        show_results: bool,

        #[arg(short = 't', long, help = "Filter by status")]
        status: Option<SimulationsV7ListStatus>,

        #[arg(short = 's', long, help = "Filter by fluid speed")]
        fluid_speed: Option<FluidSpeed>,

        #[arg(short = 'q', long, help = "Filter by quality")]
        quality: Option<SimulationQuality>,

        #[arg(short = 'y', long, help = "Filter by yaw angle")]
        yaw_angle: Option<YawAngle>,
    },

    #[command(about = "List reusable models")]
    ListReusableModels,

    #[command(about = "Create a new model")]
    CreateModel {
        #[arg(
            help = format!(r#"Path to file containing params (pass - for reading file from stdin).

Example:

```json
{}```
"#, include_str!("../examples/aerocloud/v7/create_model.json"))
        )]
        params: FileOrStdin,
    },

    #[command(about = "Create a new project")]
    CreateProject {
        #[arg(help = "Name of the project")]
        name: String,

        #[arg(
            short = 'd',
            long,
            help = "An optional description for the project"
        )]
        description: Option<String>,
    },

    #[command(about = "Delete simulations")]
    DeleteSimulations {
        #[arg(
            required = true,
            help = "A list of simulation ids from `nf aerocloud v7 list-simulations`"
        )]
        simulation_ids: Vec<Id>,
    },

    #[command(about = "Create a new simulation")]
    CreateSimulation {
        #[arg(
            short,
            long,
            help = "A model id from `nf aerocloud v7 create-model`. When set, it will have precedence over what is read from <PARAMS>"
        )]
        model_id: Option<Id>,

        #[arg(
            short,
            long,
            help = "A project id from `nf aerocloud v7 create-project`. When set, it will have precedence over what is read from <PARAMS>"
        )]
        project_id: Option<Id>,

        #[arg(
            help = format!(r#"Path to file containing params (pass - to read file from stdin).

Example:

```json
{}```
"#, include_str!("../examples/aerocloud/v7/create_simulation.json"))
        )]
        params: FileOrStdin,
    },

    #[command(about = "Wait for one or many simulations to succeed.")]
    WaitForSimulations {
        #[arg(
            required = true,
            help = "List of simulation ids from `nf aerocloud v7 list-simulations`"
        )]
        ids: Vec<Id>,
    },

    #[command(about = "Delete projects")]
    DeleteProjects {
        #[arg(required = true)]
        project_ids: Vec<Id>,
    },

    #[command(
        about = "Start an interactive UI to review and submit multiple simulations at once."
    )]
    Batch {
        #[arg(
            required = false,
            help = "Root dir with simulations, their models and params."
        )]
        root_dir: Option<PathBuf>,
    },
}

#[derive(Subcommand, Debug)]
pub enum AeroCloudV8Command {
    #[command(about = "Create a new project")]
    CreateProject {
        #[arg(help = "Name of the project")]
        name: String,

        #[arg(
            short = 'd',
            long,
            help = "An optional description for the project"
        )]
        description: Option<String>,

        #[arg(short = 'p', long, help = "What the project simulates")]
        profile: ProjectV8Profile,

        #[arg(
            short = 'm',
            long,
            help = "`exploration`: each simulation chooses its settings. `comparison`: simulations share the project's settings, see `--comparison-settings`"
        )]
        mode: ProjectV8Mode,

        #[arg(
            short = 'c',
            long,
            value_name = "PATH",
            help = format!(r#"Path to file containing the settings simulations run with (pass - to read file from stdin). Required in comparison mode, refused in exploration mode.

Cycling and automotive projects always use air and a ground; cycling also always uses wall functions and no tyre plinth.

Example:

```json
{}```
"#, include_str!("../examples/aerocloud/v8/comparison_settings.json"))
        )]
        comparison_settings: Option<FileOrStdin>,
    },

    #[command(about = "Delete projects without simulations")]
    DeleteProjects {
        #[arg(
            required = true,
            help = "A list of project ids from `nf aerocloud v8 list-projects`"
        )]
        project_ids: Vec<Id>,
    },

    #[command(about = "Delete simulations")]
    DeleteSimulations {
        #[arg(
            required = true,
            help = "A list of simulation ids from `nf aerocloud v8 list-simulations`"
        )]
        simulation_ids: Vec<Id>,
    },

    #[command(about = "Wait for one or many simulations to complete.")]
    WaitForSimulations {
        #[arg(
            required = true,
            help = "List of simulation ids from `nf aerocloud v8 list-simulations`"
        )]
        ids: Vec<Id>,
    },

    #[command(
        about = "Submit draft simulations: charges their credits and starts them"
    )]
    SubmitSimulations {
        #[arg(
            required = true,
            help = "A list of draft simulation ids from `nf aerocloud v8 create-simulation --draft`"
        )]
        simulation_ids: Vec<Id>,
    },

    #[command(about = "Delete files no simulation uses")]
    DeleteFiles {
        #[arg(
            required = true,
            help = "A list of file ids from `nf aerocloud v8 list-files`"
        )]
        file_ids: Vec<Id>,
    },

    #[command(about = "List projects")]
    ListProjects {
        #[arg(short = 's', long, help = "Filter by project status")]
        status: Option<ProjectStatus>,
    },

    #[command(about = "List simulations")]
    ListSimulations {
        #[arg(help = "A project id from `nf aerocloud v8 list-projects`")]
        project_id: Id,

        #[arg(
            short = 'r',
            long,
            default_value = "false",
            help = "Display only completed simulations with their results"
        )]
        show_results: bool,

        #[arg(
            long,
            value_enum,
            default_value_t = ResultsFrame::Wind,
            requires = "show_results",
            help = "Axes of the forces and moments in the results"
        )]
        frame: ResultsFrame,

        #[arg(short = 't', long, help = "Filter by status")]
        status: Option<SimulationStatusV8>,

        #[arg(short = 's', long, help = "Filter by fluid speed")]
        fluid_speed: Option<FluidSpeed>,

        #[arg(short = 'q', long, help = "Filter by quality")]
        quality: Option<SimulationQualityV8>,

        #[arg(
            short = 'y',
            long,
            allow_negative_numbers = true,
            help = "Only simulations with a fluid direction of this yaw, in degrees"
        )]
        yaw: Option<f64>,

        #[arg(
            short = 'p',
            long,
            allow_negative_numbers = true,
            help = "Only simulations with a fluid direction of this pitch, in degrees"
        )]
        pitch: Option<f64>,

        #[arg(
            short = 'm',
            long,
            help = "Only simulations whose metadata matches all the space-separated terms: `key` for having the key, `key:value` for the key set to the value. Double quotes keep spaces, as in `owner:\"Jane Doe\"`"
        )]
        metadata: Option<SimulationsV8ListMetadata>,
    },

    #[command(about = "List files")]
    ListFiles {
        #[arg(short = 's', long, help = "Filter by status")]
        status: Option<FileStatusV8>,

        #[arg(
            short = 'u',
            long,
            help = "Keep only the files no simulation uses (`true`), or only the used ones (`false`)"
        )]
        unused: Option<bool>,
    },

    #[command(
        about = "Upload a file (.obj, .stl or .jt) and wait for its parts to be found"
    )]
    CreateFile {
        #[arg(short = 'u', long, help = "The unit of the file's coordinates")]
        unit: FileUnitV8,

        #[arg(help = "Path to the file to upload")]
        path: PathBuf,
    },

    #[command(about = "Create a new simulation")]
    CreateSimulation {
        #[arg(
            short,
            long,
            help = "A project id from `nf aerocloud v8 list-projects`. When set, it will have precedence over what is read from <PARAMS>"
        )]
        project_id: Option<Id>,

        #[arg(
            short,
            long,
            help = "Create a draft: no credits are charged and the simulation doesn't start until submitted with `nf aerocloud v8 submit-simulations`"
        )]
        draft: bool,

        #[arg(
            help = format!(r#"Path to file containing params (pass - to read file from stdin).

`mode` must be the mode of the project. File and part ids come from `nf aerocloud v8 create-file`.

Example for a project in exploration mode, which chooses every setting:

```json
{}```

Example for a project in comparison mode, whose settings come from the project:

```json
{}```
"#,
                include_str!("../examples/aerocloud/v8/create_simulation_exploration.json"),
                include_str!("../examples/aerocloud/v8/create_simulation_comparison.json"),
            )
        )]
        params: FileOrStdin,
    },

    #[command(
        about = "Start an interactive UI to review and submit multiple simulations at once."
    )]
    Batch {
        #[arg(
            required = false,
            help = "Root dir with a dir per simulation, with its files and params."
        )]
        root_dir: Option<PathBuf>,
    },
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultsFrame {
    #[value(
        help = "Drag along the wind, side horizontal and normal to it, lift normal to both"
    )]
    Wind,
    #[value(help = "Along the axes of the model (x, y, z)")]
    Model,
}
