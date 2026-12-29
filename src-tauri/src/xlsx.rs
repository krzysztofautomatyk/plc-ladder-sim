//! Excel workbooks: writing plain tables, and reading those that TIA Portal exports.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use crate::tia::xml::{self, escape, Node};
use serde::Deserialize;
use std::io::{Cursor, Read, Seek, Write};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const MAX_PART: u64 = 64 * 1024 * 1024;
const MAX_ROWS: usize = 100_000;
const MAX_CELLS: usize = 5_000_000;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Sheet {
    pub name: String,
    /// The first row is the heading.
    pub rows: Vec<Vec<String>>,
}

/// `A`, `B`, … `AA` for a column counted from 0.
fn column(mut n: usize) -> String {
    let mut out = String::new();
    loop {
        let letter = char::from(b'A' + u8::try_from(n % 26).unwrap_or_default());
        out.insert(0, letter);
        match n / 26 {
            0 => return out,
            rest => n = rest - 1,
        }
    }
}

/// Names of sheets have at most 31 signs and not all of them.
fn sheet_name(name: &str, at: usize) -> String {
    let good = name.chars().filter(|c| !r"[]:*?/\'".contains(*c));
    let name: String = good.take(31).collect();
    match name.trim() {
        "" => format!("Arkusz{}", at + 1),
        name => name.to_string(),
    }
}

fn table(sheet: &Sheet) -> String {
    let widest = sheet.rows.iter().map(Vec::len).max().unwrap_or_default();
    let width = |c: usize| {
        let cells = sheet.rows.iter().take(500).filter_map(|r| r.get(c));
        let longest = cells.map(|t| t.chars().count()).max().unwrap_or_default();
        longest.clamp(8, 60) + 2
    };
    let mut out = String::from(
        "<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">\
         <sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" \
         activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews>",
    );
    if widest > 0 {
        out.push_str("<cols>");
        for c in 0..widest {
            let (n, w) = (c + 1, width(c));
            out.push_str(&format!(
                "<col min=\"{n}\" max=\"{n}\" width=\"{w}\" customWidth=\"1\"/>"
            ));
        }
        out.push_str("</cols>");
    }
    out.push_str("<sheetData>");
    for (r, row) in sheet.rows.iter().enumerate() {
        out.push_str(&format!("<row r=\"{}\">", r + 1));
        for (c, text) in row.iter().enumerate().filter(|(_, t)| !t.is_empty()) {
            // Always as text: `=1+1` in a comment must stay a comment.
            let style = if r == 0 { " s=\"1\"" } else { "" };
            out.push_str(&format!(
                "<c r=\"{}{}\" t=\"inlineStr\"{style}><is><t xml:space=\"preserve\">{}</t></is></c>",
                column(c),
                r + 1,
                escape(text)
            ));
        }
        out.push_str("</row>");
    }
    out.push_str("</sheetData>");
    if widest > 0 && sheet.rows.len() > 1 {
        let last = format!("{}{}", column(widest - 1), sheet.rows.len());
        out.push_str(&format!("<autoFilter ref=\"A1:{last}\"/>"));
    }
    out + "</worksheet>"
}

pub fn write(sheets: &[Sheet]) -> Result<Vec<u8>, String> {
    let head = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";
    let main = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let office = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let package = "http://schemas.openxmlformats.org/package/2006";
    let format = "application/vnd.openxmlformats-officedocument.spreadsheetml";
    let (mut types, mut list, mut links) = (String::new(), String::new(), String::new());
    let mut taken: Vec<String> = Vec::new();
    for (i, sheet) in sheets.iter().enumerate() {
        let n = i + 1;
        let mut name = sheet_name(&sheet.name, i);
        if taken.contains(&name.to_lowercase()) {
            name = format!("{} {n}", name.chars().take(27).collect::<String>());
        }
        taken.push(name.to_lowercase());
        types += &format!("<Override PartName=\"/xl/worksheets/sheet{n}.xml\" ContentType=\"{format}.worksheet+xml\"/>");
        list += &format!(
            "<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>",
            escape(&name)
        );
        links += &format!("<Relationship Id=\"rId{n}\" Type=\"{office}/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>");
    }
    let styles = sheets.len() + 1;
    let mut parts = vec![
        ("[Content_Types].xml".to_string(), format!("<Types xmlns=\"{package}/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"{format}.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"{format}.styles+xml\"/>{types}</Types>")),
        ("_rels/.rels".into(), format!("<Relationships xmlns=\"{package}/relationships\"><Relationship Id=\"rId1\" Type=\"{office}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
        ("xl/workbook.xml".into(), format!("<workbook xmlns=\"{main}\" xmlns:r=\"{office}\"><sheets>{list}</sheets></workbook>")),
        ("xl/_rels/workbook.xml.rels".into(), format!("<Relationships xmlns=\"{package}/relationships\">{links}<Relationship Id=\"rId{styles}\" Type=\"{office}/styles\" Target=\"styles.xml\"/></Relationships>")),
        ("xl/styles.xml".into(), format!("<styleSheet xmlns=\"{main}\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"3\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill><fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFDCE9F7\"/></patternFill></fill></fills><borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf/></cellStyleXfs><cellXfs count=\"2\"><xf xfId=\"0\"/><xf xfId=\"0\" fontId=\"1\" fillId=\"2\" applyFont=\"1\" applyFill=\"1\"/></cellXfs></styleSheet>")),
    ];
    for (i, sheet) in sheets.iter().enumerate() {
        parts.push((format!("xl/worksheets/sheet{}.xml", i + 1), table(sheet)));
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default();
    for (name, content) in parts {
        zip.start_file(name, options).map_err(|e| e.to_string())?;
        zip.write_all(format!("{head}{content}").as_bytes())
            .map_err(|e| e.to_string())?;
    }
    let done = zip.finish().map_err(|e| e.to_string())?;
    Ok(done.into_inner())
}

fn part<R: Read + Seek>(zip: &mut ZipArchive<R>, name: &str) -> Result<Node, String> {
    let file = zip.by_name(name).map_err(|e| format!("{name}: {e}"))?;
    let mut text = String::new();
    file.take(MAX_PART)
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    xml::parse(&text)
}

/// All the text below a node: a shared string can have several pieces.
fn text_in(node: &Node) -> String {
    if node.name == "t" {
        return node.text.clone();
    }
    let inner = node.children.iter().filter(|c| c.name != "rPh");
    inner.map(text_in).collect()
}

/// The column of a cell such as `AB12`, counted from 0.
fn column_of(cell: &str) -> usize {
    let letters = cell.bytes().take_while(u8::is_ascii_uppercase);
    let n = letters.fold(0usize, |n, b| {
        n.saturating_mul(26)
            .saturating_add(usize::from(b - b'A') + 1)
    });
    n.saturating_sub(1).min(16_383)
}

/// The sheets of a workbook as text.
pub fn read(data: &[u8]) -> Result<Vec<Sheet>, String> {
    let mut zip = ZipArchive::new(Cursor::new(data)).map_err(|e| e.to_string())?;
    let shared: Vec<String> = match part(&mut zip, "xl/sharedStrings.xml") {
        Ok(node) => node.all("si").map(text_in).collect(),
        Err(_) => Vec::new(),
    };
    let book = part(&mut zip, "xl/workbook.xml")?;
    let links = part(&mut zip, "xl/_rels/workbook.xml.rels")?;
    let mut out = Vec::new();
    // One cell far to the right makes a whole row, so what is counted is what is made.
    let mut room = MAX_CELLS;
    for sheet in book.all("sheets").flat_map(|s| s.all("sheet")) {
        let id = sheet
            .attrs
            .iter()
            .find(|(k, _)| k.ends_with(":id"))
            .map(|(_, v)| v.as_str());
        let link = links.children.iter().find(|l| l.attr("Id") == id);
        let Some(target) = link.and_then(|l| l.attr("Target")) else {
            continue;
        };
        let path = match target.strip_prefix('/') {
            Some(path) => path.to_string(),
            None => format!("xl/{target}"),
        };
        let content = part(&mut zip, &path)?;
        let mut rows = Vec::new();
        for row in content
            .all("sheetData")
            .flat_map(|d| d.all("row"))
            .take(MAX_ROWS)
        {
            let mut cells: Vec<String> = Vec::new();
            for cell in row.all("c") {
                let at = cell.attr("r").map_or(cells.len(), column_of);
                let value = cell.child("v").map_or("", |v| v.text.as_str());
                let text = match cell.attr("t") {
                    Some("s") => {
                        let index = value.trim().parse::<usize>().ok();
                        index
                            .and_then(|i| shared.get(i))
                            .cloned()
                            .unwrap_or_default()
                    }
                    Some("inlineStr") => cell.child("is").map(text_in).unwrap_or_default(),
                    _ => value.to_string(),
                };
                if cells.len() <= at {
                    room = room
                        .checked_sub(at + 1 - cells.len())
                        .ok_or("the workbook has too many cells")?;
                    cells.resize(at + 1, String::new());
                }
                if let Some(slot) = cells.get_mut(at) {
                    *slot = text;
                }
            }
            rows.push(cells);
        }
        out.push(Sheet {
            name: sheet.attr("name").unwrap_or_default().into(),
            rows,
        });
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_read_again() {
        let sheet = |name: &str| Sheet {
            name: name.into(),
            rows: vec![
                vec!["Tag".into(), "Adres".into(), "Komentarz".into()],
                vec!["Żuraw <1> & \"x\"".into(), String::new(), "=1+1".into()],
            ],
        };
        let data = write(&[sheet("Lista I/O"), sheet("Lista IO")]).unwrap();
        let back = read(&data).unwrap();
        assert_eq!(back[0].name, "Lista IO");
        // Two sheets of one name would make the file unreadable for Excel.
        assert_eq!(back[1].name, "Lista IO 2");
        assert_eq!(back[0].rows, sheet("").rows);
        assert!(read(b"PK nothing").is_err());
    }

    /// TIA Portal writes prefixes, shared strings and full paths.
    #[test]
    fn a_workbook_of_tia_portal_is_read() {
        let main = "xmlns:x=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"";
        let parts = [
            ("xl/workbook.xml", format!("\u{feff}<x:workbook {main}><x:sheets><x:sheet name=\"Instance alarms\" sheetId=\"1\" r:id=\"R3\" xmlns:r=\"r\"/></x:sheets></x:workbook>")),
            ("xl/_rels/workbook.xml.rels", "<Relationships><Relationship Target=\"/xl/worksheets/sheet.xml\" Id=\"R3\"/></Relationships>".into()),
            ("xl/sharedStrings.xml", format!("<x:sst {main}><x:si><x:t>Location</x:t></x:si><x:si><x:r><x:t>Brak </x:t></x:r><x:r><x:t>oleju</x:t></x:r></x:si></x:sst>")),
            ("xl/worksheets/sheet.xml", format!("<x:worksheet {main}><x:sheetData><x:row r=\"1\"><x:c r=\"A1\" t=\"s\"><x:v>0</x:v></x:c></x:row><x:row r=\"2\"><x:c r=\"C2\" t=\"s\"><x:v>1</x:v></x:c></x:row></x:sheetData></x:worksheet>")),
        ];
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, content) in parts {
            zip.start_file(name, SimpleFileOptions::default()).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        }
        let sheets = read(&zip.finish().unwrap().into_inner()).unwrap();
        assert_eq!(sheets[0].name, "Instance alarms");
        assert_eq!(
            sheets[0].rows,
            [vec!["Location"], vec!["", "", "Brak oleju"]]
        );
    }

    #[test]
    fn columns_have_letters() {
        for (n, name) in [(0, "A"), (25, "Z"), (26, "AA"), (701, "ZZ"), (702, "AAA")] {
            assert_eq!(column(n), name);
            assert_eq!(column_of(&format!("{name}12")), n);
        }
    }
}
