//! Sensitive-file Vault Guardrails for Fi/o.
//!
//! Protects users from accidentally surfacing or attaching private credentials,
//! SSH keys, seed phrases, or password vaults inside the overlay or MCP tools.
//! Enabled by default; users can customize or toggle it cleanly inside Command Center.

use std::path::Path;

use crate::search::SearchResult;

const DEFAULT_SENSITIVE_DIR_SEGMENTS: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".aws",
    ".kube",
    ".azure",
    "keychain",
    "keychains",
    "password",
    "passwords",
    "1password",
    "bitwarden",
    "keepass",
    "wallets",
    "vaults",
];

const DEFAULT_SENSITIVE_NAME_TOKENS: &[&str] = &[
    "password",
    "credential",
    "secret",
    "seed_phrase",
    "seedphrase",
    "seed-phrase",
    "recovery_key",
    "recovery-key",
    "recovery_phrase",
    "recovery-phrase",
    "private_key",
    "private-key",
    "id_rsa",
    "id_ed25519",
    "id_ecdsa",
    "id_dsa",
];

const DEFAULT_SENSITIVE_EXACT_NAMES: &[&str] = &[
    ".env",
    ".env.local",
    ".env.production",
    ".netrc",
    "known_hosts",
    "authorized_keys",
    "master.key",
];

const DEFAULT_SENSITIVE_EXTENSIONS: &[&str] = &[
    "pem", "key", "kdbx", "1pux", "ppk", "p12", "pfx", "jks", "keystore", "ovpn",
];

const DEFAULT_SENSITIVE_SCREEN_APPS: &[&str] = &[
    "1password",
    "bitwarden",
    "lastpass",
    "dashlane",
    "keepass",
    "keychain access",
    "keychain",
    "nordpass",
    "proton pass",
    "authenticator",
    "authy",
    "tor browser",
];

const DEFAULT_SENSITIVE_SCREEN_TITLES: &[&str] = &[
    "private browsing",
    "incognito",
    "inprivate",
    "password manager",
    "enter password",
    "master password",
    "seed phrase",
    "recovery phrase",
    "two-factor authentication",
    "2fa backup",
    "api keys",
    "secret key",
];

/// Returns `true` when the active foreground app or window should never be read for screen context.
pub fn is_sensitive_screen_context(
    app_name: Option<&str>,
    bundle_id: Option<&str>,
    window_title: Option<&str>,
    custom_terms: &[String],
) -> bool {
    let app = app_name.unwrap_or("").trim().to_ascii_lowercase();
    let bundle = bundle_id.unwrap_or("").trim().to_ascii_lowercase();
    let title = window_title.unwrap_or("").trim().to_ascii_lowercase();

    if DEFAULT_SENSITIVE_SCREEN_APPS
        .iter()
        .any(|k| app.contains(k) || bundle.contains(k))
    {
        return true;
    }

    if DEFAULT_SENSITIVE_SCREEN_TITLES
        .iter()
        .any(|k| title.contains(k))
    {
        return true;
    }

    for custom in custom_terms {
        let needle = custom.trim().to_ascii_lowercase();
        if needle.len() >= 2
            && (app.contains(&needle) || bundle.contains(&needle) || title.contains(&needle))
        {
            return true;
        }
    }

    false
}

/// Deterministically redact credential-like tokens, long card numbers, SSNs, and `secret=` values
/// before screen snippets ever reach query expansion or ASR biasing.
pub fn scrub_secrets(raw: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for tok in raw.split_whitespace() {
        let trimmed = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-');
        let lower = trimmed.to_ascii_lowercase();

        // Redact well-known key/token prefixes (`sk-...`, `ghp_...`, `xoxb-...`, `AKIA...`, JWTs).
        if trimmed.len() >= 16
            && (lower.starts_with("sk-")
                || lower.starts_with("sk_")
                || lower.starts_with("ghp_")
                || lower.starts_with("gho_")
                || lower.starts_with("xoxb-")
                || lower.starts_with("xoxp-")
                || trimmed.starts_with("AKIA")
                || lower.starts_with("eyj"))
        {
            continue;
        }

        // Redact key=value secret assignments (`password=foo`, `token:bar`).
        if lower.contains("password=")
            || lower.contains("password:")
            || lower.contains("secret=")
            || lower.contains("secret:")
            || lower.contains("token=")
            || lower.contains("apikey=")
            || lower.contains("api_key=")
        {
            continue;
        }

        // Redact long digit strings (13..19 digits like cards) or SSN-shaped values (`123-45-6789`).
        let digit_count = trimmed.chars().filter(|c| c.is_ascii_digit()).count();
        if digit_count >= 13 {
            continue;
        }
        let ssn_shape = trimmed.len() == 11
            && trimmed.as_bytes()[3] == b'-'
            && trimmed.as_bytes()[6] == b'-'
            && digit_count == 9;
        if ssn_shape {
            continue;
        }

        out.push(tok.to_string());
    }
    out.join(" ")
}

/// Returns `true` when a file path or filename belongs to a sensitive credential/vault location.
pub fn is_sensitive_path(uri: &str, filename: &str, custom_terms: &[String]) -> bool {
    let lower_uri = uri.replace('\\', "/").to_ascii_lowercase();
    let lower_name = filename.trim().to_ascii_lowercase();

    if DEFAULT_SENSITIVE_EXACT_NAMES.contains(&lower_name.as_str()) {
        return true;
    }

    if let Some(ext) = Path::new(&lower_name).extension().and_then(|e| e.to_str()) {
        if DEFAULT_SENSITIVE_EXTENSIONS.contains(&ext) {
            return true;
        }
    }

    // Check normalized path segments for sensitive folders (`.ssh`, `Passwords`, `Keychains`).
    for segment in lower_uri.split('/') {
        let seg = segment.trim();
        if seg.is_empty() {
            continue;
        }
        if DEFAULT_SENSITIVE_DIR_SEGMENTS.contains(&seg) {
            return true;
        }
    }

    // Check filename stems and whole URI for sensitive credential keywords.
    for token in DEFAULT_SENSITIVE_NAME_TOKENS {
        if lower_name.contains(token) {
            return true;
        }
    }

    // Common seed/recovery combinations in filename (`wallet_seed.txt`, `crypto-seed.md`).
    if (lower_name.contains("seed")
        && !lower_name.contains("feedback")
        && !lower_name.contains("seeded"))
        && (lower_name.contains("wallet")
            || lower_name.contains("crypto")
            || lower_name.contains("phrase")
            || lower_name.contains("backup")
            || lower_name.contains("recovery")
            || lower_name.starts_with("seed"))
    {
        return true;
    }

    for custom in custom_terms {
        let needle = custom.trim().to_ascii_lowercase();
        if needle.len() >= 2 && (lower_name.contains(&needle) || lower_uri.contains(&needle)) {
            return true;
        }
    }

    false
}

/// Remove sensitive-vault results in place when the guardrail is active.
pub fn filter_sensitive_results(results: &mut Vec<SearchResult>, custom_terms: &[String]) {
    results.retain(|r| !is_sensitive_path(&r.uri, &r.filename, custom_terms));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_default_sensitive_files_and_folders() {
        assert!(is_sensitive_path(
            "/Users/alice/.ssh/id_ed25519",
            "id_ed25519",
            &[]
        ));
        assert!(is_sensitive_path(
            "/Users/alice/Documents/Passwords/bank_pins.txt",
            "bank_pins.txt",
            &[]
        ));
        assert!(is_sensitive_path(
            "/Users/alice/Library/Keychains/login.keychain-db",
            "login.keychain-db",
            &[]
        ));
        assert!(is_sensitive_path(
            "/Users/alice/Downloads/aws_credentials.csv",
            "aws_credentials.csv",
            &[]
        ));
        assert!(is_sensitive_path(
            "/Users/alice/Desktop/prod_secrets.json",
            "prod_secrets.json",
            &[]
        ));
        assert!(is_sensitive_path(
            "/Users/alice/Desktop/seed_recovery.txt",
            "seed_recovery.txt",
            &[]
        ));
        assert!(is_sensitive_path(
            "/Users/alice/Desktop/deploy.pem",
            "deploy.pem",
            &[]
        ));
    }

    #[test]
    fn allows_everyday_documents_and_enforces_custom_terms() {
        assert!(!is_sensitive_path(
            "/Users/alice/Documents/Q4_Board_Deck.pdf",
            "Q4_Board_Deck.pdf",
            &[]
        ));
        assert!(!is_sensitive_path(
            "/Users/alice/Documents/Invoice_8849.xlsx",
            "Invoice_8849.xlsx",
            &[]
        ));
        assert!(!is_sensitive_path(
            "/Users/alice/Filo/docs/GUARDRAILS.md",
            "GUARDRAILS.md",
            &[]
        ));
        assert!(is_sensitive_path(
            "/Users/alice/Documents/Board_Tax_Filing_2026.pdf",
            "Board_Tax_Filing_2026.pdf",
            &["tax_filing".to_string()]
        ));
    }

    #[test]
    fn blocks_sensitive_screen_apps_and_scrubs_secrets() {
        assert!(is_sensitive_screen_context(
            Some("1Password"),
            Some("com.1password.1password"),
            Some("Vault"),
            &[]
        ));
        assert!(is_sensitive_screen_context(
            Some("Google Chrome"),
            None,
            Some("Bank Login - Incognito"),
            &[]
        ));
        assert!(!is_sensitive_screen_context(
            Some("Gmail"),
            None,
            Some("Re: Horizon Labs Series A NDA"),
            &[]
        ));

        let cleaned = scrub_secrets(
            "Send Horizon NDA to Sarah token=abc12345 sk-live1234567890abcdef 4111222233334444 123-45-6789",
        );
        assert!(cleaned.contains("Horizon"));
        assert!(cleaned.contains("Sarah"));
        assert!(!cleaned.contains("sk-live"));
        assert!(!cleaned.contains("token="));
        assert!(!cleaned.contains("4111222233334444"));
        assert!(!cleaned.contains("123-45-6789"));
    }
}
