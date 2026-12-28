//! Secure credential storage through the operating system's credential backend:
//! Windows Credential Manager, macOS Keychain, or Linux Secret Service (D-Bus).
//! API keys are never written to settings files or returned to the UI.

use crate::ai;

const SERVICE: &str = "com.fixpilot.desktop";

fn account(provider: &str) -> String {
    format!("ai-api-key:{}", provider)
}

fn validate_provider(provider: &str) -> Result<String, String> {
    let p = provider.trim().to_lowercase();
    if ai::PROVIDERS.contains(&p.as_str()) {
        Ok(p)
    } else {
        Err(format!("Unknown AI provider: {}", provider))
    }
}

fn entry(provider: &str) -> Result<keyring::Entry, String> {
    let account = account(provider);
    keyring::Entry::new(SERVICE, &account).map_err(|e| format!("Secure credential storage is not available: {}", e))
}

pub fn save_key(provider: &str, key: &str) -> Result<(), String> {
    let provider = validate_provider(provider)?;
    let key = key.trim();
    if key.is_empty() {
        return Err("The API key is empty.".into());
    }
    if key.len() > 8192 {
        return Err("The API key is too long.".into());
    }
    if key.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("The API key contains spaces or control characters.".into());
    }
    entry(&provider)?.set_password(key).map_err(|e| format!("Could not save the API key in the system credential store: {}", e))
}

pub fn get_key(provider: &str) -> Result<Option<String>, String> {
    let provider = validate_provider(provider)?;
    match entry(&provider)?.get_password() {
        Ok(key) if !key.trim().is_empty() => Ok(Some(key)),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("Could not read the API key from the system credential store: {}", e)),
    }
}

pub fn delete_key(provider: &str) -> Result<bool, String> {
    let provider = validate_provider(provider)?;
    match entry(&provider)?.delete_credential() {
        Ok(()) => Ok(true),
        Err(keyring::Error::NoEntry) => Ok(false),
        Err(e) => Err(format!("Could not delete the API key from the system credential store: {}", e)),
    }
}

pub fn has_key(provider: &str) -> bool {
    matches!(get_key(provider), Ok(Some(_)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unknown_providers_and_bad_keys() {
        assert!(validate_provider("openai").is_ok());
        assert!(validate_provider("something-else").is_err());
        assert!(save_key("openai", "   ").is_err());
        assert!(save_key("openai", "sk-abc def").is_err());
        assert!(save_key("unknown", "sk-abc").is_err());
    }
}
