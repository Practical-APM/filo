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
}
