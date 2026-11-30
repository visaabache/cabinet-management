//! Drafts (المقالات / écrits): pleadings and letters written inside Mizan.
//!
//! A draft's body is a small structured document, never raw HTML: a list of blocks
//! (title, heading, paragraph), each with an alignment and runs of text that may be
//! bold, italic or underlined. The app renders it with plain DOM text, so a body that
//! arrives from another computer cannot carry script. The same structure is turned
//! into a Word file here and into a PDF by the app's web view.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use crate::error::{Error, Result};

/// Largest body accepted, in characters of text (about 150 pages).
pub const MAX_TEXT_CHARS: usize = 300_000;
const MAX_BLOCKS: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BlockKind {
    /// The document's title (e.g. «مقال افتتاحي»).
    H1,
    /// A section heading (e.g. «في الوقائع»).
    H2,
    P,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Align {
    #[default]
    Start,
    Center,
    End,
    Justify,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Run {
    pub t: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub b: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub i: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub u: bool,
}

fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Block {
    pub k: BlockKind,
    #[serde(default)]
    pub a: Align,
    #[serde(default)]
    pub r: Vec<Run>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Body {
    pub v: u32,
    pub blocks: Vec<Block>,
}

fn invalid(code: &'static str) -> Error {
    Error::Validation { field: "body".into(), code }
}

/// Parses and checks a stored body.
pub fn parse(text: &str) -> Result<Body> {
    let body: Body = serde_json::from_str(text).map_err(|_| invalid("invalid"))?;
    if body.v != 1 {
        return Err(invalid("invalid"));
    }
    if body.blocks.len() > MAX_BLOCKS {
        return Err(invalid("too_long"));
    }
    let chars: usize = body.blocks.iter().flat_map(|b| &b.r).map(|r| r.t.chars().count()).sum();
    if chars > MAX_TEXT_CHARS {
        return Err(invalid("too_long"));
    }
    let bad_char = |c: char| c.is_control() && c != '\n' && c != '\t';
    if body.blocks.iter().flat_map(|b| &b.r).any(|r| r.t.chars().any(bad_char)) {
        return Err(invalid("invalid"));
    }
    Ok(body)
}

/// The text of a body, one line per block (used for search).
pub fn plain_text(body: &Body) -> String {
    body.blocks.iter().map(|b| b.r.iter().map(|r| r.t.as_str()).collect::<String>()).collect::<Vec<_>>().join("\n")
}

/// An empty body with one paragraph.
pub fn empty_body() -> Value {
    json!({ "v": 1, "blocks": [{ "k": "p", "a": "start", "r": [] }] })
}

// ---------------------------------------------------------------- Word (.docx)

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// Word reads `left`/`right` on a right-to-left paragraph as start/end.
fn jc(a: Align) -> &'static str {
    match a {
        Align::Start => "left",
        Align::Center => "center",
        Align::End => "right",
        Align::Justify => "both",
    }
}

fn run_xml(run: &Run, kind: BlockKind, rtl: bool, out: &mut String) {
    let size = match kind {
        BlockKind::H1 => 36,
        BlockKind::H2 => 30,
        BlockKind::P => 28,
    };
    let bold = run.b || kind != BlockKind::P;
    let underline = run.u || kind == BlockKind::H2;
    let mut props = String::new();
    if bold {
        props.push_str("<w:b/><w:bCs/>");
    }
    if run.i {
        props.push_str("<w:i/><w:iCs/>");
    }
    if underline {
        props.push_str("<w:u w:val=\"single\"/>");
    }
    props.push_str(&format!("<w:sz w:val=\"{size}\"/><w:szCs w:val=\"{size}\"/>"));
    if rtl {
        props.push_str("<w:rtl/>");
    }
    if !run.t.is_empty() {
        out.push_str(&format!("<w:r><w:rPr>{props}</w:rPr><w:t xml:space=\"preserve\">{}</w:t></w:r>", xml_escape(&run.t)));
    }
}

/// Splits a block's runs at line breaks: each line becomes its own Word paragraph, so a
/// justified line that ends early is not stretched across the page.
fn lines(block: &Block) -> Vec<Vec<Run>> {
    let mut out = vec![Vec::new()];
    for run in &block.r {
        for (i, part) in run.t.split('\n').enumerate() {
            if i > 0 {
                out.push(Vec::new());
            }
            if !part.is_empty() {
                out.last_mut().expect("one line").push(Run { t: part.to_string(), ..run.clone() });
            }
        }
    }
    out
}

fn document_xml(body: &Body, rtl: bool) -> String {
    let mut x = String::from(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<w:document xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" ",
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><w:body>"
    ));
    for block in &body.blocks {
        let parts = lines(block);
        let last = parts.len() - 1;
        for (n, line) in parts.iter().enumerate() {
            x.push_str("<w:p><w:pPr>");
            if rtl {
                x.push_str("<w:bidi/>");
            }
            let before = match block.k {
                _ if n > 0 => 0,
                BlockKind::H1 => 240,
                BlockKind::H2 => 200,
                BlockKind::P => 0,
            };
            let after = if n < last { 0 } else { 120 };
            x.push_str(&format!("<w:spacing w:before=\"{before}\" w:after=\"{after}\" w:line=\"360\" w:lineRule=\"auto\"/>"));
            x.push_str(&format!("<w:jc w:val=\"{}\"/>", jc(block.a)));
            if block.k != BlockKind::P {
                x.push_str("<w:keepNext/>");
            }
            x.push_str("</w:pPr>");
            for run in line {
                run_xml(run, block.k, rtl, &mut x);
            }
            x.push_str("</w:p>");
        }
    }
    // A4, 2.5 cm margins, page number in the footer.
    x.push_str("<w:sectPr><w:footerReference w:type=\"default\" r:id=\"rIdFooter\"/>");
    if rtl {
        x.push_str("<w:bidi/>");
    }
    x.push_str("<w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1417\" w:right=\"1417\" w:bottom=\"1417\" w:left=\"1417\" w:header=\"708\" w:footer=\"708\" w:gutter=\"0\"/></w:sectPr>");
    x.push_str("</w:body></w:document>");
    x
}

fn styles_xml(rtl: bool) -> String {
    let lang = if rtl { "<w:lang w:val=\"ar-MA\" w:bidi=\"ar-MA\"/>" } else { "<w:lang w:val=\"fr-FR\" w:bidi=\"ar-MA\"/>" };
    format!(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
        "<w:docDefaults><w:rPrDefault><w:rPr>",
        "<w:rFonts w:ascii=\"Times New Roman\" w:hAnsi=\"Times New Roman\" w:cs=\"Simplified Arabic\" w:eastAsia=\"Times New Roman\"/>",
        "<w:sz w:val=\"28\"/><w:szCs w:val=\"28\"/>{lang}</w:rPr></w:rPrDefault>",
        "<w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"360\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>",
        "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/></w:style>",
        "</w:styles>"
    ), lang = lang)
}

fn footer_xml(rtl: bool) -> String {
    let bidi = if rtl { "<w:bidi/>" } else { "" };
    format!(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<w:ftr xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
        "<w:p><w:pPr>{bidi}<w:jc w:val=\"center\"/></w:pPr>",
        "<w:r><w:rPr><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/></w:rPr><w:fldChar w:fldCharType=\"begin\"/></w:r>",
        "<w:r><w:rPr><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/></w:rPr><w:instrText xml:space=\"preserve\"> PAGE </w:instrText></w:r>",
        "<w:r><w:rPr><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/></w:rPr><w:fldChar w:fldCharType=\"separate\"/></w:r>",
        "<w:r><w:rPr><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/></w:rPr><w:t>1</w:t></w:r>",
        "<w:r><w:rPr><w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/></w:rPr><w:fldChar w:fldCharType=\"end\"/></w:r>",
        "</w:p></w:ftr>"
    ), bidi = bidi)
}

/// A Word document of the body. `rtl` is true for Arabic drafts.
pub fn to_docx(body: &Body, title: &str, rtl: bool) -> Vec<u8> {
    let content_types = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">",
        "<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>",
        "<Default Extension=\"xml\" ContentType=\"application/xml\"/>",
        "<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>",
        "<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>",
        "<Override PartName=\"/word/footer1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml\"/>",
        "<Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>",
        "</Types>"
    );
    let rels = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        "<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>",
        "<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/>",
        "</Relationships>"
    );
    let doc_rels = concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">",
        "<Relationship Id=\"rIdStyles\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>",
        "<Relationship Id=\"rIdFooter\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer\" Target=\"footer1.xml\"/>",
        "</Relationships>"
    );
    let core = format!(concat!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>",
        "<cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" ",
        "xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>Mizan</dc:creator></cp:coreProperties>"
    ), xml_escape(title));
    let mut zip = ZipWriter::default();
    zip.add("[Content_Types].xml", content_types.as_bytes());
    zip.add("_rels/.rels", rels.as_bytes());
    zip.add("word/_rels/document.xml.rels", doc_rels.as_bytes());
    zip.add("word/document.xml", document_xml(body, rtl).as_bytes());
    zip.add("word/styles.xml", styles_xml(rtl).as_bytes());
    zip.add("word/footer1.xml", footer_xml(rtl).as_bytes());
    zip.add("docProps/core.xml", core.as_bytes());
    zip.finish()
}

// ------------------------------------------------- minimal ZIP (stored entries)

fn crc32(data: &[u8]) -> u32 {
    let mut table = [0u32; 256];
    for (i, slot) in table.iter_mut().enumerate() {
        let mut c = i as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
        *slot = c;
    }
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc = table[((crc ^ b as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc ^ 0xFFFF_FFFF
}

#[derive(Default)]
struct ZipWriter {
    out: Vec<u8>,
    central: Vec<u8>,
    count: u16,
}

impl ZipWriter {
    fn add(&mut self, name: &str, data: &[u8]) {
        let crc = crc32(data);
        let offset = self.out.len() as u32;
        let size = data.len() as u32;
        let name_b = name.as_bytes();
        // Local file header: version 2.0, UTF-8 names, stored, DOS date 1980-01-01.
        let mut h = Vec::with_capacity(30 + name_b.len());
        h.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        h.extend_from_slice(&20u16.to_le_bytes());
        h.extend_from_slice(&0x0800u16.to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        h.extend_from_slice(&0x0021u16.to_le_bytes());
        h.extend_from_slice(&crc.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        h.extend_from_slice(name_b);
        self.out.extend_from_slice(&h);
        self.out.extend_from_slice(data);

        let c = &mut self.central;
        c.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        c.extend_from_slice(&20u16.to_le_bytes());
        c.extend_from_slice(&20u16.to_le_bytes());
        c.extend_from_slice(&0x0800u16.to_le_bytes());
        c.extend_from_slice(&0u16.to_le_bytes());
        c.extend_from_slice(&0u16.to_le_bytes());
        c.extend_from_slice(&0x0021u16.to_le_bytes());
        c.extend_from_slice(&crc.to_le_bytes());
        c.extend_from_slice(&size.to_le_bytes());
        c.extend_from_slice(&size.to_le_bytes());
        c.extend_from_slice(&(name_b.len() as u16).to_le_bytes());
        c.extend_from_slice(&[0u8; 8]); // extra, comment, disk, internal attributes
        c.extend_from_slice(&0u32.to_le_bytes()); // external attributes
        c.extend_from_slice(&offset.to_le_bytes());
        c.extend_from_slice(name_b);
        self.count += 1;
    }

    fn finish(mut self) -> Vec<u8> {
        let start = self.out.len() as u32;
        let len = self.central.len() as u32;
        self.out.extend_from_slice(&self.central);
        self.out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        self.out.extend_from_slice(&[0u8; 4]);
        self.out.extend_from_slice(&self.count.to_le_bytes());
        self.out.extend_from_slice(&self.count.to_le_bytes());
        self.out.extend_from_slice(&len.to_le_bytes());
        self.out.extend_from_slice(&start.to_le_bytes());
        self.out.extend_from_slice(&0u16.to_le_bytes());
        self.out
    }
}

// ------------------------------------------------------------ session methods

/// A file name for an exported draft: its title, made safe, plus the extension.
pub fn export_name(title: &str, ext: &str) -> String {
    let base: String = title.chars().filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control()).take(80).collect();
    let base = base.trim().trim_end_matches('.');
    format!("{}.{ext}", if base.is_empty() { "draft" } else { base })
}

impl crate::Session {
    fn draft_row(&self, id: &str) -> Result<Map<String, Value>> {
        self.get("draft", id)?.filter(|d| d.get("deleted_at").is_none_or(Value::is_null)).ok_or(Error::NotFound)
    }

    /// The draft as a Word file: (file name, bytes).
    pub fn draft_docx(&self, id: &str) -> Result<(String, Vec<u8>)> {
        let d = self.draft_row(id)?;
        let body = parse(d.get("body").and_then(Value::as_str).unwrap_or(""))?;
        let title = d.get("title").and_then(Value::as_str).unwrap_or("");
        let rtl = d.get("lang").and_then(Value::as_str) != Some("fr");
        Ok((export_name(title, "docx"), to_docx(&body, title, rtl)))
    }

    /// Files an exported draft (PDF or Word) in its matter's documents, as a new version
    /// of the document it was filed in before, or as a new pleading document.
    pub fn file_draft(&mut self, id: &str, file_name: &str, bytes: &[u8]) -> Result<Map<String, Value>> {
        let d = self.draft_row(id)?;
        let matter_id = d.get("matter_id").and_then(Value::as_str).ok_or(Error::Validation { field: "matter_id".into(), code: "required" })?.to_string();
        let title = d.get("title").and_then(Value::as_str).unwrap_or("").to_string();
        let previous = d.get("document_id").and_then(Value::as_str)
            .and_then(|doc| self.get("document", doc).ok().flatten())
            .filter(|doc| doc.get("deleted_at").is_none_or(Value::is_null));
        let doc = match previous {
            Some(doc) => self.add_document_version(doc["id"].as_str().unwrap_or_default(), file_name, bytes, None)?,
            None => {
                let today = crate::calendar::date_from_day(crate::now_ms() / 86_400_000);
                let doc = self.add_document(&matter_id, &title, "pleading", Some(&today), file_name, bytes)?;
                let mut link = Map::new();
                link.insert("document_id".into(), doc["id"].clone());
                self.update("draft", id, &link)?;
                doc
            }
        };
        Ok(doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_matches_the_reference_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn bodies_are_checked() {
        assert!(parse(r#"{"v":1,"blocks":[{"k":"p","a":"justify","r":[{"t":"نص","b":true}]}]}"#).is_ok());
        assert!(parse(r#"{"v":1,"blocks":[{"k":"script","r":[]}]}"#).is_err());
        assert!(parse(r#"{"v":1,"blocks":[{"k":"p","r":[{"t":"x","onclick":"y"}]}]}"#).is_err());
        assert!(parse(r#"{"v":2,"blocks":[]}"#).is_err());
        assert!(parse("<p>html</p>").is_err());
    }

    #[test]
    fn export_names_are_safe() {
        assert_eq!(export_name("مقال: افتتاحي/2026", "pdf"), "مقال افتتاحي2026.pdf");
        assert_eq!(export_name("  ", "docx"), "draft.docx");
    }
}
