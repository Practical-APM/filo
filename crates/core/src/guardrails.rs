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
    ".env.development",
    ".env.staging",
    ".env.test",
    ".npmrc",
    ".pypirc",
    ".netrc",
    ".git-credentials",
    "known_hosts",
    "authorized_keys",
    "master.key",
    "credentials.json",
    "service-account.json",
];

const DEFAULT_SENSITIVE_EXTENSIONS: &[&str] = &[
    "pem", "key", "kdbx", "kdb", "1pux", "ppk", "p12", "pfx", "jks", "keystore", "ovpn", "tfvars",
];

const DEFAULT_SENSITIVE_SCREEN_APPS: &[&str] = &[
    "1password",
    "bitwarden",
    "lastpass",
    "dashlane",
    "keepass",
    "keychain access",
    "keychain",
    "com.apple.passwords",
    "apple passwords",
    "credential manager",
    "enpass",
    "keeper",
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
    let mut skip_next_auth_tok = false;
    let mut in_pem_block = false;
    for tok in raw.split_whitespace() {
        let upper = tok.to_ascii_uppercase();
        if upper.contains("-----BEGIN") {
            in_pem_block = true;
            continue;
        }
        if in_pem_block {
            if upper.contains("-----END") {
                in_pem_block = false;
                continue;
            }
            // Note: header line `-----BEGIN PRIVATE KEY-----` ends with `-----` too!
            continue;
        }
        if upper.contains("-----END") || upper == "KEY-----" {
            continue;
        }
        if skip_next_auth_tok {
            skip_next_auth_tok = false;
            continue;
        }

        let trimmed = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-');
        let lower = trimmed.to_ascii_lowercase();
        let raw_lower = tok.to_ascii_lowercase();

        // Redact `Bearer <token>` / `Basic <token>` header pairs.
        if (lower == "bearer" || lower == "basic") && raw_lower == lower {
            skip_next_auth_tok = true;
            continue;
        }

        // Redact database/service URLs containing inline credentials (`postgres://user:pass@host`).
        if (raw_lower.starts_with("postgres://")
            || raw_lower.starts_with("postgresql://")
            || raw_lower.starts_with("mysql://")
            || raw_lower.starts_with("mongodb://")
            || raw_lower.starts_with("mongodb+srv://")
            || raw_lower.starts_with("redis://")
            || raw_lower.starts_with("amqp://"))
            && raw_lower.contains('@')
        {
            continue;
        }

        // Redact well-known API/token prefixes.
        if trimmed.len() >= 16
            && (lower.starts_with("sk-")
                || lower.starts_with("sk_")
                || lower.starts_with("rk_live_")
                || lower.starts_with("ghp_")
                || lower.starts_with("gho_")
                || lower.starts_with("ghs_")
                || lower.starts_with("ghr_")
                || lower.starts_with("github_pat_")
                || lower.starts_with("glpat-")
                || lower.starts_with("xoxb-")
                || lower.starts_with("xoxp-")
                || lower.starts_with("xapp-")
                || lower.starts_with("npm_")
                || lower.starts_with("pypi-")
                || lower.starts_with("whsec_")
                || trimmed.starts_with("AKIA")
                || trimmed.starts_with("ASIA")
                || trimmed.starts_with("AIza")
                || lower.starts_with("eyj"))
        {
            continue;
        }

        // Redact key=value secret assignments (`password=foo`, `token:bar`, `authorization:`).
        if raw_lower.contains("password=")
            || raw_lower.contains("password:")
            || raw_lower.contains("passwd=")
            || raw_lower.contains("pwd=")
            || raw_lower.contains("secret=")
            || raw_lower.contains("secret:")
            || raw_lower.contains("token=")
            || raw_lower.contains("access_token=")
            || raw_lower.contains("client_secret=")
            || raw_lower.contains("private_key=")
            || raw_lower.contains("apikey=")
            || raw_lower.contains("api_key=")
            || raw_lower.starts_with("authorization:")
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

    if DEFAULT_SENSITIVE_EXACT_NAMES.contains(&lower_name.as_str())
        || lower_name == ".env"
        || lower_name.starts_with(".env.")
        || lower_name.ends_with(".keychain-db")
    {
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
            "Send Horizon NDA to Sarah Bearer ghp_1234567890abcdef9999 postgres://admin:pass@db.internal:5432/prod AIzaSyD1234567890abcdef1234 glpat-1234567890abcdefghij -----BEGIN PRIVATE KEY----- MIIEvgIBADANBgk -----END PRIVATE KEY----- token=abc12345 sk-live1234567890abcdef 4111222233334444 123-45-6789",
        );
        assert!(cleaned.contains("Horizon"));
        assert!(cleaned.contains("Sarah"));
        assert!(!cleaned.contains("Bearer"));
        assert!(!cleaned.contains("ghp_"));
        assert!(!cleaned.contains("postgres://"));
        assert!(!cleaned.contains("AIza"));
        assert!(!cleaned.contains("glpat-"));
        assert!(!cleaned.contains("MIIEvgIBADANBgk"));
        assert!(!cleaned.contains("sk-live"));
        assert!(!cleaned.contains("token="));
        assert!(!cleaned.contains("4111222233334444"));
        assert!(!cleaned.contains("123-45-6789"));

        assert!(is_sensitive_screen_context(
            Some("Passwords"),
            Some("com.apple.Passwords"),
            None,
            &[]
        ));
        assert!(is_sensitive_path(
            "/Users/alice/app/.env.staging",
            ".env.staging",
            &[]
        ));
        assert!(is_sensitive_path("/Users/alice/.npmrc", ".npmrc", &[]));
        assert!(is_sensitive_path(
            "/Users/alice/infra/prod.tfvars",
            "prod.tfvars",
            &[]
        ));
    }
}
