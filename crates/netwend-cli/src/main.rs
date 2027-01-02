use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use clap::{Parser, Subcommand};
use netwend_core::cache::{Cache, Flusher};
use netwend_core::diag::{self, DnsReport, LatencyOptions, LatencyReport};
use netwend_core::dns::{self, ResolverReport};
use netwend_core::dns_settings::{self, DnsEncryption, DnsSettings, DnsState};
use netwend_core::encrypted_dns::{self, EncryptedDns};
use netwend_core::loaded;
use netwend_core::netinfo;
use netwend_core::run_once::RunOnce;
use netwend_core::store::{
    Paths, begin_start, live_state, load_state, save_state, try_begin_start,
};
use netwend_core::strategy_test;
use netwend_core::trace::{self, Hop, TraceOptions};
use netwend_core::tunnel::{Exit, Provider};
use netwend_core::warp::Warp;
use netwend_core::{
    Config, Engine, EngineState, Mode, NetworkAdapter, ProxyAdapter, Result, Route,
};

#[derive(Parser)]
#[command(
    name = "netwend",
    version,
    about = "Per-app traffic control and network diagnostics"
)]
struct Cli {
    /// Config file to use instead of the default location
    #[arg(long, global = true, value_name = "FILE")]
    config: Option<PathBuf>,

    /// Directory for runtime state instead of the default location
    #[arg(long, global = true, value_name = "DIR")]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show whether the engine is running and with which profile
    Status {
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Start the engine, or switch profile if it is already running
    Start {
        /// Profile to start; defaults to the active profile
        #[arg(short, long)]
        profile: Option<String>,
    },
    /// Stop the engine and return to direct connections
    Stop,
    /// Put back the proxy settings a shutdown left. Windows runs it at the
    /// next login; it leaves a route that runs alone.
    #[command(hide = true)]
    PutBack,
    /// List, inspect, or select profiles
    Profile {
        #[command(subcommand)]
        command: ProfileCommand,
    },
    /// Clear this computer's DNS cache so names are looked up afresh
    Flush {
        /// The DNS cache. Not listed: It is what `flush` clears anyway.
        #[arg(long, hide = true)]
        dns: bool,
        /// The local network (ARP) cache instead
        #[arg(long)]
        neighbors: bool,
        /// Both caches
        #[arg(long, conflicts_with_all = ["dns", "neighbors"])]
        all: bool,
    },
    /// Show, change, or restore this computer's DNS servers
    Dns {
        #[command(subcommand)]
        command: Option<DnsCommand>,
    },
    /// Report the environment, config validity and engine state, or run a network test
    Diagnose {
        #[command(subcommand)]
        test: Option<DiagnoseCommand>,
    },
    /// Show Cloudflare WARP's state, or register Netwend's built-in WARP client
    Warp {
        #[command(subcommand)]
        command: Option<WarpCommand>,
    },
}

#[derive(Subcommand)]
enum WarpCommand {
    /// Show whether the WARP app is installed and whether the built-in client is ready.
    /// Not listed: `netwend warp` alone shows the same.
    #[command(hide = true)]
    Status,
    /// Register the built-in client with Cloudflare, for profiles with chosen apps
    Register {
        /// Agree to Cloudflare's terms, which registering accepts
        #[arg(long)]
        accept_terms: bool,
    },
}

#[derive(Subcommand)]
enum DiagnoseCommand {
    /// Time how long TCP connections to a host take to open
    Latency {
        #[arg(default_value = "1.1.1.1")]
        host: String,
        /// Port to connect to; it must accept connections
        #[arg(short, long, default_value_t = 443)]
        port: u16,
        /// Number of connections to time
        #[arg(short = 'n', long, default_value_t = 5, value_parser = clap::value_parser!(u32).range(1..=100))]
        count: u32,
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Look a name up with the system resolver and time it
    // Once `diagnose dns`, which read as if it were about the DNS servers
    // that `netwend dns` shows. The old name still works.
    #[command(alias = "dns")]
    Lookup {
        #[arg(default_value = "example.com")]
        host: String,
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Compare this computer's DNS resolver with public ones
    Resolvers {
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Show the connection in use: interface, addresses, router, DHCP, DNS, MTU, and tunnels; ping the router
    Network {
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Find the largest packet that reaches a host without being split
    Mtu {
        #[arg(default_value = "1.1.1.1")]
        host: String,
    },
    /// Check which TCP ports a host accepts connections on
    Ports {
        host: String,
        #[arg(required = true, num_args = 1..=32)]
        ports: Vec<u16>,
    },
    /// Show the public address websites see, as Cloudflare reports it
    Public,
    /// Measure bufferbloat: latency while idle, then while the line is busy downloading and uploading
    Load {
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Try each strategy of the local proxy on a site this network cuts off
    Strategies {
        /// The site to open, such as one that doesn't open directly
        host: String,
        /// Requests for each strategy
        #[arg(short = 'n', long, default_value_t = 3, value_parser = clap::value_parser!(u32).range(1..=20))]
        count: u32,
        /// Offer TLS 1.2 at most, as some app updaters do
        #[arg(long)]
        tls12: bool,
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Show the routers on the way to a host
    Route {
        #[arg(default_value = "tedem.dev")]
        host: String,
        /// Most hops to try
        #[arg(short, long, default_value_t = 24, value_parser = clap::value_parser!(u32).range(1..=64))]
        max_hops: u32,
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum DnsCommand {
    /// Show the DNS servers in use and any change Netwend can undo
    Status {
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Use a provider (cloudflare, google, quad9, adguard), `automatic`, or addresses
    Set {
        #[arg(required = true, num_args = 1..=4)]
        servers: Vec<String>,
        /// On Windows 11, don't turn on DNS over HTTPS for them
        #[arg(long)]
        no_encryption: bool,
    },
    /// Put back the DNS servers from before Netwend's first change
    Restore,
    /// Encrypted DNS (DNS over HTTPS): test providers, or install or remove Netwend's profile (macOS)
    Encrypted {
        #[command(subcommand)]
        action: Option<EncryptedCommand>,
    },
}

#[derive(Subcommand)]
enum EncryptedCommand {
    /// Whether Netwend's encrypted DNS profile is installed
    Status,
    /// Ask each provider over HTTPS and time it
    Test {
        #[arg(default_value = "tedem.dev")]
        name: String,
    },
    /// Write the profile for a provider (cloudflare, google, quad9, adguard) and open it for approval
    Install { provider: String },
    /// Remove Netwend's profile; asks for an administrator's password
    Remove,
}

/// Tells the user what went differently than asked, such as a record of
/// what to put back that couldn't be read: on the error stream, so output
/// that is read by a program stays as it is.
fn warn(warnings: Vec<String>) {
    for warning in warnings {
        eprintln!("netwend: warning: {warning}");
    }
}

/// What puts the proxy settings back at the next login, on Windows: It ends
/// programs at a shutdown before they can. The app has an entry of its own.
fn at_next_login(cli: &Cli) -> Option<RunOnce> {
    let data_dir = cli.data_dir.as_deref().map(std::path::absolute);
    let data_dir = data_dir.transpose().ok()?;
    let data_dir = data_dir.map(|dir| dir.display().to_string());
    let mut args = Vec::new();
    if let Some(dir) = &data_dir {
        args.extend(["--data-dir", dir]);
    }
    args.push("put-back");
    RunOnce::for_this_program("NetwendCommandRestore", &args)
}

/// Takes the entry for the next login away once nothing is left for it.
fn forget_next_login(cli: &Cli, data_dir: &std::path::Path) {
    if !Warp::new(data_dir).tunnels_everything()
        && let Some(entry) = at_next_login(cli)
    {
        let _ = entry.remove();
    }
}

/// The caches `netwend flush` clears for its flags: the DNS cache unless
/// only the other one is asked for.
fn caches_to_flush(dns: bool, neighbors: bool, all: bool) -> Vec<Cache> {
    let mut caches = Vec::new();
    if dns || all || !neighbors {
        caches.push(Cache::Dns);
    }
    if neighbors || all {
        caches.push(Cache::Neighbors);
    }
    caches
}

/// Exit code when a network test ran but couldn't reach its target.
const UNREACHABLE: u8 = 7;

#[derive(Subcommand)]
enum ProfileCommand {
    /// List profiles; the active one is marked with `*`
    List,
    /// Print one profile
    Show { name: String },
    /// Make a profile the active one
    Use { name: String },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    // The proxy takes two open files for each connection, more than a
    // program gets by default on macOS. Without it Netwend still runs.
    let _ = netwend_core::net::raise_descriptor_limit();
    match run(&cli) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("netwend: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}

fn run(cli: &Cli) -> Result<ExitCode> {
    let paths = Paths::resolve(cli.config.as_deref(), cli.data_dir.as_deref())?;
    let data_dir = paths.state.parent().unwrap_or(std::path::Path::new("."));
    let adapter = ProxyAdapter::with_warp(Warp::new(data_dir));

    match &cli.command {
        Command::Status { json } => {
            let state = live_state(&paths.state);
            if *json {
                let mut value = serde_json::to_value(&state).expect("engine state serializes");
                value["adapter"] = adapter.name().into();
                println!("{value}");
            } else {
                print_state(&state);
                println!("Adapter: {}", adapter_label(&adapter));
            }
        }
        Command::Start { profile } => {
            let config = Config::load_or_default(&paths.config)?;
            let mut engine = Engine::new(adapter);
            // Ctrl-C, or being asked to end, stops the profile as `netwend
            // stop` does, so nothing is left pointing at a proxy that went
            // with this process. Should the system refuse to tell, both end
            // the command at once, as they did before.
            let interrupted = Arc::new(AtomicBool::new(false));
            let _ = ctrlc::set_handler({
                let interrupted = Arc::clone(&interrupted);
                move || interrupted.store(true, Ordering::SeqCst)
            });
            let interrupted = || interrupted.load(Ordering::SeqCst);
            // Says that a start is in progress until its state is saved: An
            // open Netwend that looked in between would take what this has
            // changed so far for what a crash left behind, and undo it.
            let starting = begin_start(data_dir)?;
            let started = engine.start(&config, profile.as_deref()).cloned();
            warn(engine.adapter().take_warnings());
            let state = started?;
            save_state(&paths.state, &state)?;
            drop(starting);
            // Asked to end while it was starting: Nothing stays on.
            if interrupted() {
                save_state(&paths.state, &EngineState::Stopped)?;
                let stopped = engine.stop().map(drop);
                warn(engine.adapter().take_warnings());
                stopped?;
                println!("Stopped. Connections are direct.");
                return Ok(ExitCode::SUCCESS);
            }
            if Warp::new(data_dir).tunnels_everything()
                && let Some(entry) = at_next_login(cli)
                && entry.install().is_err()
            {
                warn(vec![
                    "Windows took no login item: Run `netwend stop` before you shut down, or the proxy settings stay".into(),
                ]);
            }
            let EngineState::Running {
                profile,
                mode,
                proxy,
            } = &state
            else {
                unreachable!("a started engine is running");
            };
            println!("Started profile `{profile}` in {mode} mode.");
            let route = config.profile(profile)?.route;
            // Netwend Tunnel for the whole internet, not for chosen apps.
            let tunnels_everything = route == Route::Tunnel && *mode == Mode::Global;
            // The user's own way out runs inside this process, so this
            // command stays, as the local proxy does.
            let own = config.tunnel.exit() != Exit::Warp
                && (route == Route::Tunnel || (route == Route::Warp && *mode == Mode::Application));
            if route == Route::Tor {
                if *mode == Mode::Global {
                    println!(
                        "Tor is on: this computer's proxy settings point at it, and sites see the address of a Tor server instead of yours."
                    );
                    println!(
                        "Voice, and apps that ignore the proxy settings, still connect directly and show your address."
                    );
                } else {
                    let proxy = proxy.as_deref().unwrap_or_default();
                    println!("Tor is on. Point the profile's apps at http://{proxy}.");
                }
                println!(
                    "It runs while this command does: `netwend stop` stops it and puts everything back."
                );
            } else if own {
                let via = match config.tunnel.provider {
                    Provider::Wireguard => "your WireGuard server",
                    _ => "your own proxy",
                };
                if tunnels_everything {
                    println!(
                        "Netwend Tunnel (through {via}) is on for the whole internet: this computer's proxy settings point at it."
                    );
                } else {
                    let proxy = proxy.as_deref().unwrap_or_default();
                    println!(
                        "Netwend Tunnel (through {via}) is on. Point the profile's apps at http://{proxy}."
                    );
                }
                println!(
                    "It runs while this command does: `netwend stop` stops it and puts everything back."
                );
            } else if tunnels_everything {
                println!(
                    "Netwend Tunnel (Cloudflare's WARP network) is on for the whole internet: this computer's proxy settings point at it."
                );
                // Proxy settings belong to a network on macOS, so this
                // command stays there, to bring the route along when the
                // computer moves to another network. Elsewhere the settings
                // hold for all of them, and nothing is left to do.
                if !cfg!(target_os = "macos") {
                    println!(
                        "Apps that follow the system proxy go through it, TCP only. `netwend stop` puts the proxy settings back."
                    );
                    return Ok(ExitCode::SUCCESS);
                }
                println!("Apps that follow the system proxy go through it, TCP only.");
                println!(
                    "It follows this computer from one network to the next while this command runs: Press Ctrl-C, or run `netwend stop`, to stop it and put the proxy settings back."
                );
            } else if matches!(route, Route::Warp | Route::Tunnel) {
                let warp = Warp::new(data_dir);
                if warp.builtin().holds() {
                    let proxy = proxy.as_deref().unwrap_or_default();
                    println!(
                        "Netwend Tunnel (Cloudflare's WARP network) is on. Point the profile's apps at http://{proxy}."
                    );
                    println!("It keeps running after this command; `netwend stop` stops it.");
                } else if *mode == Mode::Application {
                    let proxy = proxy.as_deref().unwrap_or_default();
                    println!(
                        "Cloudflare WARP is on as a proxy at socks5://{proxy} for the profile's apps."
                    );
                    println!("`netwend stop` turns it off and puts your WARP settings back.");
                } else {
                    println!(
                        "Cloudflare WARP is on: all of this computer's traffic goes through it."
                    );
                    println!("`netwend stop` turns it off and puts your WARP settings back.");
                }
                return Ok(ExitCode::SUCCESS);
            }
            if route == Route::NoTunnel {
                println!(
                    "This computer's proxy settings point at Netwend, which connects straight to each site and gets past filters that read the site's name."
                );
                println!(
                    "It runs while this command does: Press Ctrl-C, or run `netwend stop`, to stop it and put the proxy settings back."
                );
            } else if !own && !matches!(route, Route::Tunnel | Route::Tor) {
                let Some(proxy) = proxy else {
                    println!(
                        "Nothing is processed in this mode, so there's nothing to keep running."
                    );
                    return Ok(ExitCode::SUCCESS);
                };
                println!("Proxy listening on http://{proxy}");
                println!("Only apps set to use this proxy are processed. Press Ctrl-C to stop.");
            }
            // `netwend stop`, or another start, rewrites the state file.
            let mut now = load_state(&paths.state);
            // Proxy settings belong to a network on macOS, so the whole
            // internet's route follows the computer from one to the next.
            let system_proxy = config
                .profile(profile)?
                .uses_system_proxy()
                .then(|| proxy.as_deref()?.parse().ok())
                .flatten();
            let mut rounds = 0u32;
            while now == state && !interrupted() {
                thread::sleep(Duration::from_millis(200));
                now = load_state(&paths.state);
                rounds = rounds.wrapping_add(1);
                if rounds.is_multiple_of(25)
                    && let Some(address) = system_proxy
                {
                    // Refused: The next round tries again.
                    let _ = Warp::new(data_dir).follow_network(address);
                }
            }
            if now == state {
                // Interrupted: stop what this command started.
                now = EngineState::Stopped;
                save_state(&paths.state, &now)?;
            }
            if now == EngineState::Stopped {
                let stopped = engine.stop().map(drop);
                warn(engine.adapter().take_warnings());
                stopped?;
                forget_next_login(cli, data_dir);
                println!("Stopped. Connections are direct.");
            } else {
                // Another profile took over: Close this proxy and leave
                // whatever that profile set up, WARP included, alone.
                drop(engine);
                println!("Another profile started, so this proxy has closed.");
            }
        }
        Command::PutBack => {
            let warp = Warp::new(data_dir);
            if live_state(&paths.state) == EngineState::Stopped
                && warp.tunnels_everything()
                && let Some(_cleaning) = try_begin_start(data_dir)?
            {
                let cleaned = warp.turn_off();
                warn(warp.take_warnings());
                cleaned.map_err(netwend_core::Error::Adapter)?;
                save_state(&paths.state, &EngineState::Stopped)?;
            }
        }
        Command::Stop => {
            // A WARP profile has no process to stop; undo its change here.
            let warp = Warp::new(data_dir);
            if warp.has_pending_restore() {
                let builtin = warp.builtin().holds() || warp.own().holds();
                let name = if warp.own().holds_tor() {
                    "Tor"
                } else {
                    "Netwend Tunnel"
                };
                let everything = warp.tunnels_everything();
                let stopped = warp.turn_off();
                warn(warp.take_warnings());
                stopped.map_err(netwend_core::Error::Adapter)?;
                if everything && !builtin {
                    println!("The proxy settings are back.");
                } else if everything {
                    println!("{name} has stopped and the proxy settings are back.");
                } else if builtin {
                    println!("{name} has stopped.");
                } else {
                    println!("Cloudflare WARP is back as it was before Netwend turned it on.");
                }
            }
            // Only now: After a password dialog that was canceled, the route
            // is still on, and the state must not say otherwise.
            save_state(&paths.state, &EngineState::Stopped)?;
            forget_next_login(cli, data_dir);
            println!("Stopped. Connections are direct.");
        }
        Command::Warp { command } => {
            let warp = Warp::new(data_dir);
            let builtin = warp.builtin();
            match command {
                None | Some(WarpCommand::Status) => {
                    let yes_no = |value: bool| if value { "yes" } else { "no" };
                    println!("WARP app installed     {}", yes_no(warp.installed()));
                    println!("Netwend Tunnel         {}", yes_no(builtin.available()));
                    println!("Registered             {}", yes_no(builtin.registered()));
                    match builtin.running() {
                        Some(address) => println!("Running                http://{address}"),
                        None => println!("Running                no"),
                    }
                    if !warp.installed() && builtin.available() && !builtin.registered() {
                        println!();
                        println!(
                            "Profiles with chosen apps can use Netwend Tunnel, which uses Cloudflare's WARP network, once it is registered:"
                        );
                        println!("  netwend warp register --accept-terms");
                    }
                }
                Some(WarpCommand::Register { accept_terms }) => {
                    if !builtin.available() {
                        return Err(netwend_core::Error::Unsupported(
                            "this build has no Netwend Tunnel. Set NETWEND_USQUE to a usque executable".into(),
                        ));
                    }
                    if builtin.registered() {
                        println!("Netwend Tunnel is already registered.");
                        return Ok(ExitCode::SUCCESS);
                    }
                    if !accept_terms {
                        println!(
                            "Registering creates an anonymous WARP device with Cloudflare and accepts"
                        );
                        println!(
                            "Cloudflare's terms: {}",
                            netwend_core::warp_builtin::TERMS_URL
                        );
                        println!("Read them, then run `netwend warp register --accept-terms`.");
                        return Ok(ExitCode::from(2));
                    }
                    builtin.register().map_err(netwend_core::Error::Adapter)?;
                    println!(
                        "Registered. Profiles with route = \"tunnel\" can start now, and so can those with chosen apps and route = \"warp\" when the WARP app isn't installed."
                    );
                }
            }
        }
        Command::Profile { command } => {
            let mut config = Config::load_or_default(&paths.config)?;
            match command {
                ProfileCommand::List => {
                    for (name, profile) in &config.profiles {
                        let marker = if *name == config.active_profile {
                            '*'
                        } else {
                            ' '
                        };
                        println!("{marker} {name}  ({})", profile.mode);
                    }
                }
                ProfileCommand::Show { name } => {
                    let text = toml::to_string_pretty(config.profile(name)?)?;
                    print!("{text}");
                }
                ProfileCommand::Use { name } => {
                    config.profile(name)?;
                    config.active_profile.clone_from(name);
                    config.save(&paths.config)?;
                    println!("Active profile is now `{name}`.");
                    if live_state(&paths.state) != EngineState::Stopped {
                        println!(
                            "The engine keeps its current profile until the next `netwend start`."
                        );
                    }
                }
            }
        }
        Command::Flush {
            dns,
            neighbors,
            all,
        } => {
            let caches = caches_to_flush(*dns, *neighbors, *all);
            for cache in Flusher::default().flush(&caches)? {
                println!("Cleared: {}", cache.name());
            }
        }
        Command::Dns { command } => {
            let settings = DnsSettings::new(data_dir);
            let state = match command {
                None | Some(DnsCommand::Status { json: false }) => settings.state()?,
                Some(DnsCommand::Status { json: true }) => {
                    println!("{}", to_json(&settings.state()?));
                    return Ok(ExitCode::SUCCESS);
                }
                Some(DnsCommand::Set {
                    servers,
                    no_encryption,
                }) => {
                    let addresses = dns_targets(servers)?;
                    settings.set(&addresses, !no_encryption)?
                }
                Some(DnsCommand::Restore) => settings.restore()?,
                Some(DnsCommand::Encrypted { action }) => {
                    let encrypted = EncryptedDns::new(data_dir);
                    let state = match action {
                        None | Some(EncryptedCommand::Status) => encrypted.state()?,
                        Some(EncryptedCommand::Test { name }) => {
                            let results =
                                encrypted_dns::test_providers(name, Duration::from_secs(4));
                            for result in &results {
                                match result.ms {
                                    Some(ms) => println!(
                                        "{:<11}{ms:>7.0} ms  {}",
                                        result.name,
                                        result.addresses.join(", ")
                                    ),
                                    None => println!(
                                        "{:<11}      -     {}",
                                        result.name,
                                        result.error.as_deref().unwrap_or("")
                                    ),
                                }
                            }
                            if results.iter().all(|result| result.ms.is_none()) {
                                return Ok(ExitCode::from(UNREACHABLE));
                            }
                            return Ok(ExitCode::SUCCESS);
                        }
                        Some(EncryptedCommand::Install { provider }) => {
                            let Some(chosen) = encrypted_dns::provider(provider) else {
                                return Err(netwend_core::Error::InvalidConfig(format!(
                                    "unknown provider `{provider}`: use cloudflare, google, quad9 or adguard"
                                )));
                            };
                            let state = encrypted.download(chosen)?;
                            println!(
                                "The {} profile is open in System Settings. Install it there, under General, Device Management.",
                                chosen.name
                            );
                            state
                        }
                        Some(EncryptedCommand::Remove) => encrypted.remove()?,
                    };
                    match (&state.installed, &state.downloaded) {
                        (Some(id), _) => println!(
                            "Encrypted DNS: on, through {}",
                            encrypted_dns::provider(id).map_or(id.as_str(), |p| p.name)
                        ),
                        (None, Some(file)) => {
                            println!("Encrypted DNS: off; a profile waits to be installed: {file}")
                        }
                        (None, None) => println!("Encrypted DNS: off"),
                    }
                    return Ok(ExitCode::SUCCESS);
                }
            };
            print_dns_state(&state);
        }
        Command::Diagnose { test: None } => return Ok(diagnose(&paths, &adapter)),
        Command::Diagnose {
            test:
                Some(DiagnoseCommand::Latency {
                    host,
                    port,
                    count,
                    json,
                }),
        } => {
            let options = LatencyOptions {
                port: *port,
                count: *count,
                ..LatencyOptions::default()
            };
            let report = diag::tcp_latency(host, &options);
            if *json {
                println!("{}", to_json(&report));
            } else {
                print_latency(&report);
            }
            if report.connected == 0 {
                return Ok(ExitCode::from(UNREACHABLE));
            }
        }
        Command::Diagnose {
            test: Some(DiagnoseCommand::Lookup { host, json }),
        } => {
            let report = diag::dns_lookup(host);
            if *json {
                println!("{}", to_json(&report));
            } else {
                print_dns(&report);
            }
            if report.error.is_some() {
                return Ok(ExitCode::from(UNREACHABLE));
            }
        }
        Command::Diagnose {
            test: Some(DiagnoseCommand::Resolvers { json }),
        } => {
            let reports = dns::compare(
                &dns::system_resolvers(),
                &dns::NAMES,
                Duration::from_secs(2),
            );
            if *json {
                println!("{}", to_json(&reports));
            } else {
                print_resolvers(&reports);
            }
            if reports.iter().all(|report| report.answered == 0) {
                return Ok(ExitCode::from(UNREACHABLE));
            }
        }
        Command::Diagnose {
            test: Some(DiagnoseCommand::Network { json }),
        } => {
            let info = netinfo::network_info();
            let router = info
                .gateway
                .as_deref()
                .map(|gateway| netinfo::ping(gateway, 5));
            if *json {
                println!(
                    "{}",
                    to_json(&serde_json::json!({ "network": info, "router": router }))
                );
            } else {
                print_network(&info, router.as_ref());
            }
            if info.interface.is_none() {
                return Ok(ExitCode::from(UNREACHABLE));
            }
        }
        Command::Diagnose {
            test: Some(DiagnoseCommand::Mtu { host }),
        } => {
            let report = netinfo::path_mtu(host);
            match report.mtu {
                Some(mtu) => println!("Largest packet to {host} without splitting: {mtu} bytes"),
                None => {
                    println!("{}", report.error.unwrap_or_default());
                    return Ok(ExitCode::from(UNREACHABLE));
                }
            }
        }
        Command::Diagnose {
            test: Some(DiagnoseCommand::Ports { host, ports }),
        } => {
            let results = netinfo::check_ports(host, ports, Duration::from_secs(3));
            for result in &results {
                match result.ms {
                    Some(ms) => println!("{:>5}  open    {ms:.1} ms", result.port),
                    None => println!(
                        "{:>5}  closed  {}",
                        result.port,
                        result.error.as_deref().unwrap_or("")
                    ),
                }
            }
            if results.iter().all(|result| !result.open) {
                return Ok(ExitCode::from(UNREACHABLE));
            }
        }
        Command::Diagnose {
            test: Some(DiagnoseCommand::Load { json }),
        } => {
            if !*json {
                println!(
                    "Measuring for about 25 seconds; this downloads and uploads test data as fast as the line allows."
                );
            }
            let report = loaded::run(&loaded::LoadOptions::default(), |_| {});
            if *json {
                println!("{}", to_json(&report));
            } else {
                print_load(&report);
            }
            if report.error.is_some() {
                return Ok(ExitCode::from(UNREACHABLE));
            }
        }
        Command::Diagnose {
            test:
                Some(DiagnoseCommand::Strategies {
                    host,
                    count,
                    tls12,
                    json,
                }),
        } => {
            let options = strategy_test::Options {
                tries: *count,
                tls12: *tls12,
                ..strategy_test::Options::default()
            };
            if !*json {
                println!("Opening https://{host}/ directly, then with each strategy");
            }
            let report = strategy_test::run(host, &options, |outcome| {
                if !*json {
                    print_strategy(outcome);
                }
            })?;
            if *json {
                println!("{}", to_json(&report));
            } else if report.direct.reliable() {
                println!("{host} opens directly, so it needs no strategy here.");
            } else if let Some(best) = report.best {
                println!("Best here: {}", best.name());
            } else {
                println!(
                    "No strategy opened {host} every time. A tunnel may: The `tunnel` and `warp` profiles use one."
                );
            }
            if report.best.is_none() && !report.direct.reliable() {
                return Ok(ExitCode::from(UNREACHABLE));
            }
        }
        Command::Diagnose {
            test: Some(DiagnoseCommand::Public),
        } => {
            let info = netinfo::public_info(None, Duration::from_secs(4));
            if let Some(error) = &info.error {
                println!("{error}");
                return Ok(ExitCode::from(UNREACHABLE));
            }
            println!(
                "Public address  {}",
                info.ip.as_deref().unwrap_or("unknown")
            );
            if let Some(country) = &info.country {
                println!("Country         {country}");
            }
            if let Some(colo) = &info.colo {
                println!("Cloudflare      {colo}");
            }
            if let Some(warp) = info.warp {
                println!("Through WARP    {}", if warp { "yes" } else { "no" });
            }
        }
        Command::Diagnose {
            test:
                Some(DiagnoseCommand::Route {
                    host,
                    max_hops,
                    json,
                }),
        } => {
            let options = TraceOptions {
                max_hops: *max_hops,
                ..TraceOptions::default()
            };
            if !*json {
                println!("Route to {host}, at most {max_hops} hops");
            }
            let report = trace::trace(host, &options, |hop| {
                if !*json {
                    print_hop(hop);
                }
            });
            if *json {
                println!("{}", to_json(&report));
            } else if let Some(error) = &report.error {
                println!("{error}");
            } else if let Some(silent) = report.gave_up_after_silence {
                println!(
                    "Stopped after {silent} silent hops in a row. A tunnel such as WARP hides the routers inside it, and many networks don't answer these probes."
                );
            } else if report.reached {
                println!("Reached {}.", report.address.as_deref().unwrap_or(host));
            } else {
                println!(
                    "Did not reach {} within {max_hops} hops. Many hosts don't answer these probes even when they work.",
                    report.address.as_deref().unwrap_or(host)
                );
            }
            if report.error.is_some() {
                return Ok(ExitCode::from(UNREACHABLE));
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Turns a provider name, `automatic`, or a list of addresses into servers.
fn dns_targets(words: &[String]) -> Result<Vec<std::net::IpAddr>> {
    if let [word] = words {
        let word = word.to_ascii_lowercase();
        if word == "automatic" {
            return Ok(Vec::new());
        }
        if let Some(preset) = dns_settings::presets()
            .into_iter()
            .find(|preset| preset.id == word)
        {
            return Ok(preset
                .servers
                .iter()
                .map(|server| server.parse().expect("preset addresses are valid"))
                .collect());
        }
    }
    words
        .iter()
        .map(|word| {
            word.parse().map_err(|_| {
                netwend_core::Error::InvalidConfig(format!(
                    "`{word}` isn't an IP address or one of cloudflare, google, quad9, adguard, automatic"
                ))
            })
        })
        .collect()
}

fn print_dns_state(state: &DnsState) {
    if !state.supported {
        println!("Changing DNS servers is only supported on macOS and Windows so far.");
        return;
    }
    let service = state.service.as_deref().unwrap_or("unknown");
    if state.servers.is_empty() {
        println!("{service}: DNS servers come from the network");
    } else {
        println!("{service}: {}", state.servers.join(", "));
    }
    if !state.network.is_empty() {
        println!(
            "Also asked, from the network: {}. To replace them too, set IPv6 servers as well as IPv4 ones",
            state.network.join(", ")
        );
    }
    match state.encryption {
        Some(DnsEncryption::On) => println!("Encryption: on, over HTTPS"),
        Some(DnsEncryption::Off) => println!(
            "Encryption: off, so your network can read and change the answers; `netwend dns set` with the same servers turns it on"
        ),
        Some(DnsEncryption::Unavailable) => {
            println!("Encryption: off; turning it on needs Windows 11 and no policy against it")
        }
        None => {}
    }
    if let Some(saved) = &state.saved {
        let before = if saved.servers.is_empty() {
            "from the network".to_owned()
        } else {
            saved.servers.join(", ")
        };
        println!(
            "Changed by Netwend; `netwend dns restore` puts back {} on {}",
            before, saved.service
        );
    }
    if let Some(warning) = &state.warning {
        eprintln!("netwend: warning: {warning}");
    }
}

fn print_load(report: &loaded::LoadReport) {
    let ms = |value: Option<f64>| value.map_or("-".to_owned(), |ms| format!("{ms:.0} ms"));
    let line = |label: &str, phase: &loaded::PhaseResult| {
        let speed = phase
            .mbps
            .map(|mbps| format!("  {mbps:.0} Mbit/s"))
            .unwrap_or_default();
        let lost = if phase.lost > 0 {
            format!("  {} of {} lost", phase.lost, phase.samples)
        } else {
            String::new()
        };
        println!("{label:<10}{:>8}{speed}{lost}", ms(phase.median_ms));
    };
    line("Idle", &report.idle);
    line("Download", &report.download);
    line("Upload", &report.upload);
    if let Some(error) = &report.error {
        println!("{error}");
        return;
    }
    if let (Some(added), Some(grade)) = (report.added_ms, &report.grade) {
        println!("Under load: +{added:.0} ms, grade {grade}");
    }
    if let Some(rpm) = report.rpm {
        println!("Responsiveness: {rpm} round trips a minute");
    }
}

fn print_network(info: &netinfo::NetworkInfo, router: Option<&netinfo::PingReport>) {
    if !info.supported {
        println!("Reading the connection is supported on macOS and Windows.");
        return;
    }
    if let Some(error) = &info.error {
        println!("{error}");
    }
    if let Some(interface) = &info.interface {
        println!("Connection   {} ({})", interface.kind, interface.name);
        if let Some(ipv4) = &interface.ipv4 {
            let prefix = interface
                .prefix
                .map(|prefix| format!("/{prefix}"))
                .unwrap_or_default();
            println!("Address      {ipv4}{prefix}");
        }
        println!("IPv6         {}", if interface.ipv6 { "yes" } else { "no" });
        if let Some(mtu) = interface.mtu {
            println!("MTU          {mtu}");
        }
    }
    if let Some(gateway) = &info.gateway {
        let latency = match router {
            Some(report) => match &report.stats {
                Some(stats) => format!(
                    "  {:.1} ms, {}/{} answered",
                    stats.avg_ms, report.received, report.sent
                ),
                None => format!("  {}", report.error.as_deref().unwrap_or("no reply")),
            },
            None => String::new(),
        };
        println!("Router       {gateway}{latency}");
    }
    if let Some(dhcp) = &info.dhcp {
        let lease = dhcp
            .lease_seconds
            .map(|seconds| format!(", lease {} h", seconds / 3600))
            .unwrap_or_default();
        println!(
            "DHCP         {}{lease}",
            dhcp.server.as_deref().unwrap_or("on")
        );
    }
    if !info.dns.is_empty() {
        println!("DNS          {}", info.dns.join(", "));
    }
    for tunnel in &info.tunnels {
        println!(
            "Tunnel       {} {}{}",
            tunnel.name,
            tunnel.address.as_deref().unwrap_or(""),
            tunnel
                .mtu
                .map(|mtu| format!(", MTU {mtu}"))
                .unwrap_or_default()
        );
    }
    if let (Some(via), Some(interface)) = (&info.internet_via, &info.interface)
        && via != &interface.name
    {
        println!("Internet     through {via} (a tunnel)");
    }
}

fn print_strategy(outcome: &strategy_test::Outcome) {
    let name = outcome
        .strategy
        .map_or("direct", |strategy| strategy.name());
    let time = outcome
        .median_ms
        .map_or("-".to_owned(), |ms| format!("{ms:.0} ms"));
    println!(
        "{name:<20} {}/{} opened {time:>8}  {}",
        outcome.opened,
        outcome.tried,
        outcome.error.as_deref().unwrap_or("")
    );
}

fn print_hop(hop: &Hop) {
    let times: Vec<String> = hop
        .samples_ms
        .iter()
        .map(|sample| match sample {
            Some(ms) => format!("{ms:.1} ms"),
            None => "*".to_owned(),
        })
        .collect();
    println!(
        "{:>3}  {:<16} {}",
        hop.ttl,
        hop.address.as_deref().unwrap_or("no answer"),
        times.join("  ")
    );
}

fn print_resolvers(reports: &[ResolverReport]) {
    println!(
        "Each resolver asked directly for {} names",
        dns::NAMES.len()
    );
    for report in reports {
        let median = report
            .median_ms
            .map(|ms| format!("{ms:.1} ms"))
            .unwrap_or_else(|| "no answer".to_owned());
        let first = report
            .answers
            .first()
            .map(|answer| answer.addresses.join(", "))
            .unwrap_or_default();
        println!(
            "{:<20} {:<16} median {:<10} {}/{} answered  {} -> {}",
            report.name,
            report.address,
            median,
            report.answered,
            report.answers.len(),
            dns::NAMES[0],
            if first.is_empty() { "-" } else { &first }
        );
    }
}

fn to_json(report: &impl serde::Serialize) -> String {
    serde_json::to_string(report).expect("report serializes")
}

fn print_latency(report: &LatencyReport) {
    let target = format!("{}:{}", report.host, report.port);
    let Some(address) = &report.address else {
        let reason = report.error.as_deref().unwrap_or("unknown error");
        println!("Cannot resolve {}: {reason}", report.host);
        return;
    };
    println!("TCP connect time to {target} ({address})");
    for (index, sample) in report.samples_ms.iter().enumerate() {
        match sample {
            Some(ms) => println!("{:>3}  {ms:.1} ms", index + 1),
            None => println!("{:>3}  failed", index + 1),
        }
    }
    println!(
        "{} sent, {} connected, {} failed",
        report.sent,
        report.connected,
        report.sent - report.connected
    );
    if let Some(stats) = &report.stats {
        println!(
            "min {:.1} ms  avg {:.1} ms  max {:.1} ms  jitter {:.1} ms",
            stats.min_ms, stats.avg_ms, stats.max_ms, stats.jitter_ms
        );
    }
    if let Some(error) = &report.error {
        println!("Last failure: {error}");
    }
    println!("This times TCP connection setup. It isn't ICMP ping.");
}

fn print_dns(report: &DnsReport) {
    match &report.error {
        Some(error) => println!("Cannot resolve {}: {error}", report.host),
        None => {
            println!("{} resolved in {:.1} ms", report.host, report.elapsed_ms);
            for address in &report.addresses {
                println!("  {address}");
            }
            println!("The system resolver may have answered from its cache.");
        }
    }
}

fn print_state(state: &EngineState) {
    match state {
        EngineState::Stopped => println!("Engine:  stopped"),
        EngineState::Running {
            profile,
            mode,
            proxy,
        } => {
            println!("Engine:  running");
            println!("Profile: {profile}");
            println!("Mode:    {mode}");
            if let Some(proxy) = proxy {
                println!("Proxy:   http://{proxy}");
            }
        }
    }
}

fn adapter_label(adapter: &impl NetworkAdapter) -> String {
    match adapter.name() {
        "proxy" => "local proxy (processes only what apps send through it)".to_owned(),
        name => name.to_owned(),
    }
}

fn diagnose(paths: &Paths, adapter: &impl NetworkAdapter) -> ExitCode {
    println!("Netwend: {}", env!("CARGO_PKG_VERSION"));
    println!(
        "System:  {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    println!("Adapter: {}", adapter_label(adapter));
    println!("State:   {}", paths.state.display());
    print_state(&live_state(&paths.state));

    let found = paths.config.exists();
    println!(
        "Config:  {}{}",
        paths.config.display(),
        if found {
            ""
        } else {
            " (not created yet, using defaults)"
        }
    );
    match Config::load_or_default(&paths.config) {
        Ok(config) => {
            println!(
                "         valid, {} profile(s), active `{}`",
                config.profiles.len(),
                config.active_profile
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            println!("         INVALID: {error}");
            ExitCode::from(error.exit_code())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flush_clears_the_dns_cache_unless_only_the_other_is_asked_for() {
        assert_eq!(caches_to_flush(false, false, false), [Cache::Dns]);
        assert_eq!(caches_to_flush(true, false, false), [Cache::Dns]);
        assert_eq!(caches_to_flush(false, true, false), [Cache::Neighbors]);
        let both = [Cache::Dns, Cache::Neighbors];
        assert_eq!(caches_to_flush(true, true, false), both);
        assert_eq!(caches_to_flush(false, false, true), both);
    }

    #[test]
    fn the_commands_are_defined_without_contradictions() {
        use clap::CommandFactory;

        Cli::command().debug_assert();
    }
}
