//! Pictures of the devices, as TIA Portal draws them.
//!
//! They come from the TIA Portal of the user: front panels (XAML in the packages of the
//! hardware catalogue) and the bitmaps of GSD files. Nothing of Siemens is distributed;
//! without TIA Portal the window shows symbols of its own.

mod gsd;

pub use gsd::*;

use super::xml::{self, Node};
use base64::prelude::{Engine as _, BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};
use std::io::Read;
use std::path::{Path, PathBuf};

const MAX_ENTRY: u64 = 4 * 1024 * 1024;

const MAX_SHAPES: usize = 1500;

const MAX_SIDE: usize = 1024;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Picture {
    pub width: f64,
    pub height: f64,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shapes: Vec<Shape>,
    /// RGBA of a bitmap, in Base64.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pixels: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Shape {
    /// `rect`, `ellipse`, `line`, `path` or `text`.
    pub k: &'static str,
    pub x: f64,
    pub y: f64,
    /// Size, or the end of a line.
    pub w: f64,
    pub h: f64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fill: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub stroke: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub line: f64,
    /// The text, or the way of a path.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub d: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub size: f64,
    #[serde(skip_serializing_if = "is_zero")]
    pub turn: f64,
}

fn is_zero(value: &f64) -> bool {
    *value == 0.0
}

// ---------------------------------------------------------------------------
// Front panels
// ---------------------------------------------------------------------------

/// Where each drawing is: its name without signs, the package and the name in it.
pub struct Catalogue(Vec<(String, PathBuf, String)>);

fn plain(name: &str) -> String {
    let all = name.chars().filter(char::is_ascii_alphanumeric);
    all.map(|c| c.to_ascii_lowercase()).collect()
}

fn packages(folder: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if depth < 12 {
                packages(&path, depth + 1, out);
            }
        } else if path.extension().is_some_and(|e| e == "mpk") {
            out.push(path);
        }
    }
}
impl Catalogue {
    /// `portal` is the folder of TIA Portal.
    pub fn read(portal: &Path) -> Self {
        let mut files = Vec::new();
        packages(&portal.join("Data").join("XDD"), 0, &mut files);
        let mut all = Vec::new();
        for file in files {
            let archive = std::fs::File::open(&file).map(zip::ZipArchive::new);
            if let Ok(Ok(archive)) = archive {
                let names = archive.file_names().flatten();
                let names = names.filter(|n| n.ends_with(".xaml"));
                all.extend(names.map(|n| {
                    let stem = n.trim_end_matches(".xaml");
                    (plain(stem), file.clone(), n.to_string())
                }));
            }
        }
        all.sort();
        Self(all)
    }

    /// The drawing for the type of a device, such as `SCALANCE X208 PRO`.
    pub fn find(&self, model: &str) -> Option<Picture> {
        wanted(model).iter().find_map(|name| {
            let mut found: Vec<_> = self
                .0
                .iter()
                .filter_map(|e| Some((view(e.0.strip_prefix(name.as_str())?)?, e)))
                .collect();
            found.sort_by_key(|(rank, e)| (*rank, e.0.len()));
            found
                .iter()
                .find_map(|(_, (_, file, name))| draw(&unzip(file, name)?))
        })
    }
}

/// Which view the rest of a name tells: the detailed one is the best, others are of
/// another device or of a part.
fn view(rest: &str) -> Option<usize> {
    let rest = rest.strip_prefix("hmirack").unwrap_or(rest);
    [
        "detailedv13",
        "detailed",
        "det",
        "",
        "preview",
        "prev",
        "simplified",
    ]
    .iter()
    .position(|v| *v == rest)
}

/// Beginnings of the names of drawings, the best one first.
fn wanted(model: &str) -> Vec<String> {
    let upper = model.to_uppercase();
    let word = |start: &str| -> Option<String> {
        let rest = upper.split_once(start)?.1.trim_start();
        let word: String = rest
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        (!word.is_empty()).then_some(word)
    };
    let mut names = Vec::new();
    if let Some(cpu) = word("CPU ").filter(|c| c.starts_with(|c: char| c.is_ascii_digit())) {
        let ports = upper.split_once('-').map_or("", |(_, rest)| rest);
        let ports = plain(ports.trim_end_matches("SAFETY"));
        names.push(format!("s7{}cpu{ports}", cpu.to_lowercase()));
        names.push(format!(
            "s7{}cpu{}",
            cpu.to_lowercase(),
            ports.trim_end_matches("dp")
        ));
        names.push(format!("s7{}cpu", cpu.to_lowercase()));
        names.push(format!("s7{}", cpu.to_lowercase()));
    }
    if upper.starts_with("IM 155-6") {
        names.push("et200spdevice2pnports".into());
        names.push("et200spdeviceba".into());
    }
    if upper.starts_with("ET 200ECO PN") {
        names.push("et200ecopn".into());
    }
    if let Some(unit) = word("CU2").map(|w| format!("CU2{w}")) {
        let unit = unit.to_lowercase();
        // The units for the field are drawn alike.
        for unit in [unit.clone(), unit.replace("cu240d", "cu250d")] {
            names.push(format!("g120{unit}2dpf"));
            names.push(format!("g120{unit}2dp"));
        }
        names.push("sinamicsg120pm250d".into());
    }
    if upper == "PC" {
        names.push("mddpcrack".into());
    }
    // The catalogue calls the comfort panels by an older name.
    names.push(plain(&upper.replace("COMFORT", "STANDARD")));
    names.push(plain(model));
    names.retain(|n| n.len() > 3);
    names
}

fn unzip(file: &Path, name: &str) -> Option<String> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(file).ok()?).ok()?;
    let entry = archive.by_name(name).ok()?;
    let mut data = Vec::new();
    entry.take(MAX_ENTRY).read_to_end(&mut data).ok()?;
    if data.first() == Some(&b'x') {
        let packed = std::mem::take(&mut data);
        flate2::read::ZlibDecoder::new(packed.as_slice())
            .take(MAX_ENTRY)
            .read_to_end(&mut data)
            .ok()?;
    }
    String::from_utf8(data).ok()
}

/// Colours of the styles, whose definitions are not in the packages.
fn style(name: &str) -> &'static str {
    let has = |part: &str| name.contains(part);
    match () {
        () if has("FAILSAFE_YELLOW") => "#f6d400",
        () if has("PETROL") => "#009999",
        () if has("HMI_DISPLAY") => "#33506e",
        () if has("LABEL_BLACK") || has("MEMORY_CARD") => "#2b2f33",
        () if has("NAMING_PANEL_OUTLINE") => "#8f999f",
        () if has("NAMING_PANEL") || has("LABEL_WHITE") => "#f4f6f7",
        () if has("BLUE") => "#6f9fc4",
        () if has("GREEN") => "#6aa84f",
        () if has("RACK") => "#d5dadd",
        () if has("SILVER") && has("OUTLINE") => "#8d979d",
        () if has("SILVER") => "#c9d0d4",
        () if has("INTERFACE_PANEL_DEEP") => "#23292e",
        () if has("INTERFACE_DISABLED") => "#9aa4aa",
        () if has("INTERFACE_ETHERNET") => "#4b8f5a",
        () if has("INTERFACE") => "#4a555d",
        () if has("OUTLINE") => "#59646b",
        () if has("STANDOUT") => "#aeb7bc",
        () if has("LED") => "#b9c1c6",
        () if has("PANEL") || has("GREY") || has("COLOR") => "#c3cacf",
        () => "",
    }
}

fn colour(value: Option<&str>) -> String {
    let value = value.unwrap_or_default().trim();
    if let Some(hex) = value.strip_prefix('#') {
        if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return String::new();
        }
        return match hex.len() {
            8 if hex.starts_with("00") => String::new(),
            8 => format!("#{}", hex.get(2..).unwrap_or_default()),
            3 | 6 => format!("#{hex}"),
            _ => String::new(),
        };
    }
    let named = !value.is_empty()
        && !value.eq_ignore_ascii_case("transparent")
        && value.bytes().all(|b| b.is_ascii_alphabetic());
    if named {
        value.to_lowercase()
    } else {
        String::new()
    }
}

fn number(node: &Node, key: &str) -> f64 {
    let value = node.attr(key).and_then(|v| v.trim().parse::<f64>().ok());
    value.filter(|v| v.is_finite()).unwrap_or_default()
}

/// The colour of an element: its own one, or that of its style.
fn paint(node: &Node, key: &str) -> String {
    let own = colour(node.attr(key));
    if !own.is_empty() || node.attr(key).is_some() {
        return own;
    }
    style(node.attr("Style").unwrap_or_default()).into()
}

fn path(data: &str) -> String {
    let data = data.trim();
    // `F0` and `F1` say how a figure is filled; SVG has another word for it.
    let data = data
        .strip_prefix("F1")
        .or(data.strip_prefix("F0"))
        .unwrap_or(data);
    let good = |c: char| c.is_ascii_digit() || " ,.-+eE\n\r\tMmLlHhVvCcSsQqTtAaZz".contains(c);
    match data.chars().all(good) && data.len() < 20_000 {
        true => data.trim().to_string(),
        false => String::new(),
    }
}

fn walk(node: &Node, x: f64, y: f64, out: &mut Vec<Shape>) {
    let hidden = node.attr("Visibility").is_some_and(|v| v != "Visible");
    if hidden || node.name.contains('.') || out.len() >= MAX_SHAPES {
        return;
    }
    let (x, y) = (
        x + number(node, "Canvas.Left"),
        y + number(node, "Canvas.Top"),
    );
    let shape = Shape {
        x,
        y,
        w: number(node, "Width"),
        h: number(node, "Height"),
        stroke: colour(node.attr("Stroke")),
        line: number(node, "StrokeThickness"),
        ..Shape::default()
    };
    match node.name.as_str() {
        "Line" => out.push(Shape {
            k: "line",
            x: x + number(node, "X1"),
            y: y + number(node, "Y1"),
            w: x + number(node, "X2"),
            h: y + number(node, "Y2"),
            ..shape
        }),
        "Ellipse" => out.push(Shape {
            k: "ellipse",
            fill: paint(node, "Fill"),
            ..shape
        }),
        "Rectangle" => out.push(Shape {
            k: "rect",
            fill: paint(node, "Fill"),
            ..shape
        }),
        "Path" | "Polygon" => {
            let d = match node.attr("Points") {
                Some(points) => path(&format!("M{points}Z")),
                None => path(node.attr("Data").unwrap_or_default()),
            };
            if !d.is_empty() {
                out.push(Shape {
                    k: "path",
                    fill: paint(node, "Fill"),
                    d,
                    ..shape
                });
            }
        }
        "Label" | "TextBlock" => {
            let text = node.attr("Content").or(node.attr("Text"));
            let text = text.unwrap_or(&node.text).trim();
            let turned = node
                .children
                .iter()
                .find(|c| c.name.ends_with("RenderTransform"));
            let turn = turned.and_then(|t| t.child("RotateTransform"));
            let large = node.attr("Style").is_some_and(|s| s.contains("LARGE"));
            let size = match number(node, "FontSize") {
                0.0 if large => 16.0,
                0.0 => 8.0,
                size => size,
            };
            if !text.is_empty() && !text.starts_with('{') {
                out.push(Shape {
                    k: "text",
                    fill: colour(node.attr("Foreground")),
                    d: text.chars().take(60).collect(),
                    size,
                    turn: turn.map_or(0.0, |t| number(t, "Angle")),
                    ..shape
                });
            }
        }
        "Image" => {
            // The mark of the maker; other bitmaps are left out.
            if node
                .attr("Source")
                .is_some_and(|s| s.contains("Firmenmarke"))
            {
                out.push(Shape {
                    k: "text",
                    fill: "#009999".into(),
                    d: "SIEMENS".into(),
                    size: shape.w / 4.6,
                    ..shape
                });
            }
        }
        _ => {
            let edge = colour(node.attr("BorderBrush"));
            let fill = paint(node, "Background");
            if shape.w > 0.0 && shape.h > 0.0 && !(fill.is_empty() && edge.is_empty()) {
                let line = node.attr("BorderThickness").unwrap_or_default();
                let line = line.split(',').next().and_then(|t| t.trim().parse().ok());
                out.push(Shape {
                    k: "rect",
                    fill,
                    line: if edge.is_empty() {
                        0.0
                    } else {
                        line.unwrap_or(1.0)
                    },
                    stroke: edge,
                    ..shape
                });
            }
            for child in &node.children {
                walk(child, x, y, out);
            }
        }
    }
}

pub fn draw(xaml: &str) -> Option<Picture> {
    let root = xml::parse(xaml).ok()?;
    let mut shapes = Vec::new();
    walk(&root, 0.0, 0.0, &mut shapes);
    let (width, height) = (number(&root, "Width"), number(&root, "Height"));
    (width > 0.0 && height > 0.0 && !shapes.is_empty()).then_some(Picture {
        width,
        height,
        shapes,
        pixels: String::new(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
