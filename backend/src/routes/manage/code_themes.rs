//! Code themes: your own CSS, HTML and JavaScript, saved as separate themes
//! that can be turned on and off, for the status page, the panel or both.
//! Safe mode in the panel (/manage/safe) leaves them out, so a broken theme
//! can always be fixed.

use std::io::{Cursor, Read, Write};

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::activity;
use crate::auth::CurrentUser;
use crate::error::ApiError;
use crate::state::AppState;

const PERMISSION: &str = "settings.code";
/// Per field, the same limit the old custom code settings had.
pub const FIELD_MAX: usize = 100_000;
const NAME_MAX: usize = 80;
const ZIP_MAX: usize = 1024 * 1024;
const TARGETS: [&str; 3] = ["status", "panel", "both"];

/// The files in a theme zip, and the field each one fills.
const FILES: [(&str, &str); 4] = [
    ("style.css", "css"),
    ("header.html", "header_html"),
    ("footer.html", "footer_html"),
    ("script.js", "js"),
];

#[derive(Serialize, sqlx::FromRow)]
pub struct CodeTheme {
    id: i64,
    name: String,
    target: String,
    enabled: bool,
    css: String,
    header_html: String,
    footer_html: String,
    js: String,
}

#[derive(Deserialize)]
pub struct ThemeBody {
    name: String,
    target: String,
    css: String,
    header_html: String,
    footer_html: String,
    js: String,
}

#[derive(Deserialize)]
pub struct EnabledBody {
    enabled: bool,
}

fn check(body: &ThemeBody) -> Result<(), ApiError> {
    let name = body.name.trim();
    if name.is_empty() {
        return Err(ApiError::BadRequest("Give the theme a name".into()));
    }
    if name.chars().count() > NAME_MAX {
        return Err(ApiError::BadRequest(
            "The name can be at most 80 characters".into(),
        ));
    }
    if !TARGETS.contains(&body.target.as_str()) {
        return Err(ApiError::BadRequest(
            "Pick the status page, the panel or both".into(),
        ));
    }
    for text in [&body.css, &body.header_html, &body.footer_html, &body.js] {
        if text.len() > FIELD_MAX {
            return Err(ApiError::BadRequest(
                "Each field can be at most 100 KB".into(),
            ));
        }
    }
    Ok(())
}

async fn load(state: &AppState, id: i64) -> Result<CodeTheme, ApiError> {
    sqlx::query_as(
        "SELECT id, name, target, enabled, css, header_html, footer_html, js FROM code_themes WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)
}

pub async fn list(
    State(state): State<AppState>,
    user: CurrentUser,
) -> Result<Json<Vec<CodeTheme>>, ApiError> {
    user.require(PERMISSION)?;
    let themes = sqlx::query_as(
        "SELECT id, name, target, enabled, css, header_html, footer_html, js FROM code_themes ORDER BY id",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(Json(themes))
}

async fn insert(state: &AppState, body: &ThemeBody) -> Result<CodeTheme, ApiError> {
    let theme = sqlx::query_as(
        r#"
        INSERT INTO code_themes (name, target, css, header_html, footer_html, js)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id, name, target, enabled, css, header_html, footer_html, js
        "#,
    )
    .bind(body.name.trim())
    .bind(&body.target)
    .bind(&body.css)
    .bind(&body.header_html)
    .bind(&body.footer_html)
    .bind(&body.js)
    .fetch_one(&state.db)
    .await?;
    Ok(theme)
}

/// A new theme starts turned off, so you can check it before visitors see it.
pub async fn create(
    State(state): State<AppState>,
    user: CurrentUser,
    Json(body): Json<ThemeBody>,
) -> Result<(StatusCode, Json<CodeTheme>), ApiError> {
    user.require(PERMISSION)?;
    check(&body)?;
    let theme = insert(&state, &body).await?;
    activity::record(
        &state.db,
        &user,
        "settings",
        "created a code theme",
        Some(theme.id.to_string()),
        &theme.name,
        None,
    )
    .await;
    Ok((StatusCode::CREATED, Json(theme)))
}

pub async fn update(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<ThemeBody>,
) -> Result<Json<CodeTheme>, ApiError> {
    user.require(PERMISSION)?;
    check(&body)?;
    let theme: Option<CodeTheme> = sqlx::query_as(
        r#"
        UPDATE code_themes
        SET name = $2, target = $3, css = $4, header_html = $5, footer_html = $6, js = $7, updated_at = now()
        WHERE id = $1
        RETURNING id, name, target, enabled, css, header_html, footer_html, js
        "#,
    )
    .bind(id)
    .bind(body.name.trim())
    .bind(&body.target)
    .bind(&body.css)
    .bind(&body.header_html)
    .bind(&body.footer_html)
    .bind(&body.js)
    .fetch_optional(&state.db)
    .await?;
    let theme = theme.ok_or(ApiError::NotFound)?;
    activity::record(
        &state.db,
        &user,
        "settings",
        "changed a code theme",
        Some(theme.id.to_string()),
        &theme.name,
        None,
    )
    .await;
    Ok(Json(theme))
}

pub async fn set_enabled(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
    Json(body): Json<EnabledBody>,
) -> Result<StatusCode, ApiError> {
    user.require(PERMISSION)?;
    let theme = load(&state, id).await?;
    sqlx::query("UPDATE code_themes SET enabled = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(body.enabled)
        .execute(&state.db)
        .await?;
    let action = if body.enabled {
        "turned on a code theme"
    } else {
        "turned off a code theme"
    };
    activity::record(
        &state.db,
        &user,
        "settings",
        action,
        Some(id.to_string()),
        &theme.name,
        None,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    user.require(PERMISSION)?;
    let theme = load(&state, id).await?;
    sqlx::query("DELETE FROM code_themes WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    activity::record(
        &state.db,
        &user,
        "settings",
        "deleted a code theme",
        Some(id.to_string()),
        &theme.name,
        None,
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// The last part of a path in the zip, so a theme zipped as a folder works too.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// Reads a theme zip: theme.json with the name and where it applies, and
/// style.css, header.html, footer.html and script.js, each optional.
fn read_zip(bytes: &[u8]) -> Result<ThemeBody, ApiError> {
    let bad = |text: &str| ApiError::BadRequest(text.to_string());
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| bad("This is not a zip file"))?;
    if archive.len() > 50 {
        return Err(bad("The zip has too many files"));
    }
    let mut body = ThemeBody {
        name: String::new(),
        target: "status".to_string(),
        css: String::new(),
        header_html: String::new(),
        footer_html: String::new(),
        js: String::new(),
    };
    let mut found = false;
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .map_err(|_| bad("The zip could not be read"))?;
        if file.is_dir() {
            continue;
        }
        let full_name = file
            .name()
            .map_err(|_| bad("A file name in the zip could not be read"))?
            .to_string();
        let name = file_name(&full_name).to_lowercase();
        let wanted = name == "theme.json" || FILES.iter().any(|(file, _)| *file == name);
        if !wanted {
            continue;
        }
        // Read one byte more than allowed, to notice files that are too big
        // without unpacking all of a zip bomb.
        let mut text = String::new();
        file.take(FIELD_MAX as u64 + 1)
            .read_to_string(&mut text)
            .map_err(|_| bad("A file in the zip is not text"))?;
        if text.len() > FIELD_MAX {
            return Err(bad("Each file in the zip can be at most 100 KB"));
        }
        found = true;
        match name.as_str() {
            "theme.json" => {
                let info: serde_json::Value =
                    serde_json::from_str(&text).map_err(|_| bad("theme.json is not valid JSON"))?;
                if let Some(value) = info["name"].as_str() {
                    body.name = value.to_string();
                }
                if let Some(value) = info["target"].as_str() {
                    body.target = value.to_string();
                }
            }
            "style.css" => body.css = text,
            "header.html" => body.header_html = text,
            "footer.html" => body.footer_html = text,
            _ => body.js = text,
        }
    }
    if !found {
        return Err(bad(
            "The zip needs theme.json, style.css, header.html, footer.html or script.js",
        ));
    }
    Ok(body)
}

/// Adds a theme from a zip. It starts turned off.
pub async fn import(
    State(state): State<AppState>,
    user: CurrentUser,
    body: Bytes,
) -> Result<(StatusCode, Json<CodeTheme>), ApiError> {
    user.require(PERMISSION)?;
    if body.len() > ZIP_MAX {
        return Err(ApiError::BadRequest("The zip can be at most 1 MB".into()));
    }
    let mut theme = read_zip(&body)?;
    if theme.name.trim().is_empty() {
        theme.name = "Uploaded theme".to_string();
    }
    check(&theme)?;
    let theme = insert(&state, &theme).await?;
    activity::record(
        &state.db,
        &user,
        "settings",
        "uploaded a code theme",
        Some(theme.id.to_string()),
        &theme.name,
        None,
    )
    .await;
    Ok((StatusCode::CREATED, Json(theme)))
}

fn write_zip(theme: &CodeTheme) -> anyhow::Result<Vec<u8>> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let info = json!({ "name": theme.name, "target": theme.target });
    writer.start_file("theme.json", options)?;
    writer.write_all(serde_json::to_string_pretty(&info)?.as_bytes())?;
    let parts = [
        ("style.css", &theme.css),
        ("header.html", &theme.header_html),
        ("footer.html", &theme.footer_html),
        ("script.js", &theme.js),
    ];
    for (name, text) in parts {
        if text.is_empty() {
            continue;
        }
        writer.start_file(name, options)?;
        writer.write_all(text.as_bytes())?;
    }
    Ok(writer.finish()?.into_inner())
}

/// The theme as a zip, to keep or to use on another status page.
pub async fn export(
    State(state): State<AppState>,
    user: CurrentUser,
    Path(id): Path<i64>,
) -> Result<Response, ApiError> {
    user.require(PERMISSION)?;
    let theme = load(&state, id).await?;
    let bytes = write_zip(&theme).map_err(|e| ApiError::BadRequest(format!("{e:#}")))?;
    let slug: String = theme
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug.trim_matches('-').to_string();
    let file = if slug.is_empty() {
        "theme".to_string()
    } else {
        slug
    };
    Ok((
        [
            (header::CONTENT_TYPE, "application/zip".to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{file}.zip\""),
            ),
        ],
        bytes,
    )
        .into_response())
}

/// The code of the themes that are on for one place, joined in the order
/// the themes were made.
#[derive(Default)]
pub struct CodeParts {
    pub css: String,
    pub header: String,
    pub footer: String,
    pub js: String,
}

impl CodeParts {
    fn add(&mut self, theme: &CodeTheme) {
        self.css.push_str(&theme.css);
        self.css.push('\n');
        self.header.push_str(&theme.header_html);
        self.footer.push_str(&theme.footer_html);
        // Each theme's script runs on its own, so one error doesn't stop the rest.
        if !theme.js.trim().is_empty() {
            self.js.push_str(&format!(
                "try {{\n{}\n}} catch (e) {{ console.error(e) }}\n",
                theme.js
            ));
        }
    }
}

/// The code of every theme that is on, for the status page and the panel.
pub struct ActiveCode {
    pub status: CodeParts,
    pub panel: CodeParts,
}

pub async fn active(db: &sqlx::PgPool) -> ActiveCode {
    let themes: Vec<CodeTheme> = sqlx::query_as(
        "SELECT id, name, target, enabled, css, header_html, footer_html, js FROM code_themes WHERE enabled ORDER BY id",
    )
    .fetch_all(db)
    .await
    .unwrap_or_default();
    let mut code = ActiveCode {
        status: CodeParts::default(),
        panel: CodeParts::default(),
    };
    for theme in &themes {
        if theme.target != "panel" {
            code.status.add(theme);
        }
        if theme.target != "status" {
            code.panel.add(theme);
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zip_round_trip() {
        let theme = CodeTheme {
            id: 1,
            name: "Dark banner".into(),
            target: "both".into(),
            enabled: true,
            css: "body { color: red }".into(),
            header_html: "<div>Hi</div>".into(),
            footer_html: String::new(),
            js: "console.log(1)".into(),
        };
        let bytes = write_zip(&theme).unwrap();
        let read = read_zip(&bytes).unwrap();
        assert_eq!(read.name, "Dark banner");
        assert_eq!(read.target, "both");
        assert_eq!(read.css, theme.css);
        assert_eq!(read.header_html, theme.header_html);
        assert_eq!(read.footer_html, "");
        assert_eq!(read.js, theme.js);
        assert!(read_zip(b"not a zip").is_err());
    }
}
