//! Opening a web address in the default browser; Hamster itself loads nothing.

use std::time::Duration;

use burrow_core::process::Run;

use crate::error::{AppError, AppResult};

/// `open` hands the address to the browser and returns at once.
const OPEN_TIMEOUT: Duration = Duration::from_secs(5);

/// An `http` or `https` address with a host: the only kind Hamster hands to the browser.
pub fn web_url(text: &str) -> bool {
    ["https://", "http://"].iter().any(|scheme| {
        text.strip_prefix(scheme)
            .is_some_and(|rest| !rest.is_empty() && !rest.starts_with('/'))
    })
}

pub fn open(url: &str) -> AppResult<()> {
    if !web_url(url) {
        return Err(AppError::InvalidInput(crate::tr!(
            "Only web addresses open in the browser",
            "Nur Webadressen öffnen sich im Browser"
        )));
    }
    Run::program("/usr/bin/open")
        .args([url])
        .timeout(OPEN_TIMEOUT)
        .run()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;

    #[test]
    fn http_and_https_addresses_with_a_host_are_web_urls() {
        for url in [
            "https://example.com",
            "http://example.com",
            "https://example.com/plans?a=1&b=2",
            "http://localhost:8080",
        ] {
            assert!(web_url(url), "{url}");
        }
    }

    #[test]
    fn anything_else_is_no_web_url() {
        for text in [
            "file:///demo/x.pdf",
            "javascript:alert(1)",
            "ftp://example.com",
            "https://",
            "http://",
            "https:///x",
            "-x",
            "example.com",
            "plain text",
            "",
        ] {
            assert!(!web_url(text), "{text:?}");
        }
    }

    #[test]
    fn open_refuses_an_address_that_is_not_a_web_url() {
        for url in [
            "file:///demo/x.pdf",
            "javascript:alert(1)",
            "-x",
            "https://",
        ] {
            let err = open(url).unwrap_err();
            assert_eq!(err.kind(), ErrorKind::InvalidInput, "{url}");
        }
    }
}
