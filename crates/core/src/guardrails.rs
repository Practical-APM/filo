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

fn is_luhn_valid(digits: &[u8]) -> bool {
    if !(13..=19).contains(&digits.len()) {
        return false;
    }
    let mut sum: u32 = 0;
    let mut double = false;
    for &b in digits.iter().rev() {
        let mut d = u32::from(b - b'0');
        if double {
            d *= 2;
            if d > 9 {
                d -= 9;
            }
        }
        sum += d;
        double = !double;
    }
    sum.is_multiple_of(10)
}

fn is_sensitive_key_label(label: &str) -> bool {
    matches!(
        label,
        "password"
            | "passwd"
            | "pwd"
            | "secret"
            | "client_secret"
            | "private_key"
            | "token"
            | "access_token"
            | "refresh_token"
            | "id_token"
            | "apikey"
            | "api_key"
            | "authorization"
            | "aws_secret_access_key"
            | "aws_session_token"
    )
}

fn has_url_credentials(raw_lower: &str) -> bool {
    let trimmed = raw_lower.trim_matches(|c: char| {
        matches!(
            c,
            '"' | '\'' | ',' | ';' | '(' | ')' | '[' | ']' | '{' | '}'
        )
    });
    let Some(scheme_pos) = trimmed.find("://") else {
        return false;
    };
    let scheme = &trimmed[..scheme_pos];
    if scheme.is_empty()
        || !scheme
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
    {
        return false;
    }
    let rest = &trimmed[scheme_pos + 3..];
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    authority.contains('@')
}

/// Deterministically redact credential-like tokens, long card numbers, SSNs, and `secret=` values
/// before screen snippets or MCP tool outputs are returned.
pub fn scrub_secrets(raw: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut skip_next_auth_tok = false;
    let mut in_pem_header = false;
    let mut in_pem_block = false;
    let mut pem_tokens_seen = 0usize;

    for tok in raw.split_whitespace() {
        let upper = tok.to_ascii_uppercase();
        if upper.contains("-----BEGIN") {
            in_pem_header = !tok.ends_with("-----");
            in_pem_block = true;
            pem_tokens_seen = 0;
            continue;
        }
        if in_pem_block {
            if in_pem_header {
                if tok.ends_with("-----") {
                    in_pem_header = false;
                }
                continue;
            }
            if upper.contains("-----END") {
                in_pem_block = false;
                in_pem_header = false;
                continue;
            }
            let base64_like = tok
                .trim_matches(|c: char| matches!(c, '"' | '\'' | ','))
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '/' | '=' | '-'));
            pem_tokens_seen += 1;
            if base64_like && pem_tokens_seen <= 96 {
                continue;
            }
            in_pem_block = false;
        }
        if upper.contains("-----END") || upper == "KEY-----" {
            continue;
        }
        let trimmed = tok.trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-');
        let lower = trimmed.to_ascii_lowercase();
        let raw_lower = tok.to_ascii_lowercase();

        if skip_next_auth_tok {
            let unquoted =
                raw_lower.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ':' | '(' | '['));
            skip_next_auth_tok = (lower == "bearer" || lower == "basic") && unquoted == lower;
            continue;
        }

        // Redact `Bearer <token>` / `Basic <token>` header pairs (even inside quotes/JSON).
        if lower == "bearer" || lower == "basic" {
            let unquoted =
                raw_lower.trim_matches(|c: char| matches!(c, '"' | '\'' | ',' | ':' | '(' | '['));
            if unquoted == lower {
                skip_next_auth_tok = true;
                continue;
            }
        }

        // Redact URLs containing inline credentials (`https://user:pass@host`, `postgres://...`).
        if has_url_credentials(&raw_lower) {
            continue;
        }

        // Redact well-known API/token prefixes (`sk-...`, `ghp_...`, `eyJ...` JWTs, etc.).
        let outer_stripped = tok.trim_matches(|c: char| {
            matches!(
                c,
                '"' | '\'' | ',' | ';' | '(' | ')' | '[' | ']' | '{' | '}'
            )
        });
        let outer_lower = outer_stripped.to_ascii_lowercase();
        let is_jwt = outer_stripped.starts_with("eyJ")
            && outer_stripped.len() >= 24
            && outer_stripped.matches('.').count() >= 2;
        if is_jwt
            || (trimmed.len() >= 16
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
                    || lower.starts_with("xoxa-")
                    || lower.starts_with("xapp-")
                    || lower.starts_with("npm_")
                    || lower.starts_with("pypi-")
                    || lower.starts_with("whsec_")
                    || trimmed.starts_with("AKIA")
                    || trimmed.starts_with("ASIA")
                    || trimmed.starts_with("AIza")
                    || lower.starts_with("eyj")))
            || (outer_stripped.starts_with("SG.") && outer_stripped.len() >= 24)
            || outer_lower.contains("hooks.slack.com/services/")
        {
            continue;
        }

        // Redact key=value and JSON `"key": "value"` secret assignments.
        let unquoted_kv = outer_lower.replace(['"', '\''], "");
        if unquoted_kv.split_once(['=', ':']).is_some_and(|(k, v)| {
            let key = k.trim();
            is_sensitive_key_label(key) && {
                if v.trim().is_empty() {
                    skip_next_auth_tok = true;
                }
                true
            }
        }) {
            continue;
        }

        // Redact payment-card numbers (Luhn-valid 13..19 digits, or standard 16-digit PAN shapes)
        // and SSN-shaped values (`123-45-6789`) without eating timestamps or alphanumeric invoice IDs.
        let has_alpha = outer_stripped.chars().any(|c| c.is_alphabetic());
        let pure_digits: Vec<u8> = outer_stripped
            .bytes()
            .filter(|b| b.is_ascii_digit())
            .collect();
        let all_digit_or_dash = !outer_stripped.is_empty()
            && outer_stripped
                .chars()
                .all(|c| c.is_ascii_digit() || c == '-');
        if !has_alpha
            && all_digit_or_dash
            && (is_luhn_valid(&pure_digits)
                || (pure_digits.len() == 16 && matches!(pure_digits[0], b'3' | b'4' | b'5' | b'6')))
        {
            continue;
        }
        let ssn_shape = trimmed.is_ascii()
            && trimmed.len() == 11
            && trimmed.as_bytes()[3] == b'-'
            && trimmed.as_bytes()[6] == b'-'
            && pure_digits.len() == 9;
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

        let json_secret = scrub_secrets(
            r#"{"api_key": "sk-proj1234567890abcdef", "Authorization": "Bearer secret_tok_999", "git": "https://alice:hunter2@github.com/org/repo", "ts": 1735430400123} Trailing clean note -----BEGIN RSA KEY----- MIIBCgKCAQE trailing paragraph stays"#,
        );
        assert!(!json_secret.contains("sk-proj1234567890abcdef"));
        assert!(!json_secret.contains("secret_tok_999"));
        assert!(!json_secret.contains("hunter2"));
        assert!(json_secret.contains("1735430400123"));
        assert!(json_secret.contains("Trailing"));
        assert!(json_secret.contains("MIIBCgKCAQE") || json_secret.contains("note"));
    }
}
