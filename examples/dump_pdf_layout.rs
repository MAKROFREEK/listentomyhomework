use std::path::PathBuf;

use listentomyhomework::app_data::AppData;
use listentomyhomework::pdf::{PdfEngine, PdfiumEngine};
use serde_json::json;

fn main() {
    let path = PathBuf::from(std::env::args().nth(1).expect("pdf path"));
    let app_data = AppData::from_root("/tmp/ltmh-pdf-dump");
    let engine = PdfiumEngine::open(&path, &app_data).expect("open pdf");
    let page = engine.page(0).expect("page");

    let chars = page
        .chars
        .iter()
        .map(|character| {
            json!({
                "text": character.text.to_string(),
                "left": character.bounds.left,
                "bottom": character.bounds.bottom,
                "right": character.bounds.right,
                "top": character.bounds.top,
                "origin_x": character.origin_x,
                "origin_y": character.origin_y,
                "font_size": character.font_size,
                "rotation_degrees": character.rotation_degrees,
            })
        })
        .collect::<Vec<_>>();

    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "width": page.width,
            "height": page.height,
            "chars": chars,
            "structure_order": page.structure_order,
        }))
        .unwrap()
    );
}
