use axum::{
    Router,
    body::{Body, to_bytes},
    http::Request,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use fila_api::{app, init, seed};
use image::{GenericImageView, ImageFormat, Rgb, RgbImage};
use serde_json::{Value, json};
use std::io::Cursor;
use tower::ServiceExt;

async fn call(a: &Router, req: Request<Body>, status: u16) -> Vec<u8> {
    let r = a.clone().oneshot(req).await.unwrap();
    let code = r.status().as_u16();
    let b = to_bytes(r.into_body(), 3 * 1024 * 1024).await.unwrap();
    assert_eq!(
        code,
        status,
        "{}",
        String::from_utf8_lossy(&b[..b.len().min(200)])
    );
    b.to_vec()
}
async fn preview(a: &Router, data: Vec<u8>, status: u16) -> Vec<u8> {
    let req = Request::post("/api/demo/icon/preview")
        .header("content-type", "application/octet-stream")
        .body(Body::from(data))
        .unwrap();
    let b = call(a, req, status).await;
    if status == 200 {
        let v: Value = serde_json::from_slice(&b).unwrap();
        STANDARD.decode(v["png"].as_str().unwrap()).unwrap()
    } else {
        vec![]
    }
}
async fn settings(a: &Router, logo: &str, status: u16) {
    let req = Request::post(format!("/api/demo/lluna/{}", seed::current()))
        .header("content-type", "application/json")
        .body(Body::from(
            json!({"action":"settings","emblem":"sol","accent":"#265594","logo":logo,
        "starts":"2020-01-01","ends":"2099-12-31","methods":["TPV"]})
            .to_string(),
        ))
        .unwrap();
    call(a, req, status).await;
}
async fn get(a: &Router, url: &str, status: u16) -> Vec<u8> {
    call(a, Request::get(url).body(Body::empty()).unwrap(), status).await
}
async fn manifest(a: &Router) -> Value {
    serde_json::from_slice(&get(a, "/api/demo/lluna/manifest.webmanifest", 200).await).unwrap()
}
#[tokio::test]
async fn vector_logo_is_normalized_and_scoped() {
    let a = app(init("sqlite::memory:").await.unwrap());
    let svg=br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50"><rect width="100" height="50" fill="red"/></svg>"#;
    let png = preview(&a, svg.to_vec(), 200).await;
    let image = image::load_from_memory(&png).unwrap();
    assert_eq!(image.dimensions(), (512, 512));
    assert_eq!(image.get_pixel(0, 0)[3], 0);
    assert_eq!(image.get_pixel(256, 256)[0], 255);
    let old = manifest(&a).await;
    settings(&a, &STANDARD.encode(png), 200).await;
    let m = manifest(&a).await;
    assert_ne!(old, m);
    assert_eq!(m["start_url"], "/?cabila=lluna");
    let link = m["icons"][0]["src"].as_str().unwrap();
    assert!(!link.contains("preset"));
    for size in [64, 180, 192, 512] {
        let res = get(&a, &link.replace("/192", &format!("/{size}")), 200).await;
        assert_eq!(
            image::load_from_memory(&res).unwrap().dimensions(),
            (size, size)
        );
    }
    get(&a, &link.replace("/lluna/", "/torres/"), 404).await;
    settings(&a, "dato-rechazado", 422).await;
    assert_eq!(manifest(&a).await, m);
    settings(&a, "", 200).await;
    get(&a, link, 404).await;
    let preset = manifest(&a).await;
    let p = preset["icons"][0]["src"].as_str().unwrap();
    assert!(p.contains("preset-sol"));
    get(&a, p, 200).await;
}
#[tokio::test]
async fn accepts_raster_formats() {
    let a = app(init("sqlite::memory:").await.unwrap());
    for fmt in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
        let img = RgbImage::from_pixel(120, 120, Rgb([21u8, 100, 58]));
        let mut buffer = Cursor::new(Vec::new());
        img.write_to(&mut buffer, fmt).unwrap();
        let raw = preview(&a, buffer.into_inner(), 200).await;
        assert_eq!(image::guess_format(&raw).unwrap(), ImageFormat::Png);
    }
}
#[tokio::test]
async fn rejects_unsupported_and_oversized_content() {
    let a = app(init("sqlite::memory:").await.unwrap());
    for bad in [
        "sin imagen",
        "<svg xmlns='http://www.w3.org/2000/svg'/>",
        "<svg><script/></svg>",
        "<svg><image href='external.png'/></svg>",
    ] {
        preview(&a, bad.as_bytes().to_vec(), 422).await;
    }
    preview(&a, vec![0; 2 * 1024 * 1024 + 1], 413).await;
}
