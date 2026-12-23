//! Own wording for notification messages and account emails. Each one can get
//! its own title and text, written with {{ variables }} (minijinja, the same
//! syntax as Jinja). Notifications use them for Discord, Slack, the webhook
//! and email alike; account emails use the title as subject. An empty or
//! broken template falls back to the built-in wording.

use std::collections::BTreeMap;

use minijinja::Environment;
use serde_json::Value;

pub const TITLE_MAX: usize = 256;
pub const BODY_MAX: usize = 2000;
/// Email bodies can hold Markdown or HTML, so they may be longer.
pub const EMAIL_BODY_MAX: usize = 20_000;

/// Variables every account email has.
pub const ACCOUNT_COMMON: [(&str, &str, &str); 2] = [
    ("site", "Name of the status page", "Example Status"),
    ("username", "Username of the person it goes to", "sam"),
];

/// Variables every email to a subscriber has.
pub const SUBSCRIBER_COMMON: [(&str, &str, &str); 2] = [
    ("site", "Name of the status page", "Example Status"),
    ("email", "The subscriber's email address", "sam@example.com"),
];

/// Variables of the invite email. The person has no username yet.
pub const INVITE_COMMON: [(&str, &str, &str); 2] = [
    ("site", "Name of the status page", "Example Status"),
    ("email", "The address the invite goes to", "sam@example.com"),
];

/// Variables every notification has.
pub const COMMON: [(&str, &str, &str); 3] = [
    ("site", "Name of the status page", "Example Status"),
    (
        "link",
        "Link to the page about it",
        "https://status.example.com/",
    ),
    (
        "affected",
        "Affected services, comma separated",
        "API, Website",
    ),
];

pub struct Template {
    pub id: &'static str,
    pub label: &'static str,
    /// An email about someone's own account instead of a notification.
    pub account: bool,
    /// The built-in wording, written as a template, to start from.
    pub title: &'static str,
    pub body: &'static str,
    /// Name, what it is, and a sample value for the preview.
    pub vars: &'static [(&'static str, &'static str, &'static str)],
}

pub const TEMPLATES: [Template; 23] = [
    Template {
        account: false,
        id: "service_down",
        title: "{{ service }} is down",
        body: "{{ reason }} Down since {{ since }}.",
        label: "Service down",
        vars: &[
            ("service", "Service name", "API"),
            ("reason", "Why it is down", "It answered with status 502 instead of 200."),
            ("since", "When it went down", "1 Dec 2026, 14:05 UTC"),
        ],
    },
    Template {
        account: false,
        id: "service_up",
        title: "{{ service }} is back up",
        body: "It was down for {{ duration }}.",
        label: "Service back up",
        vars: &[
            ("service", "Service name", "API"),
            ("duration", "How long it was down", "12 min"),
        ],
    },
    Template {
        account: false,
        id: "group_down",
        title: "{{ group }} is down",
        body: "{{ service }}: {{ reason }} Down since {{ since }}.",
        label: "Group down",
        vars: &[
            ("group", "Group name", "Websites"),
            ("service", "Service that went down first", "Website"),
            ("reason", "Why it is down", "It did not answer."),
            ("since", "When it went down", "1 Dec 2026, 14:05 UTC"),
            ("services_down", "Services in the group that are down", "Website, Blog"),
        ],
    },
    Template {
        account: false,
        id: "group_up",
        title: "{{ group }} is back up",
        body: "All services are up and running again. It was down for {{ duration }}.",
        label: "Group back up",
        vars: &[
            ("group", "Group name", "Websites"),
            ("duration", "How long it was down", "1 h 4 min"),
        ],
    },
    Template {
        account: false,
        id: "certificate",
        title: "Certificate of {{ service }} runs out soon",
        body: "The HTTPS certificate is valid until {{ expires }}, {{ days_left }} from now. Renew it before then, or visitors get a security warning and the check fails.",
        label: "Certificate runs out",
        vars: &[
            ("service", "Service name", "Website"),
            ("expires", "When the certificate runs out", "8 Dec 2026, 09:00 UTC"),
            ("days_left", "Days left, in words", "7 days"),
        ],
    },
    Template {
        account: false,
        id: "response_slow",
        title: "{{ affected }}: degraded performance",
        body: "{{ details }}",
        label: "Degraded performance",
        vars: &[(
            "details",
            "One line per service with its response time and limit",
            "Responds slowly: 2400 ms, limit 2000 ms.",
        )],
    },
    Template {
        account: false,
        id: "response_normal",
        title: "{{ affected }}: performance back to normal",
        body: "Response times are within the limit again.",
        label: "Performance back to normal",
        vars: &[],
    },
    Template {
        account: false,
        id: "server_limit",
        title: "{{ service }} needs attention",
        body: "{{ details }}",
        label: "Server over a limit",
        vars: &[
            ("service", "Service name", "web-1"),
            (
                "details",
                "One line per figure that reached its limit",
                "Disk / is 92% full, limit 90%.",
            ),
        ],
    },
    Template {
        account: false,
        id: "server_normal",
        title: "{{ service }} is within its limits again",
        body: "{{ details }}",
        label: "Server within its limits again",
        vars: &[
            ("service", "Service name", "web-1"),
            (
                "details",
                "One line per figure that is fine again",
                "Disk / is 71% full.",
            ),
        ],
    },
    Template {
        account: false,
        id: "incident_created",
        title: "New incident: {{ title }}",
        body: "{{ message }}",
        label: "New incident",
        vars: &[
            ("title", "Incident title", "Login problems"),
            ("status", "Status", "Investigating"),
            ("severity", "Severity", "Major"),
            ("message", "The message you posted", "Some people can't log in. We are looking into it."),
        ],
    },
    Template {
        account: false,
        id: "incident_updated",
        title: "Incident update: {{ title }}",
        body: "{{ message }}",
        label: "Incident update",
        vars: &[
            ("title", "Incident title", "Login problems"),
            ("status", "Status", "Identified"),
            ("severity", "Severity", "Major"),
            ("message", "The message you posted", "We found the cause and are working on a fix."),
        ],
    },
    Template {
        account: false,
        id: "incident_resolved",
        title: "Incident resolved: {{ title }}",
        body: "{{ message }}",
        label: "Incident resolved",
        vars: &[
            ("title", "Incident title", "Login problems"),
            ("severity", "Severity", "Major"),
            ("message", "The message you posted", "Everyone can log in again."),
        ],
    },
    Template {
        account: false,
        id: "maintenance_scheduled",
        title: "Maintenance planned: {{ title }}",
        body: "From {{ start }} to {{ end }}.",
        label: "Maintenance planned",
        vars: &[
            ("title", "Maintenance title", "Database upgrade"),
            ("start", "When it starts", "5 Dec 2026, 22:00 UTC"),
            ("end", "When it ends", "5 Dec 2026, 23:00 UTC"),
        ],
    },
    Template {
        account: false,
        id: "maintenance_started",
        title: "Maintenance started: {{ title }}",
        body: "Planned to end at {{ end }}.",
        label: "Maintenance started",
        vars: &[
            ("title", "Maintenance title", "Database upgrade"),
            ("end", "When it ends", "5 Dec 2026, 23:00 UTC"),
        ],
    },
    Template {
        account: false,
        id: "maintenance_completed",
        title: "Maintenance completed: {{ title }}",
        body: "Everything should work normally again.",
        label: "Maintenance completed",
        vars: &[("title", "Maintenance title", "Database upgrade")],
    },
    Template {
        account: false,
        id: "maintenance_cancelled",
        title: "Maintenance cancelled: {{ title }}",
        body: "{{ message }}",
        label: "Maintenance cancelled",
        vars: &[
            ("title", "Maintenance title", "Database upgrade"),
            ("message", "Why it was cancelled", "We moved it to next week."),
        ],
    },
    Template {
        account: true,
        id: "password_reset",
        title: "Reset your password",
        body: "# Reset your password\n\nHi {{ username }}, someone asked to reset the password of your {{ site }} account. Use the button below to choose a new one.",
        label: "Password reset link",
        vars: &[],
    },
    Template {
        account: true,
        id: "user_invite",
        title: "You're invited to {{ site }}",
        body: "# You're invited\n\n{{ inviter }} invited you to help run the {{ site }} status page. Use the button below to pick a username and password.",
        label: "Invite",
        vars: &[("inviter", "Username of the admin who sent the invite", "sam")],
    },
    Template {
        account: true,
        id: "sign_in_code",
        title: "Your code is {{ code }}",
        body: "# Your code\n\nHi {{ username }}, here is your code to {{ purpose }}:",
        label: "Sign-in code",
        vars: &[
            ("code", "The code, also shown big under the text", "482913"),
            ("purpose", "What the code is for", "sign in"),
        ],
    },
    Template {
        account: true,
        id: "new_sign_in",
        title: "New sign-in to your account",
        body: "# New sign-in detected\n\nSomeone signed in to your {{ site }} account from a new place.\n\n- IP address: {{ ip }}\n- Device: {{ device }}\n- Time: {{ when }}\n\n## If this was you\n\nYou can ignore this email, there is no need to do anything.\n\n## If this wasn't you\n\nChange your password right away and sign out your other sessions on [your profile]({{ profile }}).",
        label: "New sign-in",
        vars: &[
            ("device", "Browser and system", "Firefox on Windows"),
            ("ip", "IP address", "203.0.113.9"),
            ("when", "When it happened", "1 Dec 2026, 21:40 CET"),
            ("profile", "Link to their profile", "https://status.example.com/manage/profile"),
        ],
    },
    Template {
        account: true,
        id: "account_changed",
        title: "{{ change }}",
        body: "# {{ change }}\n\n{{ details }}\n\n- Time: {{ when }}\n{% if ip %}- IP address: {{ ip }}\n{% endif %}\n## If this was you\n\nYou can ignore this email, there is no need to do anything.\n\n## If this wasn't you\n\nChange your password right away and sign out your other sessions on [your profile]({{ profile }}).",
        label: "Account changed",
        vars: &[
            ("profile", "Link to their profile", "https://status.example.com/manage/profile"),
            ("change", "What changed, like Your password was changed", "Your password was changed"),
            ("details", "The built-in sentence about it", "The password of your Example Status account was changed. Your other sessions were signed out."),
            ("ip", "IP address", "203.0.113.9"),
            ("when", "When it happened", "1 Dec 2026, 21:40 CET"),
        ],
    },
    Template {
        account: true,
        id: "subscribe_confirm",
        title: "{% if changing %}Confirm your new choices{% else %}Confirm your email{% endif %}",
        body: "{% if changing %}# Confirm your new choices\n\nConfirm that you want to change which updates from {{ site }} you get by email. Your new choice: {{ choice }}.{% else %}# Confirm your email\n\nConfirm that you want an email from {{ site }} when an outage or maintenance is posted. Your choice: {{ choice }}.{% endif %}",
        label: "Subscriber: confirm email",
        vars: &[
            ("choice", "What they picked", "everything on the status page"),
            ("changing", "Set when an existing subscriber changes their choices", ""),
        ],
    },
    Template {
        account: true,
        id: "subscribe_welcome",
        title: "{% if changing %}Your new choices are saved{% else %}You get updates by email{% endif %}",
        body: "{% if changing %}# Your new choices are saved\n\nYou now get emails from {{ site }} about: {{ choice }}.{% else %}# You get updates by email\n\nYou now get an email from {{ site }} when an outage or maintenance is posted. Your choice: {{ choice }}.{% endif %}",
        label: "Subscriber: updates are on",
        vars: &[
            ("choice", "What they picked", "everything on the status page"),
            ("changing", "Set when an existing subscriber changed their choices", ""),
        ],
    },
];

/// Emails to subscribers on the status page instead of panel users.
pub fn is_subscriber(template: &Template) -> bool {
    template.id.starts_with("subscribe_")
}

/// Password reset links, sign-in codes and the subscriber's confirm link are
/// needed to get in or sign up, so they can't be turned off.
pub fn can_disable(template: &Template) -> bool {
    !matches!(
        template.id,
        "password_reset" | "sign_in_code" | "subscribe_confirm" | "user_invite"
    )
}

/// Whether the message for `id` is sent. Every message is on until someone
/// turns it off.
pub fn is_enabled(saved: &Value, id: &str) -> bool {
    saved
        .get(id)
        .and_then(|entry| entry.get("enabled"))
        .and_then(Value::as_bool)
        .unwrap_or(true)
}

/// Whether an account email is sent.
pub async fn account_enabled(db: &sqlx::PgPool, id: &str) -> bool {
    let saved: Option<Value> = sqlx::query_scalar("SELECT templates FROM notification_settings")
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
    saved.map(|saved| is_enabled(&saved, id)).unwrap_or(true)
}

pub fn find(id: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|template| template.id == id)
}

/// Templates are written by panel users, so limit how much work one can do.
fn environment() -> Environment<'static> {
    let mut env = Environment::new();
    env.set_fuel(Some(20_000));
    env
}

/// Renders one template. Unknown variables render as nothing.
pub fn render(source: &str, vars: &BTreeMap<String, String>) -> Result<String, String> {
    environment()
        .render_str(source, vars)
        .map(|text| text.trim().to_string())
        .map_err(|e| e.to_string())
}

/// Renders a template for an email body: values are HTML-escaped, then the
/// Markdown (which may contain HTML) becomes HTML.
pub fn render_email_html(source: &str, vars: &BTreeMap<String, String>) -> Result<String, String> {
    let mut env = environment();
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);
    // Keep the line breaks of values like the list of slow services.
    let vars: BTreeMap<String, String> = vars
        .iter()
        .map(|(name, value)| (name.clone(), value.replace('\n', "  \n")))
        .collect();
    let text = env.render_str(source, &vars).map_err(|e| e.to_string())?;
    Ok(markdown(&text))
}

/// The built-in email subject of a notification: the same as its title.
pub fn default_email_subject(template: &Template) -> &'static str {
    template.title
}

/// The built-in email body: the title as a heading and the text under it.
/// For account emails the body itself.
pub fn default_email_body(template: &Template) -> String {
    if template.account {
        template.body.to_string()
    } else {
        format!("# {}\n\n{}", template.title, template.body)
    }
}

/// Markdown to HTML. HTML in it is kept, for people who write the email in HTML.
pub fn markdown(text: &str) -> String {
    let mut options = pulldown_cmark::Options::empty();
    options.insert(pulldown_cmark::Options::ENABLE_TABLES);
    options.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    let parser = pulldown_cmark::Parser::new_ext(text, options);
    let mut html = String::new();
    pulldown_cmark::html::push_html(&mut html, parser);
    html
}

/// A notification's own email: subject, HTML body and plain text body, each
/// only when the template has one that works.
#[derive(Clone, Default)]
pub struct EmailParts {
    pub subject: Option<String>,
    pub html: Option<String>,
    pub text: Option<String>,
}

/// The email of a notification from its saved template, or from the built-in
/// one when nothing is saved or the saved one fails.
pub fn email_parts(saved: &Value, id: &str, vars: &BTreeMap<String, String>) -> EmailParts {
    let Some(template) = find(id) else {
        return EmailParts::default();
    };
    let source = |key: &str| {
        saved
            .get(id)
            .and_then(|entry| entry.get(key))
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .map(str::to_string)
    };
    let default_body = default_email_body(template);
    let mut parts = EmailParts::default();
    let subject =
        source("email_subject").unwrap_or_else(|| default_email_subject(template).to_string());
    parts.subject = render(&subject, vars)
        .ok()
        .filter(|text| !text.is_empty())
        .or_else(|| render(default_email_subject(template), vars).ok());
    let body = source("email_body").unwrap_or_else(|| default_body.clone());
    let body = match render_email_html(&body, vars) {
        Ok(_) => body,
        Err(e) => {
            tracing::warn!("The email template for {id} failed: {e}");
            default_body
        }
    };
    if let Ok(html) = render_email_html(&body, vars) {
        parts.html = Some(html);
        parts.text = render(&body, vars).ok();
    }
    parts
}

/// Whether a template can be used, with the error in words when not.
pub fn check(source: &str) -> Result<(), String> {
    environment()
        .template_from_str(source)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The sample values for a preview in the panel.
pub fn common(template: &Template) -> &'static [(&'static str, &'static str, &'static str)] {
    if is_subscriber(template) {
        &SUBSCRIBER_COMMON
    } else if template.id == "user_invite" {
        &INVITE_COMMON
    } else if template.account {
        &ACCOUNT_COMMON
    } else {
        &COMMON
    }
}

pub fn sample_vars(template: &Template) -> BTreeMap<String, String> {
    common(template)
        .iter()
        .chain(template.vars.iter())
        .map(|(name, _, sample)| (name.to_string(), sample.to_string()))
        .collect()
}

/// Applies the saved template for `id`, when there is one, to the built-in
/// title and text. Falls back to the built-in text when a template is empty,
/// renders to nothing or fails.
pub fn apply(
    saved: &Value,
    id: &str,
    vars: &BTreeMap<String, String>,
    title: String,
    body: String,
) -> (String, String) {
    let Some(entry) = saved.get(id) else {
        return (title, body);
    };
    let pick = |key: &str, fallback: String| -> String {
        let Some(source) = entry.get(key).and_then(Value::as_str) else {
            return fallback;
        };
        if source.trim().is_empty() {
            return fallback;
        }
        match render(source, vars) {
            Ok(text) if !text.is_empty() => text,
            Ok(_) => fallback,
            Err(e) => {
                tracing::warn!("The {key} template for {id} failed: {e}");
                fallback
            }
        }
    };
    let title = pick("title", title);
    let body = pick("body", body);
    (title, body)
}

/// The subject and text of an account email: the saved template for `id`
/// when there is one, else the built-in wording. Every value in `vars` and
/// the site name can be used in it.
pub struct AccountEmail {
    pub subject: String,
    /// The text, for the plain text part of the email.
    pub text: String,
    /// The same text as HTML, from Markdown or HTML in the template.
    pub html: String,
}

pub async fn account_email(
    db: &sqlx::PgPool,
    id: &str,
    mut vars: BTreeMap<String, String>,
    site: &str,
) -> AccountEmail {
    let Some(template) = find(id) else {
        return AccountEmail {
            subject: String::new(),
            text: String::new(),
            html: String::new(),
        };
    };
    vars.insert("site".to_string(), site.to_string());
    let saved: Option<Value> = sqlx::query_scalar("SELECT templates FROM notification_settings")
        .fetch_optional(db)
        .await
        .ok()
        .flatten();
    let own = |key: &str| {
        saved
            .as_ref()
            .and_then(|saved| saved.get(id))
            .and_then(|entry| entry.get(key))
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .map(str::to_string)
    };
    let subject = own("title")
        .and_then(|source| render(&source, &vars).ok())
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| render(template.title, &vars).unwrap_or_default());
    let body = own("body")
        .filter(|source| render_email_html(source, &vars).is_ok())
        .unwrap_or_else(|| template.body.to_string());
    AccountEmail {
        subject,
        text: render(&body, &vars).unwrap_or_default(),
        html: render_email_html(&body, &vars).unwrap_or_default(),
    }
}

/// Checks a saved value: a JSON object with known events, each with an
/// optional title and body that parse.
pub fn validate(raw: &str) -> Result<(), String> {
    if raw.trim().is_empty() {
        return Ok(());
    }
    let value: Value =
        serde_json::from_str(raw).map_err(|_| "The templates are not valid JSON".to_string())?;
    let Some(entries) = value.as_object() else {
        return Err("The templates must be a JSON object".into());
    };
    for (id, entry) in entries {
        let Some(template) = find(id) else {
            return Err(format!("Unknown notification: {id}"));
        };
        let Some(fields) = entry.as_object() else {
            return Err(format!("{} must be an object", template.label));
        };
        for (key, source) in fields {
            if key == "enabled" {
                let Some(on) = source.as_bool() else {
                    return Err(format!(
                        "enabled of {} must be true or false",
                        template.label
                    ));
                };
                if !on && !can_disable(template) {
                    return Err(format!("{} can't be turned off", template.label));
                }
                continue;
            }
            let max = match key.as_str() {
                "title" | "email_subject" => TITLE_MAX,
                "body" if template.account => EMAIL_BODY_MAX,
                "body" => BODY_MAX,
                "email_body" => EMAIL_BODY_MAX,
                _ => return Err(format!("Unknown field {key} in {}", template.label)),
            };
            let Some(source) = source.as_str() else {
                return Err(format!("The {key} of {} must be text", template.label));
            };
            if source.chars().count() > max {
                return Err(format!(
                    "The {key} of {} can be at most {max} characters",
                    template.label
                ));
            }
            check(source).map_err(|e| format!("The {key} of {}: {e}", template.label))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn renders_and_falls_back() {
        let vars = sample_vars(find("service_down").unwrap());
        assert_eq!(
            render("{{ service }} is down on {{ site }}", &vars).unwrap(),
            "API is down on Example Status"
        );
        assert_eq!(render("{{ nothing }}x", &vars).unwrap(), "x");
        let saved = json!({ "service_down": { "title": "{{ service }} broke", "body": "  " } });
        let (title, body) = apply(&saved, "service_down", &vars, "a".into(), "b".into());
        assert_eq!(title, "API broke");
        assert_eq!(body, "b");
        let broken = json!({ "service_down": { "title": "{% if %}" } });
        let (title, _) = apply(&broken, "service_down", &vars, "a".into(), "b".into());
        assert_eq!(title, "a");
    }

    #[test]
    fn email_html_escapes_values() {
        let mut vars = BTreeMap::new();
        vars.insert("message".to_string(), "<b>hi</b>".to_string());
        let html =
            render_email_html("# Title\n\n{{ message }} and <i>own html</i>", &vars).unwrap();
        assert!(html.contains("<h1>Title</h1>"));
        assert!(html.contains("&lt;b&gt;hi&lt;/b&gt;"));
        assert!(html.contains("<i>own html</i>"));
    }

    #[test]
    fn validates() {
        assert!(validate("").is_ok());
        assert!(validate(r#"{"service_up":{"title":"{{ service }} is up"}}"#).is_ok());
        assert!(validate(r#"{"nope":{"title":"x"}}"#).is_err());
        assert!(validate(r#"{"service_up":{"title":"{% for %}"}}"#).is_err());
        assert!(validate(r#"{"service_up":{"color":"x"}}"#).is_err());
        assert!(validate(r#"{"service_up":{"enabled":false}}"#).is_ok());
        assert!(validate(r#"{"sign_in_code":{"enabled":false}}"#).is_err());
        assert!(!is_enabled(
            &json!({"service_up": {"enabled": false}}),
            "service_up"
        ));
        assert!(is_enabled(&json!({}), "service_up"));
    }

    #[test]
    fn endless_loops_stop() {
        let vars = BTreeMap::new();
        assert!(render(
            "{% for i in range(100000) %}{% for j in range(100000) %}x{% endfor %}{% endfor %}",
            &vars
        )
        .is_err());
    }
}
