//! The frame around every email: a header with the logo, the message in a
//! white card and a footer. The header, footer and CSS can be changed under
//! Settings → Email. These are the defaults.

use chrono::Datelike;
use minijinja::{context, Environment, Value};
use sqlx::PgPool;

use crate::site_settings;
use crate::status_pages::Scope;

pub const HEADER_KEY: &str = "email_header";
pub const FOOTER_KEY: &str = "email_footer";
pub const CSS_KEY: &str = "email_css";
pub const LAYOUT_MAX: usize = 100_000;

pub const DEFAULT_HEADER: &str = r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">
<html xmlns="http://www.w3.org/1999/xhtml">
<head>
<title>{{ site }}</title>
<meta name="viewport" content="width=device-width, initial-scale=1.0" />
<meta http-equiv="Content-Type" content="text/html; charset=UTF-8" />
<meta name="color-scheme" content="light dark">
<meta name="supported-color-schemes" content="light dark">
<style>
@media only screen and (max-width: 600px) {
.inner-body {
width: 100% !important;
}

.footer {
width: 100% !important;
}
}

@media only screen and (max-width: 500px) {
.button {
width: 100% !important;
}
}
{{ css }}
</style>
</head>
<body>

<table class="wrapper" width="100%" cellpadding="0" cellspacing="0" role="presentation">
<tr>
<td align="center">
<table class="content" width="100%" cellpadding="0" cellspacing="0" role="presentation">
<tr>
<td class="header">
<a href="{{ url }}" style="display: inline-block;">
{% if logo %}<img src="{{ logo }}" class="logo" alt="{{ site }}">{% else %}{{ site }}{% endif %}
</a>
</td>
</tr>

<!-- Email Body -->
<tr>
<td class="body" width="100%" cellpadding="0" cellspacing="0" style="border: hidden !important;">
<table class="inner-body" align="center" width="570" cellpadding="0" cellspacing="0" role="presentation">
<!-- Body content -->
<tr>
<td class="content-cell">
"#;

pub const DEFAULT_FOOTER: &str = r#"</td>
</tr>
</table>
</td>
</tr>
<tr>
<td>
<table class="footer" align="center" width="570" cellpadding="0" cellspacing="0" role="presentation">
<tr>
<td class="content-cell" align="center">
© {{ year }} {{ site }}. All rights reserved.
</td>
</tr>
</table>
</td>
</tr>
</table>
</td>
</tr>
</table>
</body>
</html>
"#;

pub const DEFAULT_CSS: &str = r#"/* Base */

body,
body *:not(html):not(style):not(br):not(tr):not(code) {
    box-sizing: border-box;
    font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, Helvetica, Arial, sans-serif,
        'Apple Color Emoji', 'Segoe UI Emoji', 'Segoe UI Symbol';
    position: relative;
}

body {
    -webkit-text-size-adjust: none;
    background-color: #ffffff;
    color: #718096;
    height: 100%;
    line-height: 1.4;
    margin: 0;
    padding: 0;
    width: 100% !important;
}

p,
ul,
ol,
blockquote {
    line-height: 1.4;
    text-align: left;
}

a {
    color: #3869d4;
}

a img {
    border: none;
}

/* Typography */

h1 {
    color: #3d4852;
    font-size: 18px;
    font-weight: bold;
    margin-top: 0;
    text-align: left;
}

h2 {
    font-size: 16px;
    font-weight: bold;
    margin-top: 0;
    text-align: left;
}

h3 {
    font-size: 14px;
    font-weight: bold;
    margin-top: 0;
    text-align: left;
}

p {
    font-size: 16px;
    line-height: 1.5em;
    margin-top: 0;
    text-align: left;
}

p.sub {
    font-size: 12px;
}

img {
    max-width: 100%;
}

/* Layout */

.wrapper {
    -premailer-cellpadding: 0;
    -premailer-cellspacing: 0;
    -premailer-width: 100%;
    background-color: #edf2f7;
    margin: 0;
    padding: 0;
    width: 100%;
}

.content {
    -premailer-cellpadding: 0;
    -premailer-cellspacing: 0;
    -premailer-width: 100%;
    margin: 0;
    padding: 0;
    width: 100%;
}

/* Header */

.header {
    padding: 25px 0;
    text-align: center;
}

.header a {
    color: #3d4852;
    font-size: 19px;
    font-weight: bold;
    text-decoration: none;
}

/* Logo */

.logo {
    height: 75px;
    max-height: 75px;
}

/* Body */

.body {
    -premailer-cellpadding: 0;
    -premailer-cellspacing: 0;
    -premailer-width: 100%;
    background-color: #edf2f7;
    border-bottom: 1px solid #edf2f7;
    border-top: 1px solid #edf2f7;
    margin: 0;
    padding: 0;
    width: 100%;
}

.inner-body {
    -premailer-cellpadding: 0;
    -premailer-cellspacing: 0;
    -premailer-width: 570px;
    background-color: #ffffff;
    border-color: #e8e5ef;
    border-radius: 2px;
    border-width: 1px;
    box-shadow: 0 2px 0 rgba(0, 0, 150, 0.025), 2px 4px 0 rgba(0, 0, 150, 0.015);
    margin: 0 auto;
    padding: 0;
    width: 570px;
}

/* Subcopy */

.subcopy {
    border-top: 1px solid #e8e5ef;
    margin-top: 25px;
    padding-top: 25px;
}

.subcopy p {
    font-size: 14px;
}

/* Footer */

.footer {
    -premailer-cellpadding: 0;
    -premailer-cellspacing: 0;
    -premailer-width: 570px;
    margin: 0 auto;
    padding: 0;
    text-align: center;
    width: 570px;
}

.footer p {
    color: #b0adc5;
    font-size: 12px;
    text-align: center;
}

.footer a {
    color: #b0adc5;
    text-decoration: underline;
}

/* Tables */

.table table {
    -premailer-cellpadding: 0;
    -premailer-cellspacing: 0;
    -premailer-width: 100%;
    margin: 30px auto;
    width: 100%;
}

.table th {
    border-bottom: 1px solid #edeff2;
    margin: 0;
    padding-bottom: 8px;
}

.table td {
    color: #74787e;
    font-size: 15px;
    line-height: 18px;
    margin: 0;
    padding: 10px 0;
}

.content-cell {
    max-width: 100vw;
    padding: 32px;
}

/* Buttons */

.action {
    -premailer-cellpadding: 0;
    -premailer-cellspacing: 0;
    -premailer-width: 100%;
    margin: 30px auto;
    padding: 0;
    text-align: center;
    width: 100%;
}

.button {
    -webkit-text-size-adjust: none;
    border-radius: 4px;
    color: #fff;
    display: inline-block;
    overflow: hidden;
    text-decoration: none;
}

.button-blue,
.button-primary {
    background-color: #2d3748;
    border-bottom: 8px solid #2d3748;
    border-left: 18px solid #2d3748;
    border-right: 18px solid #2d3748;
    border-top: 8px solid #2d3748;
}

.button-green,
.button-success {
    background-color: #48bb78;
    border-bottom: 8px solid #48bb78;
    border-left: 18px solid #48bb78;
    border-right: 18px solid #48bb78;
    border-top: 8px solid #48bb78;
}

.button-red,
.button-error {
    background-color: #e53e3e;
    border-bottom: 8px solid #e53e3e;
    border-left: 18px solid #e53e3e;
    border-right: 18px solid #e53e3e;
    border-top: 8px solid #e53e3e;
}

/* Panels */

.panel {
    border-left: #2d3748 solid 4px;
    margin: 21px 0;
}

.panel-content {
    background-color: #edf2f7;
    color: #718096;
    padding: 16px;
}

.panel-content p {
    color: #718096;
}

.panel-item {
    padding: 0;
}

.panel-item p:last-of-type {
    margin-bottom: 0;
    padding-bottom: 0;
}

/* Utilities */

.break-all {
    word-break: break-all;
}

/* Dark mode, for mail apps that support it */

@media (prefers-color-scheme: dark) {
    body,
    .wrapper,
    .content {
        background-color: #0f141c !important;
        color: #a0aec0 !important;
    }

    .body {
        background-color: #0f141c !important;
        border-color: #0f141c !important;
    }

    .inner-body {
        background-color: #1a202c !important;
        border-color: #2d3748 !important;
        box-shadow: none !important;
    }

    .header a,
    h1,
    h2,
    h3,
    .content-cell strong {
        color: #f7fafc !important;
    }

    .content-cell p,
    .content-cell li,
    .content-cell td {
        color: #cbd5e0 !important;
    }

    .content-cell .sub,
    .footer,
    .footer p,
    .footer td {
        color: #a0aec0 !important;
    }

    .content-cell table,
    .content-cell td,
    .content-cell div,
    .subcopy {
        border-color: #2d3748 !important;
    }

    a {
        color: #90b4fe !important;
    }

    .footer a,
    .content-cell .sub a {
        color: #a0aec0 !important;
    }

    .button-blue,
    .button-primary,
    .button-cell,
    .button-cell .button-link {
        background-color: #edf2f7 !important;
        border-color: #edf2f7 !important;
        color: #1a202c !important;
    }

    .panel {
        border-color: #edf2f7 !important;
    }

    .panel-content,
    .panel-content p {
        background-color: #2d3748 !important;
        color: #cbd5e0 !important;
    }
}
"#;

/// The header, footer and CSS of the email frame.
#[derive(Clone)]
pub struct Layout {
    pub header: String,
    pub footer: String,
    pub css: String,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            header: DEFAULT_HEADER.to_string(),
            footer: DEFAULT_FOOTER.to_string(),
            css: DEFAULT_CSS.to_string(),
        }
    }
}

pub struct Brand {
    pub site: String,
    /// The logo's src: the logo inside the email, or a path on this site for
    /// previews in the panel.
    logo: Option<String>,
    accent: String,
    url: String,
    logo_version: i64,
    layout: Layout,
}

/// The layout for emails to the subscribers of a page: its own name, colour
/// and logo.
pub async fn page_brand(db: &PgPool, scope: &Scope) -> Brand {
    let mut brand = brand(db).await;
    let Some(page) = scope.page() else {
        return brand;
    };
    brand.site = page.name.clone();
    if let Some(color) = &page.primary_color {
        brand.accent = color.clone();
    } else if let Some(theme) = &page.theme {
        brand.accent = site_settings::theme_accent(theme).to_string();
    }
    let address = scope.address(db).await;
    let own_logo = crate::routes::settings::asset_versions(db, scope, false)
        .await
        .ok()
        .and_then(|versions| versions.logo);
    // Only the main logo travels inside the email, a page's own is loaded
    // from the page.
    if let (Some(version), Some(address)) = (own_logo, &address) {
        brand.logo = Some(format!("{address}/branding/email-logo?v={version}"));
    }
    brand.url = address.unwrap_or_default();
    brand
}

pub async fn brand(db: &PgPool) -> Brand {
    let settings = site_settings::all(db).await.unwrap_or_default();
    let site = settings
        .get(site_settings::SITE_NAME)
        .cloned()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| site_settings::DEFAULT_SITE_NAME.to_string());
    // The light accent of the theme: a changed colour, then the old accent
    // setting, then the theme's own.
    let is_color = |color: &String| color.len() == 7 && color.starts_with('#');
    let theme = settings
        .get(site_settings::THEME)
        .cloned()
        .unwrap_or_else(|| "default".to_string());
    let accent = settings
        .get(site_settings::THEME_COLORS)
        .and_then(|text| serde_json::from_str::<serde_json::Value>(text).ok())
        .and_then(|colors| {
            site_settings::theme_overrides(&colors, &theme)["light"]["accent"]
                .as_str()
                .map(str::to_string)
        })
        .filter(is_color)
        .or_else(|| {
            settings
                .get(site_settings::PRIMARY_COLOR)
                .cloned()
                .filter(is_color)
        })
        .unwrap_or_else(|| site_settings::theme_accent(&theme).to_string());
    // Emails get the logo as PNG, made from an SVG when needed, since
    // Gmail doesn't show SVG. Without an uploaded logo, the AeroStatus logo.
    let logo_version: Option<(i64,)> = sqlx::query_as(
        "SELECT EXTRACT(EPOCH FROM updated_at)::bigint FROM brand_assets WHERE name = 'logo'",
    )
    .fetch_optional(db)
    .await
    .ok()
    .flatten();
    let public_url = site_settings::public_url(db).await;
    let version = logo_version.map(|(version,)| version).unwrap_or(0);
    if crate::mailer::inline_logo_version() != Some(version) {
        match crate::routes::settings::email_logo_bytes(db, &Scope::Main).await {
            Ok((content_type, bytes)) => {
                crate::mailer::set_inline_logo(version, content_type, bytes)
            }
            Err(e) => tracing::warn!("Could not make the email logo: {e:#}"),
        }
    }
    let logo = crate::mailer::inline_logo_version().map(|_| crate::mailer::LOGO_SRC.to_string());
    // The logo links to the company's own site when there is one.
    let company_url = settings
        .get(site_settings::COMPANY_URL)
        .cloned()
        .filter(|url| url.starts_with("http://") || url.starts_with("https://"));
    let own = |key: &str, default: &str| {
        settings
            .get(key)
            .cloned()
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| default.to_string())
    };
    let layout = Layout {
        header: own(HEADER_KEY, DEFAULT_HEADER),
        footer: own(FOOTER_KEY, DEFAULT_FOOTER),
        css: own(CSS_KEY, DEFAULT_CSS),
    };
    Brand {
        site,
        logo,
        accent,
        url: company_url.or(public_url).unwrap_or_default(),
        logo_version: version,
        layout,
    }
}

pub fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A paragraph of normal text.
pub fn paragraph(text: &str) -> String {
    format!("<p>{}</p>", escape(text))
}

/// A smaller, quieter paragraph.
pub fn note(text: &str) -> String {
    format!(r#"<p class="sub">{}</p>"#, escape(text))
}

pub fn heading(text: &str) -> String {
    format!("<h1>{}</h1>", escape(text))
}

/// A box with facts like the time and IP address, one per line.
pub fn facts(lines: &[String]) -> String {
    let items: String = lines
        .iter()
        .map(|line| format!("<li>{}</li>", escape(line)))
        .collect();
    format!("<ul>{items}</ul>")
}

/// Checks that a header or footer can be used, with the error in words.
pub fn check(source: &str) -> Result<(), String> {
    environment()
        .template_from_str(source)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn environment() -> Environment<'static> {
    let mut env = Environment::new();
    env.set_fuel(Some(20_000));
    env.set_auto_escape_callback(|_| minijinja::AutoEscape::Html);
    env
}

impl Brand {
    /// HTML from a template, styled by the CSS of the layout.
    pub fn content(&self, html: &str) -> String {
        html.to_string()
    }

    pub fn button(&self, href: &str, label: &str) -> String {
        format!(
            r##"<table class="action" align="center" width="100%" cellpadding="0" cellspacing="0" role="presentation"><tr><td align="center"><table cellpadding="0" cellspacing="0" role="presentation"><tr><td class="button-cell" align="center" bgcolor="#2d3748" style="background-color: #2d3748; border-radius: 4px;"><a href="{}" class="button-link" target="_blank" rel="noopener" style="display: block; padding: 10px 22px; color: #ffffff; font-size: 15px; line-height: 20px; text-decoration: none; text-align: center;">{}</a></td></tr></table></td></tr></table>"##,
            escape(href),
            escape(label)
        )
    }

    /// For previews in the panel: the logo by its path on this site, since a
    /// browser can't show the logo that goes inside an email.
    pub fn for_preview(mut self) -> Brand {
        self.logo = Some(format!("/branding/email-logo?v={}", self.logo_version));
        self
    }

    /// The same email with another layout, for the preview in the panel.
    pub fn with_layout(mut self, layout: Layout) -> Brand {
        self.layout = layout;
        self
    }

    fn render(&self, layout: &Layout) -> Result<(String, String), String> {
        let env = environment();
        let values = context! {
            site => &self.site,
            logo => &self.logo,
            url => &self.url,
            accent => &self.accent,
            year => chrono::Utc::now().year(),
            css => Value::from_safe_string(layout.css.clone()),
        };
        let header = env
            .render_str(&layout.header, &values)
            .map_err(|e| format!("Header: {e}"))?;
        let footer = env
            .render_str(&layout.footer, &values)
            .map_err(|e| format!("Footer: {e}"))?;
        Ok((header, footer))
    }

    /// The whole email around `body`, which is already HTML. A broken header
    /// or footer falls back to the default, so emails always go out.
    pub fn page(&self, body: &str) -> String {
        let (header, footer) = self.render(&self.layout).unwrap_or_else(|e| {
            tracing::warn!("The email layout failed, using the default: {e}");
            self.render(&Layout::default()).unwrap_or_default()
        });
        format!("{header}{body}{footer}")
    }

    /// Like `page`, but with the error when the layout fails.
    pub fn try_page(&self, body: &str) -> Result<String, String> {
        let (header, footer) = self.render(&self.layout)?;
        Ok(format!("{header}{body}{footer}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Brand {
        Brand {
            site: "Example <Status>".into(),
            logo: Some("https://status.example.com/branding/logo?v=1".into()),
            accent: "#1678c2".into(),
            url: "https://status.example.com".into(),
            logo_version: 1,
            layout: Layout::default(),
        }
    }

    #[test]
    fn default_layout_wraps_the_body() {
        let html = sample().page("<h1>Hi</h1>");
        assert!(html.starts_with("<!DOCTYPE html"));
        assert!(html.contains(r#"class="logo" alt="Example &lt;Status&gt;""#));
        assert!(html.contains("<h1>Hi</h1>"));
        assert!(html.contains(".inner-body {"));
        assert!(html.contains("All rights reserved."));
        assert!(html.trim_end().ends_with("</html>"));
    }

    #[test]
    fn broken_layout_falls_back() {
        let brand = sample().with_layout(Layout {
            header: "{% if %}".into(),
            footer: String::new(),
            css: String::new(),
        });
        assert!(brand.try_page("x").is_err());
        assert!(brand.page("x").contains("class=\"wrapper\""));
    }
}
