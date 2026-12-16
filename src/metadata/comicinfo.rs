//! ComicInfo.xml (the Anansi/ComicRack schema): read from archives and write back for meta-tagging.

use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ComicInfo {
    pub fields: BTreeMap<String, String>,
}

/// Fields written in this order (the schema is order-sensitive for some readers).
const ORDER: [&str; 40] = [
    "Title",
    "Series",
    "Number",
    "Count",
    "Volume",
    "AlternateSeries",
    "AlternateNumber",
    "StoryArc",
    "StoryArcNumber",
    "SeriesGroup",
    "Summary",
    "Notes",
    "Year",
    "Month",
    "Day",
    "Writer",
    "Penciller",
    "Inker",
    "Colorist",
    "Letterer",
    "CoverArtist",
    "Editor",
    "Publisher",
    "Imprint",
    "Genre",
    "Tags",
    "Web",
    "PageCount",
    "LanguageISO",
    "Format",
    "BlackAndWhite",
    "Manga",
    "Characters",
    "Teams",
    "Locations",
    "ScanInformation",
    "AgeRating",
    "GTIN",
    "CommunityRating",
    "Review",
];

impl ComicInfo {
    pub fn parse(xml: &str) -> Result<ComicInfo, String> {
        let xml = xml.trim_start_matches('\u{feff}');
        let doc = roxmltree::Document::parse(xml)
            .map_err(|e| format!("ComicInfo.xml isn't valid XML: {e}"))?;
        let root = doc.root_element();
        if !root.has_tag_name("ComicInfo") {
            return Err("Not a ComicInfo document".into());
        }
        let mut fields = BTreeMap::new();
        for n in root.children().filter(|n| n.is_element()) {
            let name = n.tag_name().name();
            if name == "Pages" {
                continue;
            }
            let v = n.text().unwrap_or("").trim().to_string();
            if !v.is_empty() {
                fields.insert(name.to_string(), v);
            }
        }
        Ok(ComicInfo { fields })
    }

    pub fn get(&self, k: &str) -> &str {
        self.fields.get(k).map(|s| s.as_str()).unwrap_or("")
    }

    pub fn set(&mut self, k: &str, v: impl Into<String>) {
        let v = v.into();
        if v.trim().is_empty() {
            self.fields.remove(k);
        } else {
            self.fields.insert(k.to_string(), v.trim().to_string());
        }
    }

    pub fn year(&self) -> Option<i64> {
        self.get("Year").parse().ok().filter(|y| *y > 1800)
    }

    pub fn release_date(&self) -> String {
        match self.year() {
            Some(y) => {
                let m: u32 = self.get("Month").parse().unwrap_or(1).clamp(1, 12);
                let d: u32 = self.get("Day").parse().unwrap_or(1).clamp(1, 31);
                format!("{y:04}-{m:02}-{d:02}")
            }
            None => String::new(),
        }
    }

    /// Writers plus every artist role, joined.
    pub fn artists(&self) -> String {
        let mut v: Vec<String> = Vec::new();
        for k in ["Penciller", "Inker", "Colorist", "Letterer", "CoverArtist"] {
            for name in crate::models::split_list(self.get(k)) {
                if !v.contains(&name) {
                    v.push(name);
                }
            }
        }
        crate::models::join_list(&v)
    }

    pub fn to_xml(&self) -> String {
        let mut s = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<ComicInfo xmlns:xsd=\"http://www.w3.org/2001/XMLSchema\" xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\">\n");
        let mut written = std::collections::HashSet::new();
        for k in ORDER.iter() {
            if let Some(v) = self.fields.get(*k) {
                s.push_str(&format!("  <{k}>{}</{k}>\n", xml_escape(v)));
                written.insert(k.to_string());
            }
        }
        for (k, v) in &self.fields {
            if !written.contains(k) && k.chars().all(|c| c.is_ascii_alphanumeric()) {
                s.push_str(&format!("  <{k}>{}</{k}>\n", xml_escape(v)));
            }
        }
        s.push_str("</ComicInfo>\n");
        s
    }
}

pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_write() {
        let xml = "\u{feff}<?xml version=\"1.0\"?><ComicInfo><Series>Star &amp; Moon</Series><Number>3</Number><Year>2021</Year><Month>4</Month><Penciller>A, B</Penciller><Inker>B</Inker><Pages><Page Image=\"0\"/></Pages></ComicInfo>";
        let ci = ComicInfo::parse(xml).unwrap();
        assert_eq!(ci.get("Series"), "Star & Moon");
        assert_eq!(ci.release_date(), "2021-04-01");
        assert_eq!(ci.artists(), "A, B");
        let out = ci.to_xml();
        assert!(out.contains("<Series>Star &amp; Moon</Series>"));
        assert_eq!(ComicInfo::parse(&out).unwrap(), ci);
    }

    #[test]
    fn rejects_other_xml() {
        assert!(ComicInfo::parse("<foo/>").is_err());
    }
}
