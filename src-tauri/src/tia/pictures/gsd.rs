//! GSD files of devices.

use super::*;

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

pub(super) fn bytes(gsd: &Gsd, name: &str) -> Option<Vec<u8>> {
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
pub(super) fn decode(data: &[u8]) -> String {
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

pub(super) fn all<'a>(node: &'a Node, name: &str) -> Vec<&'a Node> {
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
pub(super) fn bitmap(data: &[u8]) -> Option<Picture> {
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
