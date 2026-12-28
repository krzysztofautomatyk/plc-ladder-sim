//! Screens, tags and text lists of a panel (WinCC Comfort and Advanced), and its alarms
//! from the workbook that TIA Portal exports: Openness does not hand them out.

use super::mirror::{chosen, comment_in, Body, Screen, Tag, Thing};
use super::xml::{self, Node};
use crate::xlsx::Sheet;

fn number(node: &Node, key: &str) -> f64 {
    let value = node.property(key).parse::<f64>().ok();
    value.filter(|v| v.is_finite()).unwrap_or_default()
}

/// Names that a list of links points to, for example the tag of a dynamic.
fn link<'a>(node: &'a Node, name: &str) -> &'a str {
    let list = node.child("LinkList").and_then(|l| l.child(name));
    list.and_then(|n| n.child("Name"))
        .map_or("", |n| n.text.trim())
}

/// `255, 0, 0` or `0xFF0000` or a name as a colour of the page.
fn colour(text: &str) -> String {
    let parts: Vec<u8> = text
        .split(',')
        .filter_map(|p| p.trim().parse().ok())
        .collect();
    match parts.as_slice() {
        [r, g, b] | [_, r, g, b] => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => String::new(),
    }
}

/// WinCC keeps texts as `<body><p>…</p></body>`.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in text.replace("</p><p>", " ").chars() {
        match c {
            '<' => inside = true,
            '>' if inside => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}

/// Every tag below an object, of its dynamics and its events, and the screens it opens.
fn links_below(node: &Node, tags: &mut Vec<String>, opens: &mut Vec<String>) {
    let add = |list: &mut Vec<String>, name: &str| {
        if !name.is_empty() && !list.iter().any(|t| t == name) {
            list.push(name.to_string());
        }
    };
    add(tags, link(node, "Tag"));
    match node.property("Name") {
        "Tag" => add(tags, link(node, "Value")),
        "Screen name" | "Popup screen name" => add(opens, link(node, "Value")),
        _ => {}
    }
    for child in node.all("ObjectList").flat_map(|l| &l.children) {
        // An object in a group is told by itself.
        if child.attr("CompositionName") != Some("ScreenItems") {
            links_below(child, tags, opens);
        }
    }
}

/// The first property of this name in the objects below, for example the size of a font.
fn below<'a>(node: &'a Node, key: &str) -> &'a str {
    for child in node.all("ObjectList").flat_map(|l| &l.children) {
        let found = match child.property(key) {
            "" => below(child, key),
            value => value,
        };
        if !found.is_empty() {
            return found;
        }
    }
    ""
}

/// `<Item>772, 228</Item><Item>862, 228</Item>` or the ends of a line.
fn points(node: &Node) -> String {
    let all = node.property("Points").split("</Item>");
    let pairs = all.filter_map(|p| {
        let (x, y) = p.rsplit('>').next()?.split_once(',')?;
        let (x, y): (f64, f64) = (x.trim().parse().ok()?, y.trim().parse().ok()?);
        Some(format!("{x},{y}"))
    });
    let pairs: Vec<String> = pairs.collect();
    if pairs.is_empty() && !node.property("EndLeft").is_empty() {
        let at = |key: &str| number(node, key);
        let (x, y) = (at("StartLeft"), at("StartTop"));
        return format!("{x},{y} {},{}", at("EndLeft"), at("EndTop"));
    }
    pairs.join(" ")
}

fn things(node: &Node, culture: &str, out: &mut Vec<Thing>) {
    for child in node.all("ObjectList").flat_map(|l| &l.children) {
        if child.attr("CompositionName") != Some("ScreenItems") {
            if child.name.ends_with("ScreenLayer") {
                things(child, culture, out);
            }
            continue;
        }
        let kind = child.name.rsplit('.').next().unwrap_or_default();
        // A group has no place of its own; its parts are measured from the screen.
        if kind == "Group" {
            things(child, culture, out);
            continue;
        }
        let mut thing = Thing {
            kind: kind.to_string(),
            name: match child.property("ObjectName") {
                "" => child.property("Name").to_string(),
                name => name.to_string(),
            },
            x: number(child, "Left"),
            y: number(child, "Top"),
            width: number(child, "Width"),
            height: number(child, "Height"),
            back: match child.property("BackFillStyle") {
                "Transparent" => "none".into(),
                _ => colour(child.property("BackColor")),
            },
            fore: match child.property("Color") {
                "" => colour(child.property("ForeColor")),
                line => colour(line),
            },
            size: below(child, "FontSize").parse().unwrap_or_default(),
            points: points(child),
            ..Thing::default()
        };
        // `_GlobalLib@$@HMI@$@LMotorIcon V 15.13.0`
        let of = child.property("FaceplateTypeName").rsplit("@$@").next();
        if let Some(of) = of.filter(|of| !of.is_empty()) {
            thing.kind = of.split(" V ").next().unwrap_or_default().to_string();
        }
        let own = ["Text", "TextOff", "TextOn"].iter();
        let mut texts: Vec<String> = own.map(|t| comment_in(child, t, culture)).collect();
        for part in child.all("ObjectList").flat_map(|l| &l.children) {
            if part.name.ends_with("InterfacePropertyText") {
                texts.push(comment_in(part, "Text", culture));
            }
        }
        let texts = texts.iter().map(|t| plain(t));
        thing.text = texts
            .into_iter()
            .find(|t| !t.is_empty())
            .unwrap_or_default();
        links_below(child, &mut thing.tags, &mut thing.opens);
        out.push(thing);
    }
}

pub fn body(text: &str, culture: &str) -> Result<Body, String> {
    let root = xml::parse(text)?;
    let object = root
        .children
        .iter()
        .find(|n| n.name.starts_with("Hmi."))
        .ok_or("the file has no object of a panel")?;
    let mut out = Body {
        comment: comment_in(object, "Comment", culture),
        ..Body::default()
    };
    let objects = || object.all("ObjectList").flat_map(|l| &l.children);
    if object.name.starts_with("Hmi.Screen.") {
        let mut screen = Screen {
            width: number(object, "Width"),
            height: number(object, "Height"),
            back: colour(object.property("BackColor")),
            template: link(object, "Template").to_string(),
            things: Vec::new(),
        };
        things(object, culture, &mut screen.things);
        out.screen = Some(screen);
    } else if object.name == "Hmi.Tag.TagTable" {
        for tag in objects().filter(|n| n.name == "Hmi.Tag.Tag") {
            out.tags.push(Tag {
                name: tag.property("Name").into(),
                r#type: link(tag, "DataType").into(),
                address: tag.property("LogicalAddress").into(),
                comment: comment_in(tag, "Comment", culture),
                link: link(tag, "ControllerTag").into(),
                more: link(tag, "Connection").into(),
                ..Tag::default()
            });
        }
    } else if object.name.ends_with("TextList") {
        for entry in objects().filter(|n| n.name.ends_with("TextListEntry")) {
            let (from, to) = (entry.property("From"), entry.property("To"));
            out.tags.push(Tag {
                name: if from == to || to.is_empty() {
                    from.into()
                } else {
                    format!("{from}…{to}")
                },
                comment: comment_in(entry, "Text", culture),
                ..Tag::default()
            });
        }
    } else {
        // A connection: its properties tell the partner.
        let list = object.all("AttributeList").flat_map(|l| &l.children);
        for value in list.filter(|n| !n.text.trim().is_empty()) {
            out.facts
                .insert(value.name.clone(), value.text.trim().into());
        }
        for key in ["Partner", "Node", "Station", "Interface"] {
            let name = link(object, key);
            if !name.is_empty() {
                out.facts.insert(key.into(), name.into());
            }
        }
    }
    Ok(out)
}

/// The alarms of the workbook `HMIAlarms.xlsx`. The headings are in the language of TIA
/// Portal, so each one is found by a word that it has in English, German or Polish.
pub fn alarms(sheets: &[Sheet], culture: &str) -> Vec<Tag> {
    let mut out = Vec::new();
    for sheet in sheets {
        let Some((head, rows)) = sheet.rows.split_first() else {
            continue;
        };
        let head: Vec<String> = head.iter().map(|h| h.to_lowercase()).collect();
        let find = |words: &[&str]| {
            head.iter()
                .position(|h| words.iter().any(|w| h.contains(w)))
        };
        let text = |h: &String| {
            h.contains("alarm text") || h.contains("meldetext") || h.contains("tekst alarmu")
        };
        let texts: Vec<usize> = (0..head.len())
            .filter(|i| head.get(*i).is_some_and(text))
            .collect();
        let (Some(id), Some(tag)) = (
            head.iter().position(|h| h == "id"),
            find(&[
                "trigger tag",
                "triggervariable",
                "trigger-variable",
                "zmienna wyzwal",
            ]),
        ) else {
            continue;
        };
        let bit = find(&["trigger bit", "triggerbit", "trigger-bit", "bit wyzwal"]);
        let class = find(&["class", "klasse", "klasa"]);
        for row in rows {
            let cell = |i: usize| row.get(i).map_or("", |t| t.trim());
            if cell(id).is_empty() {
                continue;
            }
            // `Alarm text [en-GB], Alarm text 1`
            let all = texts.iter().map(|i| {
                let head = head.get(*i).map_or("", String::as_str);
                let language = head.split_once('[').and_then(|(_, r)| r.split_once(']'));
                (language.map_or("", |(l, _)| l), cell(*i))
            });
            let named: Vec<(String, &str)> = all.map(|(l, t)| (locale(l), t)).collect();
            out.push(Tag {
                name: cell(id).into(),
                r#type: class.map_or("", cell).into(),
                address: bit.map_or("", cell).into(),
                comment: chosen(named.iter().map(|(l, t)| (l.as_str(), *t)), culture),
                link: match cell(tag) {
                    "<No value>" | "<Brak wartości>" => String::new(),
                    tag => tag.into(),
                },
                more: sheet.name.clone(),
                ..Tag::default()
            });
        }
    }
    out
}

/// `en-gb` as TIA Portal writes it: `en-GB`.
fn locale(text: &str) -> String {
    match text.split_once('-') {
        Some((language, land)) => format!("{language}-{}", land.to_uppercase()),
        None => text.to_string(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::super::mirror::in_language;
    use super::*;

    #[test]
    fn a_screen_has_its_things_with_text_and_tags() {
        let xml = r#"<Document><Hmi.Screen.Screen ID="0"><AttributeList><Height>480</Height><Name>Start</Name><Width>800</Width><BackColor>182, 182, 182</BackColor></AttributeList><LinkList><Template TargetID="@OpenLink"><Name>Szablon</Name></Template></LinkList><ObjectList><Hmi.Screen.ScreenLayer ID="1" CompositionName="Layers"><ObjectList><Hmi.Screen.Button ID="2" CompositionName="ScreenItems"><AttributeList><Height>40</Height><Left>10</Left><ObjectName>Guzik</ObjectName><Top>20</Top><Width>100</Width></AttributeList><ObjectList><MultilingualText ID="3" CompositionName="TextOff"><ObjectList><MultilingualTextItem ID="4"><AttributeList><Culture>en-GB</Culture><Text>&lt;body&gt;&lt;p&gt;Start&lt;/p&gt;&lt;/body&gt;</Text></AttributeList></MultilingualTextItem></ObjectList></MultilingualText><Hmi.Globalization.MultiLingualFont ID="7" CompositionName="Font"><ObjectList><Hmi.Globalization.FontItem ID="8" CompositionName="Items"><AttributeList><FontSize>12</FontSize></AttributeList></Hmi.Globalization.FontItem></ObjectList></Hmi.Globalization.MultiLingualFont><Hmi.Event.Event ID="5" CompositionName="Events"><ObjectList><Hmi.Event.FunctionListEntryParameter ID="6" CompositionName="Parameters"><AttributeList><Name>Tag</Name></AttributeList><LinkList><Value TargetID="@OpenLink"><Name>Praca</Name></Value></LinkList></Hmi.Event.FunctionListEntryParameter><Hmi.Event.FunctionListEntryParameter ID="9" CompositionName="Parameters"><AttributeList><Name>Screen name</Name></AttributeList><LinkList><Value TargetID="@OpenLink"><Name>Alarmy</Name></Value></LinkList></Hmi.Event.FunctionListEntryParameter></ObjectList></Hmi.Event.Event></ObjectList></Hmi.Screen.Button><Hmi.Screen.Group ID="A" CompositionName="ScreenItems"><ObjectList><Hmi.Screen.Polygon ID="B" CompositionName="ScreenItems"><AttributeList><Points>&lt;Item&gt;772, 228&lt;/Item&gt;&lt;Item&gt;862, 228&lt;/Item&gt;</Points></AttributeList></Hmi.Screen.Polygon><Hmi.Screen.FaceplateInstance ID="C" CompositionName="ScreenItems"><AttributeList><FaceplateTypeName>_Lib@$@Icons@$@Silnik V 1.2.0</FaceplateTypeName></AttributeList></Hmi.Screen.FaceplateInstance></ObjectList></Hmi.Screen.Group></ObjectList></Hmi.Screen.ScreenLayer></ObjectList></Hmi.Screen.Screen></Document>"#;
        let screen = body(xml, "en-GB").unwrap().screen.unwrap();
        assert_eq!((screen.width, screen.template.as_str()), (800.0, "Szablon"));
        let thing = &screen.things[0];
        assert_eq!(
            (thing.kind.as_str(), thing.name.as_str()),
            ("Button", "Guzik")
        );
        assert_eq!((thing.x, thing.height), (10.0, 40.0));
        assert_eq!(
            (thing.text.as_str(), &thing.tags),
            ("Start", &vec!["Praca".to_string()])
        );
        assert_eq!(
            (thing.size, &thing.opens),
            (12.0, &vec!["Alarmy".to_string()])
        );
        assert_eq!(screen.things[1].points, "772,228 862,228");
        assert_eq!(screen.things[2].kind, "Silnik");
        assert_eq!(screen.back, "#b6b6b6");
    }

    #[test]
    fn a_tag_of_a_panel_knows_its_place_in_the_plc() {
        let xml = r#"<Document><Hmi.Tag.TagTable ID="0"><AttributeList><Name>T</Name></AttributeList><ObjectList><Hmi.Tag.Tag ID="1" CompositionName="Tags"><AttributeList><Name>Praca</Name></AttributeList><LinkList><Connection TargetID="@OpenLink"><Name>PLC</Name></Connection><ControllerTag TargetID="@OpenLink"><Name>Dane.Praca</Name></ControllerTag><DataType TargetID="@OpenLink"><Name>Bool</Name></DataType></LinkList></Hmi.Tag.Tag></ObjectList></Hmi.Tag.TagTable></Document>"#;
        let tags = body(xml, "en-GB").unwrap().tags;
        let tag = &tags[0];
        assert_eq!(
            (tag.name.as_str(), tag.link.as_str()),
            ("Praca", "Dane.Praca")
        );
        assert_eq!((tag.r#type.as_str(), tag.more.as_str()), ("Bool", "PLC"));
    }

    #[test]
    fn alarms_come_from_the_workbook() {
        let row = |cells: &[&str]| cells.iter().map(|c| c.to_string()).collect::<Vec<_>>();
        let sheet = Sheet {
            name: "DiscreteAlarms".into(),
            rows: vec![
                row(&[
                    "ID",
                    "Name",
                    "Alarm text [en-GB], Alarm text",
                    "Alarm text [sv-SE], Alarm text",
                    "Class",
                    "Trigger tag",
                    "Trigger bit",
                ]),
                row(&["1", "A1", "Oil low", "Olja", "Errors", "Alarmy", "3"]),
                row(&["2", "A2", "Same", "Same", "Errors", "<No value>", "0"]),
                row(&["", ""]),
            ],
        };
        let other = Sheet {
            name: "Info".into(),
            rows: vec![row(&["Version"]), row(&["1"])],
        };
        let found = alarms(&[other, sheet], "en-GB");
        assert_eq!(found.len(), 2);
        assert_eq!(
            (found[0].link.as_str(), found[0].address.as_str()),
            ("Alarmy", "3")
        );
        assert_eq!(in_language(&found[0].comment, "sv-SE"), "Olja");
        assert_eq!(
            (found[1].comment.as_str(), found[1].link.as_str()),
            ("Same", "")
        );
    }
}
