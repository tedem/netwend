//! Encrypted DNS (DNS over HTTPS) for the whole computer, the way macOS
//! offers it: a configuration profile with a DNS settings payload. Netwend
//! writes the profile and opens it; macOS then asks the user to install it in
//! System Settings, and the user can remove it there or through Netwend. No
//! network setting is changed behind the user's back.
//!
//! Windows 11 needs no profile: It encrypts DNS itself, and Netwend turns that
//! on together with the servers (see [`crate::dns_settings`]).

use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::admin::{self, AdminError, shell_quote};
use crate::dns::{build_query, parse_response};
use crate::error::{Error, Result};
use crate::process;

/// Listing the installed profiles takes macOS a few seconds.
const PROFILES_TIMEOUT: Duration = Duration::from_secs(30);

/// The profile's identifier; its DNS payload adds the provider's id.
pub const PROFILE_ID: &str = "com.netwend.encrypted-dns";
const FILE_NAME: &str = "Netwend Encrypted DNS.mobileconfig";

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DohProvider {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    /// The addresses the URL's host answers on, so the system can reach it
    /// without asking another resolver first.
    pub servers: &'static [&'static str],
    pub note: &'static str,
}

pub const PROVIDERS: [DohProvider; 4] = [
    DohProvider {
        id: "cloudflare",
        name: "Cloudflare",
        url: "https://cloudflare-dns.com/dns-query",
        servers: &[
            "1.1.1.1",
            "1.0.0.1",
            "2606:4700:4700::1111",
            "2606:4700:4700::1001",
        ],
        note: "Fast nearly everywhere; keeps no logs that identify you.",
    },
    DohProvider {
        id: "google",
        name: "Google",
        url: "https://dns.google/dns-query",
        servers: &[
            "8.8.8.8",
            "8.8.4.4",
            "2001:4860:4860::8888",
            "2001:4860:4860::8844",
        ],
        note: "Widely reachable; Google keeps short-lived logs.",
    },
    DohProvider {
        id: "quad9",
        name: "Quad9",
        url: "https://dns.quad9.net/dns-query",
        servers: &["9.9.9.9", "149.112.112.112", "2620:fe::fe", "2620:fe::9"],
        note: "Blocks known malware domains; a Swiss nonprofit.",
    },
    DohProvider {
        id: "adguard",
        name: "AdGuard",
        url: "https://dns.adguard-dns.com/dns-query",
        servers: &[
            "94.140.14.14",
            "94.140.15.15",
            "2a10:50c0::ad1:ff",
            "2a10:50c0::ad2:ff",
        ],
        note: "Blocks ads and trackers for every app.",
    },
];

pub fn provider(id: &str) -> Option<&'static DohProvider> {
    PROVIDERS.iter().find(|provider| provider.id == id)
}

/// Every DNS server of the providers above.
pub(crate) fn servers() -> impl Iterator<Item = IpAddr> {
    let all = PROVIDERS.iter().flat_map(|provider| provider.servers);
    all.filter_map(|ip| ip.parse().ok())
}

/// Where the DNS server `ip` is asked over HTTPS, when it's one of a
/// provider's above.
pub(crate) fn url_of(ip: &IpAddr) -> Option<&'static str> {
    let has = |provider: &&DohProvider| provider.servers.iter().any(|own| own.parse() == Ok(*ip));
    PROVIDERS.iter().find(has).map(|provider| provider.url)
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedDnsState {
    /// This system takes Netwend's profile.
    pub supported: bool,
    /// The provider of Netwend's installed profile, by id; `None` when it isn't
    /// installed.
    pub installed: Option<String>,
    /// The profile file Netwend wrote last, waiting to be installed.
    pub downloaded: Option<String>,
}

pub struct EncryptedDns {
    data_dir: PathBuf,
    system_profiler: PathBuf,
    open: PathBuf,
    osascript: Option<PathBuf>,
}

impl EncryptedDns {
    pub fn new(data_dir: &Path) -> Self {
        EncryptedDns {
            data_dir: data_dir.to_owned(),
            system_profiler: PathBuf::from("/usr/sbin/system_profiler"),
            open: PathBuf::from("/usr/bin/open"),
            osascript: Some(PathBuf::from("/usr/bin/osascript")),
        }
    }

    /// For tests: stand-in tools, and no password prompt.
    pub fn with_tools(system_profiler: PathBuf, open: PathBuf, data_dir: &Path) -> Self {
        EncryptedDns {
            data_dir: data_dir.to_owned(),
            system_profiler,
            open,
            osascript: None,
        }
    }

    pub fn supported() -> bool {
        cfg!(target_os = "macos")
    }

    fn file(&self) -> PathBuf {
        self.data_dir.join(FILE_NAME)
    }

    pub fn state(&self) -> Result<EncryptedDnsState> {
        let downloaded = self.file();
        let mut state = EncryptedDnsState {
            supported: Self::supported() || self.osascript.is_none(),
            installed: None,
            downloaded: downloaded
                .exists()
                .then(|| downloaded.display().to_string()),
        };
        if !state.supported {
            return Ok(state);
        }
        let mut command = process::command(&self.system_profiler);
        command.args(["-json", "SPConfigurationProfileDataType"]);
        let output = process::run(&mut command, PROFILES_TIMEOUT)
            .map_err(|error| Error::Adapter(format!("can't list profiles: {error}")))?;
        state.installed = installed_provider(&output.stdout_text());
        if state.installed.is_some() {
            // Installed: The file has done its job.
            let _ = std::fs::remove_file(&downloaded);
            state.downloaded = None;
        }
        Ok(state)
    }

    /// Writes the profile for `provider` and opens it, which makes macOS
    /// offer it in System Settings; installing it is the user's step.
    pub fn download(&self, provider: &DohProvider) -> Result<EncryptedDnsState> {
        if !Self::supported() && self.osascript.is_some() {
            return Err(Error::Unsupported(
                "Encrypted DNS profiles are for macOS; on Windows 11, `netwend dns set` turns encryption on".into(),
            ));
        }
        std::fs::create_dir_all(&self.data_dir).map_err(|source| Error::Io {
            path: self.data_dir.clone(),
            source,
        })?;
        let file = self.file();
        std::fs::write(&file, mobileconfig(provider)).map_err(|source| Error::Io {
            path: file.clone(),
            source,
        })?;
        let opened = process::run(
            process::command(&self.open).arg(&file),
            process::TOOL_TIMEOUT,
        )
        .map_err(|error| Error::Adapter(format!("can't open the profile: {error}")))?;
        if !opened.status.success() {
            return Err(Error::Adapter("macOS didn't take the profile".into()));
        }
        // Straight to the page where it waits for approval.
        let _ = process::run(
            process::command(&self.open)
                .arg("x-apple.systempreferences:com.apple.Profiles-Settings.extension"),
            process::TOOL_TIMEOUT,
        );
        self.state()
    }

    /// Removes Netwend's profile; macOS asks for an administrator's password.
    pub fn remove(&self) -> Result<EncryptedDnsState> {
        let _ = std::fs::remove_file(self.file());
        // Listing the profiles is slow, so it is done once where nothing
        // is installed.
        let before = self.state()?;
        if before.installed.is_none() {
            return Ok(before);
        }
        let Some(osascript) = &self.osascript else {
            return Err(Error::Adapter("the profile is still installed".into()));
        };
        let command = format!(
            "/usr/bin/profiles remove -identifier {}",
            shell_quote(PROFILE_ID)
        );
        admin::run_as_admin(
            osascript,
            &command,
            "Netwend wants to remove its encrypted DNS profile.",
        )
        .map_err(|error| {
            Error::Adapter(match error {
                AdminError::Canceled => "Canceled; the profile is still installed".into(),
                AdminError::Failed(why) => format!("removing the profile failed: {why}"),
            })
        })?;
        let state = self.state()?;
        if state.installed.is_some() {
            return Err(Error::Adapter(
                "the profile is still installed; remove it in System Settings, General, Device Management".into(),
            ));
        }
        Ok(state)
    }
}

/// Which of Netwend's profiles `system_profiler -json` lists, by provider.
pub fn installed_provider(json: &str) -> Option<String> {
    let prefix = format!("{PROFILE_ID}.");
    // Payload identifiers sit in quotes: "com.netwend.encrypted-dns.quad9".
    json.split('"')
        .find_map(|part| part.strip_prefix(&prefix))
        .map(str::to_owned)
        .or_else(|| {
            json.split('"')
                .any(|part| part == PROFILE_ID)
                .then(|| "other".to_owned())
        })
}

/// A stable UUID made from `seed`, so writing the same profile again gives
/// the same identifiers and replaces the old one.
fn uuid(seed: &str) -> String {
    let mut hash: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for byte in seed.bytes() {
        hash ^= byte as u128;
        hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
    let hex = format!("{hash:032X}");
    format!(
        "{}-{}-4{}-8{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[13..16],
        &hex[17..20],
        &hex[20..32]
    )
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The configuration profile: one DNS settings payload, system-wide.
pub fn mobileconfig(provider: &DohProvider) -> String {
    let servers = provider
        .servers
        .iter()
        .map(|server| format!("\t\t\t\t\t<string>{}</string>\n", xml(server)))
        .collect::<String>();
    let payload_id = format!("{PROFILE_ID}.{}", provider.id);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>PayloadContent</key>
	<array>
		<dict>
			<key>DNSSettings</key>
			<dict>
				<key>DNSProtocol</key>
				<string>HTTPS</string>
				<key>ServerURL</key>
				<string>{url}</string>
				<key>ServerAddresses</key>
				<array>
{servers}				</array>
			</dict>
			<key>PayloadDisplayName</key>
			<string>{name} encrypted DNS</string>
			<key>PayloadIdentifier</key>
			<string>{payload_id}</string>
			<key>PayloadType</key>
			<string>com.apple.dnsSettings.managed</string>
			<key>PayloadUUID</key>
			<string>{payload_uuid}</string>
			<key>PayloadVersion</key>
			<integer>1</integer>
		</dict>
	</array>
	<key>PayloadDescription</key>
	<string>Sends this Mac's DNS lookups to {name} over HTTPS, so the network can't read or change them. Made by Netwend; remove it here or in Netwend.</string>
	<key>PayloadDisplayName</key>
	<string>Netwend: {name} encrypted DNS</string>
	<key>PayloadIdentifier</key>
	<string>{PROFILE_ID}</string>
	<key>PayloadRemovalDisallowed</key>
	<false/>
	<key>PayloadScope</key>
	<string>System</string>
	<key>PayloadType</key>
	<string>Configuration</string>
	<key>PayloadUUID</key>
	<string>{profile_uuid}</string>
	<key>PayloadVersion</key>
	<integer>1</integer>
</dict>
</plist>
"#,
        url = xml(provider.url),
        name = xml(provider.name),
        payload_uuid = uuid(&payload_id),
        profile_uuid = uuid(PROFILE_ID),
    )
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DohResult {
    pub id: String,
    pub name: String,
    pub url: String,
    pub ms: Option<f64>,
    pub addresses: Vec<String>,
    pub error: Option<String>,
}

/// Asks each provider for `name` over HTTPS, in parallel, with the system's
/// curl. Shows whether encrypted DNS gets through this network, and how fast.
pub fn test_providers(name: &str, timeout: Duration) -> Vec<DohResult> {
    let handles: Vec<_> = PROVIDERS
        .iter()
        .map(|provider| {
            let name = name.to_owned();
            std::thread::spawn(move || ask(provider, &name, timeout))
        })
        .collect();
    handles
        .into_iter()
        .zip(PROVIDERS.iter())
        .map(|(handle, provider)| {
            handle.join().unwrap_or_else(|_| DohResult {
                id: provider.id.into(),
                name: provider.name.into(),
                url: provider.url.into(),
                ms: None,
                addresses: Vec::new(),
                error: Some("the test stopped".into()),
            })
        })
        .collect()
}

fn ask(provider: &DohProvider, name: &str, timeout: Duration) -> DohResult {
    let mut result = DohResult {
        id: provider.id.into(),
        name: provider.name.into(),
        url: provider.url.into(),
        ms: None,
        addresses: Vec::new(),
        error: None,
    };
    let query = match build_query(0, name) {
        Ok(query) => query,
        Err(error) => {
            result.error = Some(error);
            return result;
        }
    };
    let seconds = timeout.as_secs().max(1).to_string();
    let started = Instant::now();
    let mut command = process::curl();
    command.args([
        "-s",
        "-m",
        &seconds,
        "-H",
        "content-type: application/dns-message",
        "-H",
        "accept: application/dns-message",
        "--data-binary",
        "@-",
        provider.url,
    ]);
    let output = process::start(&mut command, Stdio::piped()).and_then(|mut running| {
        if let Some(mut stdin) = running.take_stdin() {
            use std::io::Write;
            stdin.write_all(&query)?;
        }
        // curl ends itself after `seconds`; this is for one that doesn't.
        running.finish(Some(timeout + Duration::from_secs(5)), None)
    });
    let elapsed = started.elapsed();
    match output {
        Ok(output) if output.status.success() => match parse_response(&output.stdout) {
            Ok((0, addresses)) => {
                result.ms = Some(elapsed.as_secs_f64() * 1000.0);
                result.addresses = addresses;
            }
            Ok((code, _)) => result.error = Some(format!("answered with error code {code}")),
            Err(error) => result.error = Some(error),
        },
        Ok(output) => {
            result.error = Some(match output.status.code() {
                Some(28) => "No answer in time".into(),
                Some(6) => "Its name doesn't resolve on this network".into(),
                Some(7) => "The connection was refused".into(),
                Some(35) | Some(56) => "The connection was cut".into(),
                _ => "It couldn't be reached".into(),
            })
        }
        Err(error) => result.error = Some(format!("can't run curl: {error}")),
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    // Fakes the system tool with a shell script, so it runs on Unix only.
    #[cfg(unix)]
    fn script(dir: &Path, name: &str, body: &str) -> PathBuf {
        let path = dir.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn the_profile_names_the_provider_and_its_addresses() {
        let quad9 = provider("quad9").unwrap();
        let profile = mobileconfig(quad9);
        assert!(profile.contains("<string>https://dns.quad9.net/dns-query</string>"));
        assert!(profile.contains("<string>9.9.9.9</string>"));
        assert!(profile.contains("<string>com.apple.dnsSettings.managed</string>"));
        assert!(profile.contains("<string>com.netwend.encrypted-dns.quad9</string>"));
        assert!(profile.contains("<string>System</string>"));
        // The same profile twice is the same file, so it replaces itself.
        assert_eq!(profile, mobileconfig(quad9));
        assert_ne!(uuid("a"), uuid("b"));
        assert_eq!(uuid("a").len(), 36);
    }

    #[test]
    fn finds_netwends_profile_among_installed_ones() {
        let none = r#"{"_items":[{"spconfigprofile_profile_identifier":"com.apple.ManagedSettings.macOS.7BE"}]}"#;
        assert_eq!(installed_provider(none), None);
        let ours = r#"{"_items":[{"_name":"com.apple.dnsSettings.managed","spconfigprofile_payload_identifier":"com.netwend.encrypted-dns.cloudflare"}],"spconfigprofile_profile_identifier":"com.netwend.encrypted-dns"}"#;
        assert_eq!(installed_provider(ours).as_deref(), Some("cloudflare"));
    }

    #[test]
    #[cfg(unix)]
    fn download_writes_and_opens_the_profile() {
        let dir = tempfile::tempdir().unwrap();
        let opened = dir.path().join("opened");
        let open = script(
            dir.path(),
            "open",
            &format!("echo \"$1\" >> '{}'", opened.display()),
        );
        let profiler = script(dir.path(), "profiler", "echo '{}'");
        let dns = EncryptedDns::with_tools(profiler, open, &dir.path().join("data"));
        let state = dns.download(provider("cloudflare").unwrap()).unwrap();
        assert_eq!(state.installed, None);
        let file = state.downloaded.expect("the profile waits to be installed");
        assert!(
            std::fs::read_to_string(&file)
                .unwrap()
                .contains("cloudflare-dns.com")
        );
        let calls = std::fs::read_to_string(opened).unwrap();
        assert!(calls.contains(FILE_NAME) && calls.contains("Profiles-Settings"));
    }

    /// Listing the profiles takes seconds: Removing when nothing is
    /// installed lists them once, not twice.
    #[test]
    #[cfg(unix)]
    fn removing_nothing_lists_the_profiles_once() {
        let dir = tempfile::tempdir().unwrap();
        let asked = dir.path().join("asked");
        let open = script(dir.path(), "open", "true");
        let profiler = script(
            dir.path(),
            "profiler",
            &format!("echo x >> '{}'; echo '{{}}'", asked.display()),
        );
        let dns = EncryptedDns::with_tools(profiler, open, &dir.path().join("data"));
        assert_eq!(dns.remove().unwrap().installed, None);
        assert_eq!(std::fs::read_to_string(asked).unwrap().lines().count(), 1);
    }

    #[test]
    #[cfg(unix)]
    fn an_installed_profile_clears_the_download() {
        let dir = tempfile::tempdir().unwrap();
        let open = script(dir.path(), "open", "true");
        let profiler = script(
            dir.path(),
            "profiler",
            "echo '\"com.netwend.encrypted-dns.google\"'",
        );
        let data = dir.path().join("data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join(FILE_NAME), "x").unwrap();
        let dns = EncryptedDns::with_tools(profiler, open, &data);
        let state = dns.state().unwrap();
        assert_eq!(state.installed.as_deref(), Some("google"));
        assert_eq!(state.downloaded, None);
        assert!(!data.join(FILE_NAME).exists());
        // Without a password prompt, removing it is refused, not faked.
        assert!(dns.remove().is_err());
    }
}
