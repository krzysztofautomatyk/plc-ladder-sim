//! Tests of `pictures`.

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
    let devices = serde_json::json!([{"type": "GSD:GSDML-X.XML/D"}, {"type": "System:Device.S7"}]);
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
