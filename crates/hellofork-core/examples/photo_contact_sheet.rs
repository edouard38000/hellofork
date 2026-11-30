//! Live check for the Photos service: five dish phrases through Openverse, and through Pexels when
//! `PEXELS_KEY` is set. Prints a Markdown table and writes `target/photo-contact-sheet.html` to open in a browser.
//!
//!     cargo run -p hellofork-core --example photo_contact_sheet
//!     PEXELS_KEY=... cargo run -p hellofork-core --example photo_contact_sheet
//!
//! `PEXELS_KEY` is for this check only; the app reads the key the person saves in Settings.

use hellofork_core::photos::PhotoClient;
use hellofork_core::types::Photo;

const PHRASES: [&str; 5] = [
    "honey garlic chicken with rice",
    "beef tacos",
    "creamy tuscan salmon",
    "vegetable stir fry noodles",
    "mushroom risotto",
];

#[tokio::main]
async fn main() {
    let client = PhotoClient::shared();
    let key = std::env::var("PEXELS_KEY")
        .ok()
        .filter(|k| !k.trim().is_empty());
    let mut html = String::from(
        "<!doctype html><meta charset=utf-8><title>Photo contact sheet</title>\
         <style>body{font:16px system-ui;margin:24px}td{vertical-align:top;padding:8px;width:33%}\
         img{width:100%;aspect-ratio:3/2;object-fit:cover;border-radius:8px}</style>\
         <table><tr><th>Phrase</th><th>Openverse</th><th>Pexels</th></tr>",
    );
    println!("| Phrase | Source | Photo | Credit | Page |\n|---|---|---|---|---|");
    for phrase in PHRASES {
        let openverse = client.find_openverse(phrase).await;
        let pexels = match &key {
            Some(k) => Some(client.find_pexels(phrase, k).await),
            None => None,
        };
        html.push_str(&format!("<tr><td>{phrase}</td>"));
        for (name, result) in [("Openverse", Some(openverse)), ("Pexels", pexels)] {
            let cell = match result {
                None => "no PEXELS_KEY".to_string(),
                Some(Err(e)) => format!("error: {e}"),
                Some(Ok(None)) => "nothing found".to_string(),
                Some(Ok(Some(p))) => {
                    print_row(phrase, name, &p);
                    format!(
                        "<img src=\"{}\"><br>{} ({}×{})",
                        p.url.as_deref().unwrap_or(""),
                        p.credit,
                        p.width.unwrap_or(0),
                        p.height.unwrap_or(0)
                    )
                }
            };
            if !cell.starts_with("<img") {
                println!("| {phrase} | {name} | {cell} | | |");
            }
            html.push_str(&format!("<td>{cell}</td>"));
        }
        html.push_str("</tr>");
    }
    html.push_str("</table>");
    let out = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../target/photo-contact-sheet.html"
    );
    std::fs::create_dir_all(std::path::Path::new(out).parent().unwrap()).expect("make target/");
    std::fs::write(out, html).expect("write the contact sheet");
    eprintln!("wrote {out}");
}

fn print_row(phrase: &str, source: &str, p: &Photo) {
    println!(
        "| {phrase} | {source} | {} | {} ({}) | {} |",
        p.url.as_deref().unwrap_or(""),
        p.credit,
        p.license.as_deref().unwrap_or(""),
        p.source_url.as_deref().unwrap_or("")
    );
}
