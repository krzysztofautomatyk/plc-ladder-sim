//! Pictures of the devices, as TIA Portal draws them.
//!
//! They come from the TIA Portal of the user: front panels (XAML in the packages of the
//! hardware catalogue) and the bitmaps of GSD files. Nothing of Siemens is distributed;
//! without TIA Portal the window shows symbols of its own.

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

// ---------------------------------------------------------------------------
// GSD files
// ---------------------------------------------------------------------------

/// A GSD file with its bitmaps, as it is kept with an import.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gsd {
    pub name: String,
    /// Names and contents (Base64), the GSD file first.
    pub files: Vec<(String, String)>,
}

/// What the window shows of it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct GsdFacts {
    pub name: String,
    pub vendor: String,
    pub family: String,
    pub text: String,
    pub files: Vec<String>,
    pub devices: Vec<String>,
}

/// `GSDML-….XML` out of `GSD:GSDML-….XML/DAP/DAP 1`.
pub fn gsd_name(kind: &str) -> Option<&str> {
    kind.strip_prefix("GSD:")?.split('/').next()
}

fn bytes(gsd: &Gsd, name: &str) -> Option<Vec<u8>> {
    let mut all = gsd.files.iter();
    let (_, data) = all.find(|(n, _)| n.eq_ignore_ascii_case(name))?;
    BASE64_STANDARD.decode(data).ok()
}

pub fn contents(all: &[Gsd]) -> Vec<(String, Vec<u8>)> {
    let files = all.iter().flat_map(|g| &g.files);
    files
        .filter_map(|(n, d)| Some((n.clone(), BASE64_STANDARD.decode(d).ok()?)))
        .collect()
}

/// Some makers write their GSD files in UTF-16.
fn decode(data: &[u8]) -> String {
    let pairs = |rest: &[u8], big: bool| {
        let units = rest.chunks_exact(2).filter_map(|c| {
            let two: [u8; 2] = c.try_into().ok()?;
            Some(match big {
                true => u16::from_be_bytes(two),
                false => u16::from_le_bytes(two),
            })
        });
        char::decode_utf16(units)
            .map(|c| c.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    };
    match data {
        [0xff, 0xfe, rest @ ..] => pairs(rest, false),
        [0xfe, 0xff, rest @ ..] => pairs(rest, true),
        _ => String::from_utf8_lossy(data).into_owned(),
    }
}

fn text_of(gsd: &Gsd) -> Option<Node> {
    let (name, _) = gsd.files.first()?;
    let data = bytes(gsd, name)?;
    xml::parse(&decode(&data)).ok()
}

fn each<'a>(node: &'a Node, name: &str, out: &mut Vec<&'a Node>) {
    for child in &node.children {
        if child.name == name {
            out.push(child);
        }
        each(child, name, out);
    }
}

fn all<'a>(node: &'a Node, name: &str) -> Vec<&'a Node> {
    let mut out = Vec::new();
    each(node, name, &mut out);
    out
}

pub fn facts(gsd: &Gsd) -> GsdFacts {
    let mut out = GsdFacts {
        name: gsd.name.clone(),
        files: gsd.files.iter().map(|(n, _)| n.clone()).collect(),
        ..GsdFacts::default()
    };
    let Some(root) = text_of(gsd) else {
        return out;
    };
    let texts: HashMap<&str, &str> = all(&root, "PrimaryLanguage")
        .iter()
        .flat_map(|l| l.all("Text"))
        .filter_map(|t| Some((t.attr("TextId")?, t.attr("Value")?)))
        .collect();
    let value = |name: &str, key: &str| {
        let node = all(&root, name).into_iter().next();
        node.and_then(|n| n.attr(key))
            .unwrap_or_default()
            .to_string()
    };
    out.vendor = value("VendorName", "Value");
    out.family = value("Family", "ProductFamily");
    let id = value("InfoText", "TextId");
    out.text = texts.get(id.as_str()).unwrap_or(&"").to_string();
    for point in all(&root, "DeviceAccessPointItem") {
        let name = point.child("ModuleInfo").and_then(|m| m.child("Name"));
        let id = name.and_then(|n| n.attr("TextId")).unwrap_or_default();
        let text = texts.get(id).copied().unwrap_or_default().to_string();
        if !text.is_empty() && !out.devices.contains(&text) {
            out.devices.push(text);
        }
    }
    out
}

/// The bitmap that a GSD file names for a device of the type `GSD:…/DAP/<id>`.
pub fn gsd_picture(all_gsd: &[Gsd], kind: &str) -> Option<Picture> {
    let name = gsd_name(kind)?;
    let gsd = all_gsd.iter().find(|g| g.name.eq_ignore_ascii_case(name))?;
    let root = text_of(gsd)?;
    let id = kind.split_once("/DAP/").map_or("", |(_, id)| id);
    let points = all(&root, "DeviceAccessPointItem");
    let own = points.iter().find(|p| p.attr("ID") == Some(id));
    let target = own.or(points.first()).and_then(|p| {
        let marks = all(p, "GraphicItemRef");
        let symbol = marks
            .iter()
            .find(|r| r.attr("Type") == Some("DeviceSymbol"));
        symbol.or(marks.first())?.attr("GraphicItemTarget")
    });
    let file = all(&root, "GraphicItem")
        .into_iter()
        .find(|g| target.is_some() && g.attr("ID") == target)
        .and_then(|g| g.attr("GraphicFile"));
    let named = file.and_then(|f| bytes(gsd, &format!("{f}.bmp")).or_else(|| bytes(gsd, f)));
    named.and_then(|data| bitmap(&data))
}

/// The types of GSD files that the devices of a project use.
pub fn used(devices: &Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for device in devices.as_array().into_iter().flatten() {
        let kind = device
            .get("type")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if let Some(name) = gsd_name(kind) {
            if !out.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                out.push(name.to_string());
            }
        }
    }
    out
}

/// Collects the GSD files of a project: from the project itself, then from TIA Portal.
pub fn collect(names: &[String], project: Option<&Path>, portals: &[PathBuf]) -> Vec<Gsd> {
    let own = project.map(|p| p.join("AdditionalFiles").join("GSD"));
    let mut out = Vec::new();
    for name in names {
        let lower = name.to_lowercase();
        let stem = lower.trim_end_matches(".xml").to_string();
        let installed = portals.iter().map(|p| p.join(&stem));
        let folders: Vec<PathBuf> = own.iter().cloned().chain(installed).collect();
        let found = folders.iter().find_map(|f| gsd_in(f, name));
        out.extend(found);
    }
    out
}

fn gsd_in(folder: &Path, name: &str) -> Option<Gsd> {
    let entries: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    let file = |wanted: &str| -> Option<(String, String)> {
        let path = entries.iter().find(|p| {
            let own = p.file_name().unwrap_or_default().to_string_lossy();
            own.eq_ignore_ascii_case(wanted)
        })?;
        let size = std::fs::metadata(path).ok()?.len();
        let data = (size <= MAX_ENTRY * 4).then(|| std::fs::read(path).ok())??;
        let own = path.file_name()?.to_string_lossy().into_owned();
        Some((own, BASE64_STANDARD.encode(data)))
    };
    let mut gsd = Gsd {
        name: name.to_string(),
        files: vec![file(name)?],
    };
    let mut pictures: BTreeMap<String, (String, String)> = BTreeMap::new();
    for item in all(&text_of(&gsd)?, "GraphicItem") {
        let Some(name) = item.attr("GraphicFile") else {
            continue;
        };
        if let Some(found) = file(&format!("{name}.bmp")).or_else(|| file(name)) {
            pictures.insert(name.to_lowercase(), found);
        }
    }
    gsd.files.extend(pictures.into_values());
    Some(gsd)
}

// ---------------------------------------------------------------------------
// Bitmaps
// ---------------------------------------------------------------------------

/// An uncompressed Windows bitmap, which is what GSD files have.
fn bitmap(data: &[u8]) -> Option<Picture> {
    let int = |at: usize| -> Option<i64> {
        let bytes: [u8; 4] = data.get(at..at + 4)?.try_into().ok()?;
        Some(i64::from(i32::from_le_bytes(bytes)))
    };
    if data.get(..2)? != b"BM" {
        return None;
    }
    let (start, header) = (
        usize::try_from(int(10)?).ok()?,
        usize::try_from(int(14)?).ok()?,
    );
    let (width, high) = (usize::try_from(int(18)?).ok()?, int(22)?);
    let height = usize::try_from(high.abs()).ok()?;
    let bits = usize::from(u16::from_le_bytes(data.get(28..30)?.try_into().ok()?));
    let packed = int(30)?;
    let fits = (1..=MAX_SIDE).contains(&width) && (1..=MAX_SIDE).contains(&height);
    if !fits || !(packed == 0 || packed == 3 && bits == 32) || ![1, 4, 8, 24, 32].contains(&bits) {
        return None;
    }
    let palette = 14usize.checked_add(header)?;
    let row = (width * bits).div_ceil(32) * 4;
    let mut out = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        // The last line comes first, unless the height is negative.
        let line = if high > 0 { height - 1 - y } else { y };
        let line = data.get(start.checked_add(line * row)?..)?.get(..row)?;
        for x in 0..width {
            let bgr = if bits >= 24 {
                line.get(x * bits / 8..x * bits / 8 + 3)?
            } else {
                let byte = usize::from(*line.get(x * bits / 8)?);
                let shift = 8 - bits - x * bits % 8;
                let index = byte >> shift & ((1 << bits) - 1);
                data.get(palette + index * 4..palette + index * 4 + 3)?
            };
            let [b, g, r] = bgr.try_into().ok()?;
            out.extend([r, g, b, 255]);
        }
    }
    Some(Picture {
        width: width as f64,
        height: height as f64,
        shapes: Vec::new(),
        pixels: BASE64_STANDARD.encode(out),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn a_front_panel_becomes_shapes() {
        let xaml = r##"<Canvas xmlns="p" Width="70" Height="106"><Canvas.Resources><Style /></Canvas.Resources>
            <StackPanel Width="70" Height="106" Style="{StaticResource COLOR_PETROL}" />
            <Canvas Canvas.Left="8" Canvas.Top="16"><Line X1="1" X2="5" Y1="2" Y2="2" Stroke="#FF102030" StrokeThickness="2" />
              <Label Canvas.Left="1" Content="P1" FontSize="6"><Label.RenderTransform><RotateTransform Angle="90" /></Label.RenderTransform></Label></Canvas>
            <Path Data="F1 M 0,0 L 5,5 Z" Fill="Black" /><Path Data="url(javascript:1)" Fill="Red" />
            <StackPanel Width="5" Height="5" Background="#00FFFFFF" /><Ellipse Width="2" Height="2" Visibility="Hidden" /></Canvas>"##;
        let picture = draw(xaml).unwrap();
        let kinds: Vec<_> = picture.shapes.iter().map(|s| s.k).collect();
        assert_eq!(kinds, ["rect", "line", "text", "path"]);
        assert_eq!(picture.shapes[0].fill, "#009999");
        let line = &picture.shapes[1];
        assert_eq!(
            (line.x, line.y, line.w, line.stroke.as_str()),
            (9.0, 18.0, 13.0, "#102030")
        );
        assert_eq!(
            (picture.shapes[2].turn, picture.shapes[2].d.as_str()),
            (90.0, "P1")
        );
        assert_eq!(picture.shapes[3].d, "M 0,0 L 5,5 Z");
        assert!(draw("<Canvas />").is_none());
    }

    #[test]
    fn utf_16_is_read_as_well() {
        let mut data = vec![0xff, 0xfe];
        data.extend("<ż/>".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(decode(&data), "<ż/>");
        assert_eq!(decode("<ż/>".as_bytes()), "<ż/>");
    }

    #[test]
    fn types_lead_to_the_names_of_the_catalogue() {
        let find = |model: &str, names: &[&str]| {
            let names = names.iter().map(|n| plain(n)).collect::<Vec<_>>();
            wanted(model).iter().find_map(|w| {
                let mut fits: Vec<_> = names
                    .iter()
                    .filter_map(|n| Some((view(n.strip_prefix(w.as_str())?)?, n.clone())))
                    .collect();
                fits.sort();
                fits.first().map(|(_, n)| n.clone())
            })
        };
        let x208 = [
            "ScalanceX208_PRO_Simplified",
            "ScalanceX208_PRO_Detailed_v13",
            "ScalanceX208_Simplified",
        ];
        assert_eq!(
            find("SCALANCE X208 PRO", &x208).unwrap(),
            "scalancex208prodetailedv13"
        );
        assert_eq!(
            find("SCALANCE X208", &x208).unwrap(),
            "scalancex208simplified"
        );
        let cpu = [
            "S71517-CPU_3PN+DP-Detailed",
            "S71517F-CPU_3PN+DP-Detailed",
            "S71517F-CPU_3PN+DP-Topological",
        ];
        assert_eq!(
            find("CPU 1517F-3 PN/DP", &cpu).unwrap(),
            "s71517fcpu3pndpdetailed"
        );
        let panels = [
            "TP1500StandardOut_HmiRack.Detailed",
            "TP1500Standard_HmiRack.Detailed",
        ];
        assert_eq!(
            find("TP1500 Comfort", &panels).unwrap(),
            "tp1500standardhmirackdetailed"
        );
        let drives = ["G120_CU250D_2DP_F_Det", "G120_CU240E_2DP_Det"];
        assert_eq!(find("CU240D-2 PN-F", &drives).unwrap(), "g120cu250d2dpfdet");
        assert_eq!(find("Nieznany", &x208), None);
    }

    fn bmp() -> Vec<u8> {
        // Two pixels of 24 bits in one line: red and blue.
        let mut data = b"BM".to_vec();
        for value in [62u32, 0, 54, 40, 2, 1] {
            data.extend(value.to_le_bytes());
        }
        data.extend([1, 0, 24, 0]);
        data.extend([0; 24]);
        data.extend([0, 0, 255, 255, 0, 0, 0, 0]);
        data
    }

    #[test]
    fn a_gsd_file_gives_facts_and_the_bitmap_of_the_device() {
        let folder = std::env::temp_dir().join(format!("plc-gsd-{}", uuid::Uuid::new_v4()));
        let own = folder.join("AdditionalFiles").join("GSD");
        std::fs::create_dir_all(&own).unwrap();
        let xml = r#"<ISO15745Profile xmlns="g"><VendorName Value="ESD" /><InfoText TextId="I" /><Family ProductFamily="LOCC" /><DeviceAccessPointItem ID="A"><ModuleInfo><Name TextId="N" /></ModuleInfo><Graphics><GraphicItemRef Type="DeviceSymbol" GraphicItemTarget="7" /></Graphics></DeviceAccessPointItem><GraphicsList><GraphicItem ID="7" GraphicFile="Box-1" /></GraphicsList><ExternalTextList><PrimaryLanguage><Text TextId="I" Value="Bezpieczniki" /><Text TextId="N" Value="LOCC-Box" /></PrimaryLanguage></ExternalTextList></ISO15745Profile>"#;
        std::fs::write(own.join("gsdml-x.xml"), xml).unwrap();
        std::fs::write(own.join("BOX-1.bmp"), bmp()).unwrap();
        let devices =
            serde_json::json!([{"type": "GSD:GSDML-X.XML/D"}, {"type": "System:Device.S7"}]);
        let names = used(&devices);
        let all = collect(&names, Some(&folder), &[]);
        std::fs::remove_dir_all(folder).unwrap();
        let facts = facts(&all[0]);
        assert_eq!(
            (facts.vendor.as_str(), facts.text.as_str()),
            ("ESD", "Bezpieczniki")
        );
        assert_eq!(facts.devices, ["LOCC-Box"]);
        assert_eq!(facts.files, ["gsdml-x.xml", "BOX-1.bmp"]);
        let picture = gsd_picture(&all, "GSD:GSDML-X.XML/DAP/A").unwrap();
        let pixels = BASE64_STANDARD.decode(picture.pixels).unwrap();
        assert_eq!(pixels, [255, 0, 0, 255, 0, 0, 255, 255]);
        assert!(gsd_picture(&all, "GSD:OTHER.XML/D").is_none());
        // A file that ends too early is no picture.
        assert!(bitmap(&bmp()[..58]).is_none());
    }
}
