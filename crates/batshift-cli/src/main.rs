use anyhow::{bail, Context, Result};
use batshift_core::config::{BuildSection, IdentitySection, ProjectSection};
use batshift_core::{
    build_executable, inspect_executable, Architecture, BuildRequest, BuildSecrets,
    ExecutionMode, ProjectConfig, ScriptType,
};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};

#[derive(Debug, Parser)]
#[command(
    name = "batshift",
    version,
    about = "Compile Windows Batch and PowerShell scripts into fast, self-contained .exe binaries"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum CliScriptType {
    Batch,
    Powershell,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Initialize a new batshift.toml project and starter script
    Init {
        /// Target directory (defaults to current directory)
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// Project name (defaults to directory name)
        #[arg(long)]
        name: Option<String>,
        /// Script type
        #[arg(long, value_enum, default_value_t = CliScriptType::Batch)]
        script_type: CliScriptType,
        /// Overwrite existing batshift.toml
        #[arg(long)]
        force: bool,
    },
    /// Build a Windows .exe from a batshift.toml configuration
    Build {
        /// Path to batshift.toml
        #[arg(default_value = "batshift.toml")]
        config: PathBuf,
        /// Output .exe path
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Directory containing batshift-stub-*.exe binaries
        #[arg(long)]
        stub_dir: Option<PathBuf>,
        /// Password for AES-256-GCM payload encryption
        #[arg(long, env = "BATSHIFT_PASSWORD")]
        password: Option<String>,
        /// Password for .pfx Authenticode signing certificate
        #[arg(long, env = "BATSHIFT_PFX_PASSWORD")]
        pfx_password: Option<String>,
    },
    /// Inspect an existing .exe and print embedded BatShift metadata
    Inspect {
        /// Path to the .exe file to inspect
        exe: PathBuf,
        /// Print output as JSON
        #[arg(long)]
        json: bool,
        /// Password if the payload is password-protected
        #[arg(long, env = "BATSHIFT_PASSWORD")]
        password: Option<String>,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Init {
            dir,
            name,
            script_type,
            force,
        } => cmd_init(&dir, name.as_deref(), script_type, force),
        Commands::Build {
            config,
            output,
            stub_dir,
            password,
            pfx_password,
        } => cmd_build(&config, output.as_deref(), stub_dir.as_deref(), password, pfx_password),
        Commands::Inspect {
            exe,
            json,
            password,
        } => cmd_inspect(&exe, json, password.as_deref()),
    }
}

fn cmd_init(
    dir: &Path,
    name: Option<&str>,
    script_type: CliScriptType,
    force: bool,
) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    let toml_path = dir.join("batshift.toml");
    if toml_path.exists() && !force {
        bail!(
            "{} already exists (pass --force to overwrite)",
            toml_path.display()
        );
    }

    let project_name = name
        .map(|s| s.to_string())
        .or_else(|| {
            dir.canonicalize()
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        })
        .unwrap_or_else(|| "BatShiftApp".to_string());

    let (st, script_filename, starter_code) = match script_type {
        CliScriptType::Batch => (
            ScriptType::Batch,
            "main.bat",
            "@echo off\r\nsetlocal\r\necho Running %BATSHIFT_EXE%\r\necho Assets dir: %BATSHIFT_DIR%\r\n",
        ),
        CliScriptType::Powershell => (
            ScriptType::PowerShell,
            "main.ps1",
            "Write-Output \"Running $env:BATSHIFT_EXE\"\r\nWrite-Output \"Assets dir: $env:BATSHIFT_DIR\"\r\n",
        ),
    };

    let script_path = dir.join(script_filename);
    if !script_path.exists() || force {
        std::fs::write(&script_path, starter_code)?;
    }

    let cfg = ProjectConfig {
        project: ProjectSection {
            name: project_name.clone(),
            script: Some(PathBuf::from(script_filename)),
            inline_script: None,
            script_type: st,
        },
        build: BuildSection {
            output: Some(PathBuf::from(format!("{project_name}.exe"))),
            ..Default::default()
        },
        identity: IdentitySection {
            product_name: project_name.clone(),
            original_filename: format!("{project_name}.exe"),
            ..Default::default()
        },
        ..Default::default()
    };

    cfg.save(&toml_path)?;
    println!("Initialized BatShift project at {}", toml_path.display());
    println!("Starter script created at {}", script_path.display());
    Ok(())
}

fn stub_filename(mode: ExecutionMode) -> &'static str {
    match mode {
        ExecutionMode::Console => "batshift-stub-console.exe",
        ExecutionMode::Gui => "batshift-stub-gui.exe",
    }
}

fn locate_stub(
    mode: ExecutionMode,
    arch: Architecture,
    explicit_dir: Option<&Path>,
) -> Result<PathBuf> {
    let fname = stub_filename(mode);
    let mut search_dirs: Vec<PathBuf> = Vec::new();

    if let Some(dir) = explicit_dir {
        search_dirs.push(dir.join(arch.target_triple()));
        search_dirs.push(dir.to_path_buf());
    }
    if let Ok(env_dir) = std::env::var("BATSHIFT_STUB_DIR") {
        let p = PathBuf::from(env_dir);
        search_dirs.push(p.join(arch.target_triple()));
        search_dirs.push(p);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            search_dirs.push(parent.join("stubs").join(arch.target_triple()));
            search_dirs.push(parent.join("stubs"));
            search_dirs.push(parent.to_path_buf());

            // Walk upwards to find Cargo workspace target directories during development
            let mut cur = Some(parent);
            for _ in 0..5 {
                if let Some(dir) = cur {
                    search_dirs.push(dir.join("target").join(arch.target_triple()).join("release"));
                    search_dirs.push(dir.join("target").join("release"));
                    search_dirs.push(dir.join("target").join("debug"));
                    cur = dir.parent();
                }
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        search_dirs.push(cwd.join("target").join(arch.target_triple()).join("release"));
        search_dirs.push(cwd.join("target").join("release"));
        search_dirs.push(cwd.join("target").join("debug"));
    }

    for dir in &search_dirs {
        let candidate = dir.join(fname);
        if candidate.is_file() && batshift_core::pe::stub_matches_arch(&candidate, arch) {
            return Ok(candidate);
        }
    }

    bail!(
        "Could not locate {fname} for architecture {}. Build stubs with `cargo build --release --target {} -p batshift-stub` or pass --stub-dir.",
        arch.display_name(),
        arch.target_triple()
    )
}

fn cmd_build(
    config_path: &Path,
    output_override: Option<&Path>,
    stub_dir: Option<&Path>,
    password: Option<String>,
    pfx_password: Option<String>,
) -> Result<()> {
    let config_abs = config_path
        .canonicalize()
        .with_context(|| format!("Failed to locate config file: {}", config_path.display()))?;
    let base_dir = config_abs
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .to_path_buf();

    let cfg = ProjectConfig::load(&config_abs)?;

    let out_path = if let Some(o) = output_override {
        o.to_path_buf()
    } else if let Some(ref cfg_out) = cfg.build.output {
        ProjectConfig::resolve_path(&base_dir, cfg_out)
    } else {
        base_dir.join(format!("{}.exe", cfg.project.name))
    };

    let stub_path = locate_stub(cfg.build.execution_mode, cfg.build.architecture, stub_dir)?;

    let result = build_executable(BuildRequest {
        config: &cfg,
        base_dir: &base_dir,
        stub_exe_path: &stub_path,
        output_exe_path: &out_path,
        secrets: BuildSecrets {
            payload_password: password,
            pfx_password,
        },
    })?;

    println!("Built {}", result.output_path);
    println!(
        "  Stub: {} ({:?}, {})",
        stub_path.display(),
        cfg.build.execution_mode,
        cfg.build.architecture.display_name()
    );
    println!(
        "  Size: {} bytes (payload: {} -> {} bytes, {} embedded asset(s))",
        result.final_exe_size,
        result.raw_archive_size,
        result.packed_payload_size,
        result.embedded_file_count
    );
    println!(
        "  Signing: {}",
        if result.signed {
            result.signing_note.as_deref().unwrap_or("Signed")
        } else {
            "Unsigned"
        }
    );
    println!("  Elapsed: {} ms", result.elapsed_ms);
    Ok(())
}

fn cmd_inspect(exe_path: &Path, json_output: bool, password: Option<&str>) -> Result<()> {
    if !exe_path.is_file() {
        bail!("Executable not found: {}", exe_path.display());
    }
    let report = inspect_executable(exe_path, password)?;

    if json_output {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }

    println!("BatShift Executable Inspection");
    println!("  File:         {}", report.file_path);
    println!("  Size:         {} bytes", report.file_size);
    println!("  Architecture: {}", report.pe_architecture);
    println!("  Subsystem:    {}", report.pe_subsystem);
    println!("  Signed:       {}", if report.is_signed { "Yes" } else { "No" });
    println!(
        "  Resources:    Manifest={} | VersionInfo={} | Icon={}",
        report.has_manifest, report.has_version_info, report.has_icon
    );

    match report.payload_header {
        Some(ref hdr) => {
            println!("  Payload:");
            println!("    Format Version: {}", hdr.format_version);
            println!(
                "    Flags:          compressed={}, encrypted={}, password_protected={}",
                hdr.is_compressed(),
                hdr.is_encrypted(),
                hdr.is_password_protected()
            );
            println!("    Payload Bytes:  {}", hdr.payload_len);
        }
        None => {
            println!("  Payload:      None (not a BatShift binary)");
        }
    }

    if let Some(ref meta) = report.payload_metadata {
        println!("  Metadata:");
        println!("    BatShift Ver: {}", meta.batshift_version);
        println!("    Project Name: {}", meta.project_name);
        println!("    Main Script:  {} ({:?})", meta.script_name, meta.script_type);
        println!("    Mode:         {:?}", meta.execution_mode);
        println!("    Working Dir:  {:?}", meta.working_dir);
        println!("    UTF-8 Mode:   {}", meta.utf8_mode);
        println!("    Embedded ({}):", meta.files.len());
        for f in &meta.files {
            println!("      - {} ({} bytes)", f.relative_path, f.size);
        }
    } else if let Some(ref unlock_err) = report.payload_unlock_error {
        println!("  Metadata:     <Unlock failed: {unlock_err}>");
    } else if report
        .payload_header
        .as_ref()
        .is_some_and(|h| h.is_password_protected())
    {
        println!("  Metadata:     <Locked — pass --password to inspect contents>");
    }

    Ok(())
}
