//! A finished project for the simulated CPU, so that it can be tried without TIA Portal: a
//! packing line with a drive, a stopper and a press, in LAD, GRAPH and SCL.
//!
//! It is our own program, written for this purpose, and holds no data of a real plant. Its
//! texts are there in Polish and English, in the form that an import has them.

use super::scene::Texts;
use crate::tia::mirror::Mirror;
use serde::Deserialize;
use serde_json::Value;

const PACKING_LINE: &str = include_str!("example/packing_line.json");

#[derive(Deserialize)]
struct File {
    mirror: Mirror,
    plant: Value,
    hmi: Value,
}

/// `\u{1}pl-PL\u{2}text\u{1}en-US\u{2}text` in one language, the first one by default.
fn in_language<'a>(text: &'a str, language: &str) -> &'a str {
    let Some(rest) = text.strip_prefix('\u{1}') else {
        return text;
    };
    let all = || rest.split('\u{1}').filter_map(|p| p.split_once('\u{2}'));
    let wanted = all().find(|(l, _)| l.starts_with(language));
    wanted.or_else(|| all().next()).map_or("", |(_, text)| text)
}

fn translate(value: &mut Value, language: &str) {
    match value {
        Value::String(text) => *text = in_language(text, language).to_string(),
        Value::Array(all) => all.iter_mut().for_each(|v| translate(v, language)),
        Value::Object(all) => all.values_mut().for_each(|v| translate(v, language)),
        _ => {}
    }
}

/// The program, and the plant with its drawing in the language of the window (`pl`, `en`).
pub fn packing_line(language: &str) -> Result<(Mirror, Texts), String> {
    let mut file: File = serde_json::from_str(PACKING_LINE).map_err(|e| e.to_string())?;
    translate(&mut file.plant, language);
    translate(&mut file.hmi, language);
    let texts = Texts {
        plant: file.plant.to_string(),
        hmi: file.hmi.to_string(),
    };
    Ok((file.mirror, texts))
}
