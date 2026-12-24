use super::*;
use std::io::Write;
use zip::write::SimpleFileOptions;
use zip::ZipWriter;

fn package(parts: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = ZipWriter::new(std::io::Cursor::new(vec![]));
    for (name, xml) in parts {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(xml.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// The text of a file by this name.
fn of(name: &str, data: &[u8]) -> Option<String> {
    text(Format::of(name, data).unwrap(), &Arc::new(data.to_vec()))
}

/// One page for each line.
fn pdf(pages: &[&str]) -> Vec<u8> {
    let mut objects = vec![
        "<</Type/Catalog/Pages 2 0 R>>".to_owned(),
        String::new(),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".to_owned(),
    ];
    let mut kids = String::new();
    for words in pages {
        let stream = format!("BT /F1 24 Tf 72 700 Td ({words}) Tj ET");
        let page = objects.len() + 1;
        kids += &format!("{page} 0 R ");
        objects.push(format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]/Contents {} 0 R/Resources<</Font<</F1 3 0 R>>>>>>",
            page + 1
        ));
        objects.push(format!(
            "<</Length {}>>stream\n{stream}\nendstream",
            stream.len()
        ));
    }
    objects[1] = format!("<</Type/Pages/Kids[{kids}]/Count {}>>", pages.len());
    let mut out = "%PDF-1.4\n".to_owned();
    let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for (number, object) in (1..).zip(&objects) {
        table += &format!("{:010} 00000 n \n", out.len());
        out += &format!("{number} 0 obj\n{object}\nendobj\n");
    }
    let start = out.len();
    out += &table;
    out += &format!("trailer<</Size {}/Root 1 0 R>>\n", objects.len() + 1);
    out += &format!("startxref\n{start}\n%%EOF");
    out.into_bytes()
}

#[test]
fn plain_text_in_every_unicode_form_is_read() {
    let words = "Budget, பட்ஜெட்\r\n\u{1f600} बजट";
    let utf16 =
        |order: fn(u16) -> [u8; 2]| words.encode_utf16().flat_map(order).collect::<Vec<u8>>();
    let marked = |mark: &[u8], rest: &[u8]| [mark, rest].concat();
    for data in [
        words.as_bytes().to_vec(),
        marked(b"\xef\xbb\xbf", words.as_bytes()),
        marked(b"\xff\xfe", &utf16(u16::to_le_bytes)),
        marked(b"\xfe\xff", &utf16(u16::to_be_bytes)),
        utf16(u16::to_le_bytes),
        utf16(u16::to_be_bytes),
    ] {
        for name in ["a.txt", "a.md", "A.CSV"] {
            assert_eq!(of(name, &data).unwrap(), "Budget, பட்ஜெட்\n\u{1f600} बजट");
        }
    }
    for other in [
        &b"caf\xe9 au lait"[..],
        b"MZ\x90\x01\x02\x00\xff\xff",
        b"\xff\xfe\x00\xd8",
        b" \n ",
    ] {
        assert_eq!(of("a.txt", other), None);
    }
}

#[test]
fn word_files_are_read() {
    let body = r#"<w:document xmlns:w="w"><w:body>
        <w:p><w:pPr><w:tabs><w:tab w:val="left"/></w:tabs></w:pPr>
            <w:r><w:t>Costs &amp; </w:t></w:r><w:r><w:t xml:space="preserve">plans &#2980;</w:t></w:r></w:p>
        <w:p/>
        <w:tbl><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
        <w:p><w:r><w:delText>gone</w:delText><w:t>one</w:t><w:br/><w:t>two</w:t><w:tab/><w:t>three</w:t></w:r></w:p>
        <mc:AlternateContent><mc:Choice><w:p><w:r><w:t>box</w:t></w:r></w:p></mc:Choice>
            <mc:Fallback><w:p><w:r><w:t>box</w:t></w:r></w:p></mc:Fallback></mc:AlternateContent>
        </w:body></w:document>"#;
    let data = package(&[("word/document.xml", body)]);
    assert_eq!(
        of("a.docx", &data).unwrap(),
        "Costs & plans த\n\nA\tB\none\ntwo\tthree\nbox"
    );
    // Made by macOS.
    let real = include_bytes!("fixtures/plan.docx");
    assert_eq!(
        of("plan.docx", real).unwrap(),
        "Plan for பட்ஜெட்\nSecond line"
    );
}

#[test]
fn an_empty_first_cell_does_not_join_two_rows() {
    let cell = |words: &str| format!("<w:tc><w:p><w:t>{words}</w:t></w:p></w:tc>");
    let row = |a: &str, b: &str| format!("<w:tr>{}{}</w:tr>", cell(a), cell(b));
    let table = format!("<w:tbl>{}{}</w:tbl>", row("Total", "10"), row("", "20"));
    let data = package(&[("word/document.xml", &table)]);
    assert_eq!(of("a.docx", &data).unwrap(), "Total\t10\n\t20");
}

#[test]
fn slides_and_sheets_are_read_in_order() {
    let slide = |words: &str| {
        format!(r#"<p:sld xmlns:a="a"><a:p><a:r><a:t>{words}</a:t></a:r></a:p></p:sld>"#)
    };
    let (one, two, ten, said) = (slide("One"), slide("Two"), slide("Ten"), slide("Say this"));
    let data = package(&[
        ("ppt/presentation.xml", ""),
        ("ppt/slides/slide10.xml", &ten),
        ("ppt/slides/slide2.xml", &two),
        ("ppt/slides/slide1.xml", &one),
        ("ppt/slides/_rels/slide1.xml.rels", "<x/>"),
        ("ppt/notesSlides/notesSlide1.xml", &said),
    ]);
    assert_eq!(
        of("a.pptx", &data).unwrap(),
        "One\n\nTwo\n\nTen\n\nSay this"
    );

    let data = package(&[
        ("xl/workbook.xml", ""),
        (
            "xl/sharedStrings.xml",
            "<sst><si><t>Name</t></si><si><r><t>Cost </t></r><r><t>now</t></r></si></sst>",
        ),
        (
            "xl/worksheets/sheet1.xml",
            r#"<worksheet><sheetData><row><c t="s"><v>0</v></c><c t="s"><v>1</v></c><c t="s"><v>99</v></c></row>
               <row><c t="inlineStr"><is><t>Ravi</t></is></c><c><f>1+1</f><v>2</v></c></row></sheetData></worksheet>"#,
        ),
    ]);
    assert_eq!(of("a.xlsx", &data).unwrap(), "Name\tCost now\nRavi\t2");
}

#[cfg(target_os = "macos")]
#[test]
fn pdf_and_rtf_files_are_read() {
    let data = pdf(&["First page", "Second page"]);
    assert_eq!(of("a.pdf", &data).unwrap(), "First page\nSecond page");
    let rtf = br"{\rtf1\ansi\ansicpg1252{\fonttbl\f0 Arial;}{\info{\title Hidden}}\f0 Caf\'e9 \b now\b0\par \u2980?!}";
    assert_eq!(of("a.rtf", rtf).unwrap(), "Café now\nத!");
    // Named by its content.
    assert_eq!(Format::of("a.txt", &data), Some(Format::Pdf));
    assert_eq!(Format::of("a.pdf", rtf), Some(Format::Rtf));
}

#[test]
fn damaged_and_hostile_files_have_no_text_and_do_no_harm() {
    let word = |xml: &str| package(&[("word/document.xml", xml)]);
    let whole = word("<w:p><w:t>words</w:t></w:p>");
    let mut samples = vec![
        whole.clone(),
        pdf(&["Some words"]),
        br"{\rtf1 words}".to_vec(),
    ];
    samples.push(package(&[
        ("xl/workbook.xml", ""),
        ("xl/worksheets/sheet1.xml", "<c"),
    ]));
    for data in &samples {
        for end in (0..data.len()).step_by(7) {
            for name in ["a.pdf", "a.docx", "a.xlsx", "a.pptx", "a.rtf"] {
                let _ = of(name, &data[..end]);
            }
        }
        for at in (0..data.len()).step_by(11) {
            let mut damaged = data.clone();
            damaged[at] ^= 0xff;
            let _ = of("a.docx", &damaged);
        }
    }
    // Password protected Word files are not archives.
    assert_eq!(of("a.docx", b"\xd0\xcf\x11\xe0 and so on"), None);
    // Entities that a file defines itself are not followed.
    let entity = r#"<!DOCTYPE x [<!ENTITY e SYSTEM "file:///etc/passwd"><!ENTITY l "lol">]>
        <w:p><w:t>a&e;&l;b</w:t></w:p>"#;
    assert_eq!(of("a.docx", &word(entity)).unwrap(), "ab");
}

#[test]
fn a_small_file_cannot_become_a_huge_text() {
    let long = "word ".repeat(8 * 1024 * 1024);
    let bomb = package(&[(
        "word/document.xml",
        &format!("<w:p><w:t>{long}</w:t></w:p>"),
    )]);
    assert!(bomb.len() < 200_000);
    assert_eq!(of("a.docx", &bomb), None);

    let shared = format!("<si><t>{}</t></si>", "x".repeat(1_000_000));
    let cells = r#"<c t="s"><v>0</v></c>"#.repeat(100_000);
    let sheet = package(&[
        ("xl/workbook.xml", ""),
        ("xl/sharedStrings.xml", &shared),
        ("xl/worksheets/sheet1.xml", &cells),
    ]);
    assert_eq!(of("a.xlsx", &sheet).unwrap().len(), MAX_TEXT);
    let text = "a".repeat(MAX_TEXT + 10);
    assert_eq!(of("a.txt", text.as_bytes()).unwrap().len(), MAX_TEXT);
}

#[test]
fn names_are_made_safe() {
    for (name, safe) in [
        ("Plan.pdf", "Plan.pdf"),
        ("/Users/me/Plan v1.2.pdf", "Plan v1.2.pdf"),
        ("../../.ssh/config.txt", "config.txt"),
        (".hidden.txt", "hidden.txt"),
        ("..", "File"),
        ("", "File"),
        (".pdf", "pdf"),
        ("exe\u{202e}fdp.pdf", "exefdp.pdf"),
        ("a:b\\c\n.txt", "a-b-c.txt"),
        ("பட்ஜெட்.docx", "பட்ஜெட்.docx"),
        ("cafe\u{301}.md", "caf\u{e9}.md"),
    ] {
        assert_eq!(clean_name(name), safe);
    }
    let long = clean_name(&format!("{}.pdf", "ப".repeat(500)));
    assert!(long.ends_with("ப.pdf") && long.chars().count() == MAX_NAME + 4);
}
