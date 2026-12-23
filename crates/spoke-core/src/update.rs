use std::process::{Command, Stdio};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    GitHub,
    SourceCode,
    Website,
    Coffee,
    Download,
}

impl Link {
    pub fn url(self) -> &'static str {
        match self {
            Link::GitHub => "https://github.com/danny19862025/spoke",
            // The code this copy of Spoke was built from.
            Link::SourceCode => concat!("https://github.com/danny19862025/spoke/tree/v", env!("CARGO_PKG_VERSION")),
            Link::Website => "https://danny19862025.github.io/spoke/",
            Link::Coffee => "https://buymeacoffee.com/danny1986",
            Link::Download => "https://github.com/danny19862025/spoke/releases/latest",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum UpdateStatus {
    #[default]
    Unchecked,
    Checking,
    UpToDate,
    Available(String),
    Failed,
}

impl UpdateStatus {
    pub fn message(&self) -> String {
        match self {
            UpdateStatus::Unchecked => "Check for a newer version".into(),
            UpdateStatus::Checking => "Checking for updates".into(),
            UpdateStatus::UpToDate => "You have the latest version".into(),
            UpdateStatus::Available(version) => format!("Spoke {version} is available"),
            UpdateStatus::Failed => "Could not check. Try again when you are online".into(),
        }
    }
}

/// Asks GitHub for the latest release with the given `curl`. This can take seconds, so call it away
/// from the thread that draws. GitHub answers with a redirect that has the version at its end.
pub fn check(mut curl: Command) -> UpdateStatus {
    let answer = curl
        .args(["-fsSI", "--proto", "=https", "--max-time", "10", Link::Download.url()])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output();
    match answer {
        Ok(answer) if answer.status.success() => latest_version(&String::from_utf8_lossy(&answer.stdout))
            .map_or(UpdateStatus::Failed, |latest| compare(latest, VERSION)),
        _ => UpdateStatus::Failed,
    }
}

fn latest_version(headers: &str) -> Option<&str> {
    let location = headers.lines().filter_map(|line| line.split_once(':')).find(|(name, _)| name.eq_ignore_ascii_case("location"))?.1;
    let (_, version) = location.trim().rsplit_once("/tag/v")?;
    numbers(version).map(|_| version)
}

fn compare(latest: &str, current: &str) -> UpdateStatus {
    if numbers(latest) > numbers(current) {
        UpdateStatus::Available(latest.into())
    } else {
        UpdateStatus::UpToDate
    }
}

fn numbers(version: &str) -> Option<Vec<u32>> {
    version.split('.').map(|part| part.parse().ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_version_in_the_redirect_to_the_latest_release() {
        let answer = "HTTP/1.1 302 Found\r\nServer: github.com\r\nLocation: https://github.com/danny19862025/spoke/releases/tag/v0.2.0\r\n\r\n";
        assert_eq!(latest_version(answer), Some("0.2.0"));
        assert_eq!(latest_version(&answer.replace("Location", "location")), Some("0.2.0"));
    }

    #[test]
    fn an_answer_without_a_release_has_no_version() {
        assert_eq!(latest_version(""), None);
        assert_eq!(latest_version("location: https://github.com/danny19862025/spoke/releases\r\n"), None);
        assert_eq!(latest_version("location: https://github.com/danny19862025/spoke/releases/tag/nightly\r\n"), None);
    }

    #[test]
    fn only_a_higher_version_is_an_update() {
        assert_eq!(compare("0.10.0", "0.9.3"), UpdateStatus::Available("0.10.0".into()));
        assert_eq!(compare("1.0.0", "0.9.3"), UpdateStatus::Available("1.0.0".into()));
        assert_eq!(compare("0.2.0", "0.2.0"), UpdateStatus::UpToDate);
        assert_eq!(compare("0.1.9", "0.2.0"), UpdateStatus::UpToDate);
    }

    #[test]
    fn a_missing_program_is_a_failed_check() {
        assert_eq!(check(Command::new("spoke-no-such-program")), UpdateStatus::Failed);
    }
}
