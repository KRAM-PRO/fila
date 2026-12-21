pub(crate) mod kit;
use crate::{ORG_SELECT, Org, Problem};
use axum::{
    Json,
    body::Bytes,
    extract::{Path, State},
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{
    DynamicImage, ImageDecoder, ImageFormat, ImageReader, Limits, RgbaImage,
    imageops::{self, FilterType},
};
use resvg::{tiny_skia, usvg};
use serde_json::json;
use sqlx::AnyPool;
use std::io::Cursor;
use tokio::sync::Semaphore;

const SIDE: u32 = 512;
pub const MAX_UPLOAD: usize = 2 * 1024 * 1024;
static RENDER_SLOTS: Semaphore = Semaphore::const_new(2);

fn invalid(msg: &'static str) -> Problem {
    Problem(StatusCode::UNPROCESSABLE_ENTITY, msg)
}
fn corrupt<T>(_: T) -> Problem {
    invalid("Archivo de imagen no válido. Usa PNG, JPG, WebP o SVG.")
}
fn fit(w: f32, h: f32) -> Result<(f32, f32, f32), Problem> {
    let scale = SIDE as f32 / w.max(h);
    if !scale.is_finite() || !(1.0..=1e6).contains(&w) || !(1.0..=1e6).contains(&h) {
        return Err(invalid("Las dimensiones del icono no son válidas."));
    }
    Ok((
        scale,
        (SIDE as f32 - w * scale) / 2.,
        (SIDE as f32 - h * scale) / 2.,
    ))
}
fn svg(data: &[u8]) -> Result<RgbaImage, Problem> {
    let source = std::str::from_utf8(data).map_err(corrupt)?;
    let tree = roxmltree::Document::parse_with_options(
        source,
        roxmltree::ParsingOptions {
            allow_dtd: false,
            nodes_limit: 8000,
        },
    )
    .map_err(corrupt)?;
    if tree.root_element().tag_name().name() != "svg" {
        return Err(corrupt(()));
    }
    for n in tree.descendants().filter(|n| n.is_element()) {
        if matches!(
            n.tag_name().name(),
            "script"
                | "foreignObject"
                | "image"
                | "iframe"
                | "filter"
                | "pattern"
                | "animate"
                | "set"
                | "text"
        ) || n.ancestors().take(65).count() > 64
            || n.attributes().any(|a| {
                a.name().starts_with("on") || (a.name() == "href" && !a.value().starts_with('#'))
            })
        {
            return Err(invalid(
                "Usa un SVG estático sin imágenes, filtros ni enlaces externos. Convierte el texto a trazados o exporta a PNG.",
            ));
        }
    }
    // Never let an uploaded drawing resolve a file on the host.
    let opts = usvg::Options {
        image_href_resolver: usvg::ImageHrefResolver {
            resolve_data: Box::new(|_, _, _| None),
            resolve_string: Box::new(|_, _| None),
        },
        ..Default::default()
    };
    let art = usvg::Tree::from_xmltree(&tree, &opts).map_err(corrupt)?;
    let (s, x, y) = fit(art.size().width(), art.size().height())?;
    let mut px = tiny_skia::Pixmap::new(SIDE, SIDE).ok_or_else(|| corrupt(()))?;
    resvg::render(
        &art,
        tiny_skia::Transform::from_row(s, 0., 0., s, x, y),
        &mut px.as_mut(),
    );
    // tiny-skia uses premultiplied colours. PNG expects straight alpha.
    let mut result = RgbaImage::new(SIDE, SIDE);
    for (out, p) in result.pixels_mut().zip(px.pixels()) {
        let c = p.demultiply();
        *out = image::Rgba([c.red(), c.green(), c.blue(), c.alpha()]);
    }
    Ok(result)
}
fn bitmap(data: &[u8], format: ImageFormat) -> Result<RgbaImage, Problem> {
    let mut reader = ImageReader::with_format(Cursor::new(data), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(80 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(corrupt)?;
    if decoder.total_bytes() > 80 * 1024 * 1024 {
        return Err(invalid("Reduce la resolución de la imagen."));
    }
    let orientation = decoder.orientation().map_err(corrupt)?;
    let mut img = DynamicImage::from_decoder(decoder).map_err(corrupt)?;
    img.apply_orientation(orientation);
    if img.width() == SIDE && img.height() == SIDE {
        return Ok(img.into_rgba8());
    }
    let mut result = RgbaImage::new(SIDE, SIDE);
    let small = img.resize(SIDE, SIDE, FilterType::Lanczos3).into_rgba8();
    imageops::overlay(
        &mut result,
        &small,
        ((SIDE - small.width()) / 2).into(),
        ((SIDE - small.height()) / 2).into(),
    );
    Ok(result)
}
fn encode(img: RgbaImage) -> Result<Vec<u8>, Problem> {
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, ImageFormat::Png).map_err(corrupt)?;
    Ok(out.into_inner())
}
fn render(data: &[u8]) -> Result<Vec<u8>, Problem> {
    if data.is_empty() || data.len() > MAX_UPLOAD {
        return Err(invalid("Utiliza una imagen de hasta 2 MB."));
    }
    let img = match image::guess_format(data) {
        Ok(fmt @ (ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP)) => bitmap(data, fmt)?,
        Err(_) => svg(data)?,
        _ => return Err(corrupt(())),
    };
    if img.pixels().all(|p| p[3] == 0) {
        return Err(invalid(
            "La imagen está vacía o es totalmente transparente.",
        ));
    }
    encode(img)
}
async fn normalize(data: Bytes) -> Result<Vec<u8>, Problem> {
    let permit = RENDER_SLOTS.acquire().await.map_err(|_| {
        Problem(
            StatusCode::TOO_MANY_REQUESTS,
            "Vuelve a intentarlo en unos segundos.",
        )
    })?;
    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        render(&data)
    })
    .await
    .map_err(corrupt)?
}
pub async fn preview(
    State(db): State<AnyPool>,
    h: axum::http::HeaderMap,
    data: Bytes,
) -> Result<Response, Problem> {
    let actor = crate::auth::user(&db, &h).await?;
    let org = h
        .get("x-fila-org")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("lluna");
    crate::auth::require(
        crate::auth::team::scope(&mut *db.acquire().await?, &actor, org)
            .await?
            .settings,
    )?;
    let png = normalize(data).await?;
    Ok(Json(json!({"png":STANDARD.encode(png)})).into_response())
}
pub async fn prepare(value: String) -> Result<String, Problem> {
    if value.is_empty() {
        return Ok(value);
    }
    let data = STANDARD.decode(value).map_err(corrupt)?;
    Ok(STANDARD.encode(normalize(data.into()).await?))
}
fn revision(o: &Org) -> String {
    if o.revision.is_empty() {
        format!("preset-{}-{}", o.emblem, o.accent.trim_start_matches('#'))
    } else {
        o.revision.clone()
    }
}
pub(crate) fn icon_path(o: &Org, side: u32) -> String {
    format!("/api/demo/{}/icon/{}/{}", o.org, revision(o), side)
}
fn preset(o: &Org) -> Result<Vec<u8>, Problem> {
    let d = match o.emblem.as_str() {
        "sol" => {
            r#"<circle cx="16" cy="16" r="6"/><path d="M16 4v3m0 18v3M4 16h3m18 0h3M7 7l2 2m14 14 2 2M7 25l2-2M23 9l2-2"/>"#
        }
        "torre" => {
            r#"<path d="M6 6v20h20V6h-4v4h-4V6h-4v4h-4V6zM13 26v-5a3 3 0 0 1 6 0v5M6 14h20"/>"#
        }
        "bandera" => r#"<path d="M7 27V6c7-5 11 4 18 0v13c-7 4-11-5-18 0"/>"#,
        _ => r#"<path d="M16 5a11 11 0 1 0 11 11A9 9 0 0 1 16 5Z"/>"#,
    };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32" fill="white" rx="7"/><g fill="none" stroke="{}" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">{}</g></svg>"#,
        o.accent, d
    );
    render(svg.as_bytes())
}
// Neutral artwork for invalid passes, independent of the issuing club.
pub(crate) fn inactive_pass_icons() -> Result<Vec<String>, Problem> {
    static ICONS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    if let Some(icons) = ICONS.get() {
        return Ok(icons.clone());
    }
    let png = preset(&Org {
        org: String::new(),
        label: String::new(),
        accent: "#475569".into(),
        emblem: "bandera".into(),
        revision: String::new(),
    })?;
    let image = image::load_from_memory_with_format(&png, ImageFormat::Png).map_err(corrupt)?;
    let mut icons = Vec::new();
    for size in [29, 58, 87] {
        icons.push(STANDARD.encode(encode(image.thumbnail_exact(size, size).into_rgba8())?));
    }
    let _ = ICONS.set(icons.clone());
    Ok(icons)
}

pub async fn icon(
    State(pool): State<AnyPool>,
    Path((org, rev, side)): Path<(String, String, u32)>,
) -> Result<Response, Problem> {
    if !matches!(side, 29 | 58 | 87 | 64 | 180 | 192 | 512) {
        return Err(Problem(StatusCode::NOT_FOUND, "Tamaño no disponible."));
    }
    let png = if rev.starts_with("preset-") {
        let o = sqlx::query_as::<_, Org>(&format!("{ORG_SELECT} WHERE o.org=$1"))
            .bind(&org)
            .fetch_one(&pool)
            .await?;
        if rev != revision(&o) {
            return Err(Problem(StatusCode::NOT_FOUND, "Icono desconocido."));
        }
        tokio::task::spawn_blocking(move || preset(&o))
            .await
            .map_err(corrupt)??
    } else {
        let value: String =
            sqlx::query_scalar("SELECT png_base64 FROM demo_icon i JOIN org_policy p ON p.org=i.org WHERE i.org=$1 AND revision=$2 AND p.paused=0")
                .bind(org)
                .bind(rev)
                .fetch_one(&pool)
                .await?;
        STANDARD.decode(value).map_err(corrupt)?
    };
    let bytes = if side == SIDE {
        png
    } else {
        tokio::task::spawn_blocking(move || {
            let original =
                image::load_from_memory_with_format(&png, ImageFormat::Png).map_err(corrupt)?;
            encode(original.thumbnail_exact(side, side).into_rgba8())
        })
        .await
        .map_err(corrupt)??
    };
    Ok((
        [
            (header::CONTENT_TYPE, "image/png"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (header::CACHE_CONTROL, "private, max-age=86400, immutable"),
        ],
        bytes,
    )
        .into_response())
}
pub async fn manifest(
    State(pool): State<AnyPool>,
    Path(org): Path<String>,
) -> Result<Response, Problem> {
    let o = sqlx::query_as::<_, Org>(&format!("{ORG_SELECT} WHERE o.org=$1"))
        .bind(org)
        .fetch_one(&pool)
        .await?;
    let start = format!("/?cabila={}", o.org);
    let icons = json!(
        [192, 512]
            .map(|n| json!({"src":icon_path(&o,n),"type":"image/png","sizes":format!("{n}x{n}")}))
    );
    let body = json!({"name":o.label,"short_name":o.label,"id":start,"start_url":start,"display":"standalone","theme_color":o.accent,"background_color":"#f6f7f6","icons":icons});
    Ok((
        [
            (header::CONTENT_TYPE, "application/manifest+json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body.to_string(),
    )
        .into_response())
}
