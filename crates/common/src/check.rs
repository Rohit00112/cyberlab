//! Refuses to start production with missing or placeholder secrets.
const PLACEHOLDERS: [&str; 6] = ["change-me", "dev-secret", "dev-only", "admin", "<", "${"];
const REQUIRED: [&str; 5] = ["DATABASE_URL", "OIDC_ISSUER_URL", "OIDC_CLIENT_ID", "OIDC_CLIENT_SECRET", "APP_SECRET"];

/// Returns one line for each problem. Values are never included.
pub fn verify(get: impl Fn(&str) -> Option<String>) -> Vec<String> {
    let production = get("ENVIRONMENT").is_some_and(|v| v.trim().eq_ignore_ascii_case("production"));
    let mut problems = Vec::new();
    for name in REQUIRED {
        match get(name).filter(|value| !value.is_empty()) {
            None => problems.push(format!("missing required env var: {name}")),
            Some(value) if production && PLACEHOLDERS.iter().any(|p| value.contains(p)) => {
                problems.push(format!("placeholder secret present in production: {name}"));
            }
            Some(_) => {}
        }
    }
    if production && get("APP_SECRET").is_some_and(|value| !value.is_empty() && value.len() < 32) {
        problems.push("APP_SECRET needs at least 32 characters in production".into());
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(environment: &str, secret: &str) -> impl Fn(&str) -> Option<String> {
        let (environment, secret) = (environment.to_owned(), secret.to_owned());
        move |name| match name {
            "ENVIRONMENT" => Some(environment.clone()),
            "APP_SECRET" => Some(secret.clone()),
            "DATABASE_URL" => Some("postgres://app:pw@db/cyberlab".into()),
            "OIDC_ISSUER_URL" => Some("https://auth.example.org/realms/cyberlab".into()),
            "OIDC_CLIENT_ID" => Some("api".into()),
            "OIDC_CLIENT_SECRET" => Some("s3cr3t-value".into()),
            _ => None,
        }
    }

    #[test]
    fn placeholders_are_refused_only_in_production() {
        assert!(verify(env("development", "change-me")).is_empty());
        let problems = verify(env(" Production ", "change-me-change-me-change-me-change-me"));
        assert_eq!(problems, ["placeholder secret present in production: APP_SECRET"]);
        assert!(verify(env("production", &"k".repeat(32))).is_empty());
        assert_eq!(verify(env("production", "short")).len(), 1);
    }

    #[test]
    fn missing_values_are_reported_everywhere() {
        assert_eq!(verify(|_| None).len(), REQUIRED.len());
    }
}
