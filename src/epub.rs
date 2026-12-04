//! EPUB container, package, spine, and table-of-contents parsing.
//!
//! HTML rendering is a later seam; this module keeps each spine chapter's raw
//! XHTML and exposes metadata, reading order, and TOC-to-chapter mapping.

use std::fmt;
use std::path::{Component, Path, PathBuf};

use epub::doc::{DocError, EpubDoc, NavPoint};

/// Book-level metadata shown by the library and the reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpubMetadata {
    pub title: String,
    pub authors: Vec<String>,
    pub language: Option<String>,
    pub identifier: Option<String>,
}

/// One spine entry in reading order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpubChapter {
    /// Position in the spine.
    pub index: usize,
    /// Manifest id of the chapter resource.
    pub id: String,
    /// Archive path of the chapter resource.
    pub href: String,
    pub media_type: String,
    /// EPUB `linear="no"` items are auxiliary, but stay in spine order.
    pub linear: bool,
    /// Title from the TOC entry that points at this chapter, if any.
    pub title: Option<String>,
    /// Raw chapter XHTML. The renderer owns block extraction.
    pub content: String,
}

/// One table-of-contents entry. TOC trees stay nested.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TocEntry {
    pub title: String,
    /// Archive path of the target resource, without a fragment.
    pub href: Option<String>,
    /// Spine index this entry points at, when the target is in the spine.
    pub chapter: Option<usize>,
    pub children: Vec<TocEntry>,
}

/// A parsed EPUB in spine order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EpubDocument {
    pub metadata: EpubMetadata,
    pub chapters: Vec<EpubChapter>,
    pub toc: Vec<TocEntry>,
}

#[derive(Debug)]
pub enum EpubError {
    Open(DocError),
    MissingResource { id: String },
    Navigation(roxmltree::Error),
}

impl fmt::Display for EpubError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open(error) => write!(formatter, "Cannot read EPUB: {error}"),
            Self::MissingResource { id } => {
                write!(formatter, "Cannot read EPUB resource: {id}")
            }
            Self::Navigation(error) => write!(formatter, "Cannot read EPUB navigation: {error}"),
        }
    }
}

impl std::error::Error for EpubError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Open(error) => Some(error),
            Self::MissingResource { .. } => None,
            Self::Navigation(error) => Some(error),
        }
    }
}

impl From<DocError> for EpubError {
    fn from(source: DocError) -> Self {
        Self::Open(source)
    }
}

impl From<roxmltree::Error> for EpubError {
    fn from(source: roxmltree::Error) -> Self {
        Self::Navigation(source)
    }
}

impl EpubDocument {
    pub fn open(path: &Path) -> Result<Self, EpubError> {
        let mut doc = EpubDoc::new(path)?;

        let metadata = EpubMetadata {
            title: metadata_values(&doc, "title")
                .into_iter()
                .next()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or_else(|| {
                    path.file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or("Untitled")
                        .to_owned()
                }),
            authors: metadata_values(&doc, "creator"),
            language: metadata_values(&doc, "language").into_iter().next(),
            identifier: doc.unique_identifier.clone(),
        };

        let spine = doc
            .spine
            .iter()
            .map(|item| (item.idref.clone(), item.linear))
            .collect::<Vec<_>>();
        let mut chapters = Vec::with_capacity(spine.len());
        for (index, (id, linear)) in spine.into_iter().enumerate() {
            let Some(resource) = doc.resources.get(&id) else {
                return Err(EpubError::MissingResource { id });
            };
            let href = normalize_archive_path(Path::new(""), &resource.path.to_string_lossy())
                .unwrap_or_else(|| resource.path.to_string_lossy().replace('\\', "/"));
            let media_type = resource.mime.clone();
            let (content, _) = doc
                .get_resource_str(&id)
                .ok_or_else(|| EpubError::MissingResource { id: id.clone() })?;
            chapters.push(EpubChapter {
                index,
                id,
                href,
                media_type,
                linear,
                title: None,
                content,
            });
        }

        let mut toc = if let Some(nav_id) = doc.get_nav_id() {
            read_nav_toc(&mut doc, &nav_id)?
        } else {
            navpoints_to_entries(&doc.toc)
        };
        resolve_toc(&mut toc, &mut chapters);

        Ok(Self {
            metadata,
            chapters,
            toc,
        })
    }
}

fn metadata_values(
    doc: &EpubDoc<std::io::BufReader<std::fs::File>>,
    property: &str,
) -> Vec<String> {
    doc.metadata
        .iter()
        .filter(|item| item.property == property)
        .map(|item| item.value.clone())
        .collect()
}

fn navpoints_to_entries(points: &[NavPoint]) -> Vec<TocEntry> {
    points
        .iter()
        .map(|point| TocEntry {
            title: collapse_whitespace(&point.label),
            href: normalize_archive_path(Path::new(""), &point.content.to_string_lossy()),
            chapter: None,
            children: navpoints_to_entries(&point.children),
        })
        .collect()
}

fn read_nav_toc(
    doc: &mut EpubDoc<std::io::BufReader<std::fs::File>>,
    nav_id: &str,
) -> Result<Vec<TocEntry>, EpubError> {
    let Some(resource) = doc.resources.get(nav_id) else {
        return Err(EpubError::MissingResource {
            id: nav_id.to_owned(),
        });
    };
    let nav_path = resource.path.clone();
    let (content, _) = doc
        .get_resource_str(nav_id)
        .ok_or_else(|| EpubError::MissingResource {
            id: nav_id.to_owned(),
        })?;

    let document = roxmltree::Document::parse(&content)?;
    let nav = document
        .descendants()
        .find(|node| node.is_element() && node.tag_name().name() == "nav" && is_toc_nav(*node))
        .or_else(|| {
            document
                .descendants()
                .find(|node| node.is_element() && node.tag_name().name() == "nav")
        });
    let Some(nav) = nav else {
        return Ok(Vec::new());
    };
    let Some(list) = direct_child(nav, "ol") else {
        return Ok(Vec::new());
    };

    let base = nav_path.parent().unwrap_or(Path::new(""));
    Ok(parse_nav_list(list, base))
}

fn is_toc_nav(node: roxmltree::Node<'_, '_>) -> bool {
    node.attributes().any(|attribute| {
        attribute.name() == "type"
            && attribute
                .value()
                .split_ascii_whitespace()
                .any(|value| value == "toc")
    })
}

fn parse_nav_list(list: roxmltree::Node<'_, '_>, base: &Path) -> Vec<TocEntry> {
    let mut entries = Vec::new();

    for item in list
        .children()
        .filter(|node| node.is_element() && node.tag_name().name() == "li")
    {
        let link = direct_child(item, "a");
        let label = link
            .or_else(|| direct_child(item, "span"))
            .map(text_content)
            .unwrap_or_default();
        let href = link
            .and_then(|link| link.attribute("href"))
            .and_then(|href| normalize_archive_path(base, href));
        let children = direct_child(item, "ol")
            .map(|nested| parse_nav_list(nested, base))
            .unwrap_or_default();

        if label.is_empty() && href.is_none() && children.is_empty() {
            continue;
        }
        entries.push(TocEntry {
            title: label,
            href,
            chapter: None,
            children,
        });
    }

    entries
}

fn direct_child<'a, 'input>(
    node: roxmltree::Node<'a, 'input>,
    name: &str,
) -> Option<roxmltree::Node<'a, 'input>> {
    node.children()
        .find(|child| child.is_element() && child.tag_name().name() == name)
}

fn text_content(node: roxmltree::Node<'_, '_>) -> String {
    let text = node
        .descendants()
        .filter(|child| child.is_text())
        .filter_map(|child| child.text())
        .collect::<String>();
    collapse_whitespace(&text)
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn resolve_toc(entries: &mut [TocEntry], chapters: &mut [EpubChapter]) {
    for entry in entries {
        if let Some(href) = &entry.href {
            entry.chapter = chapters.iter().position(|chapter| chapter.href == *href);
            if let Some(index) = entry.chapter
                && chapters[index].title.is_none()
            {
                chapters[index].title = Some(entry.title.clone());
            }
        }
        resolve_toc(&mut entry.children, chapters);
    }
}

/// Normalises an archive-relative path and drops a URL fragment.
fn normalize_archive_path(base: &Path, href: &str) -> Option<String> {
    let href = href.split('#').next().unwrap_or_default().trim();
    if href.is_empty() {
        return None;
    }

    let path = if Path::new(href).is_absolute() {
        PathBuf::from(href)
    } else {
        base.join(href)
    };
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                normalized.pop();
            }
            Component::CurDir | Component::RootDir | Component::Prefix(_) => {}
            Component::Normal(part) => normalized.push(part),
        }
    }

    Some(normalized.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/epub")
            .join(name)
    }

    #[test]
    fn a_single_chapter_book_keeps_metadata_and_spine_order() {
        let document = EpubDocument::open(&fixture("single.epub")).expect("single epub");

        assert_eq!(
            document.metadata,
            EpubMetadata {
                title: "Single Chapter Book".to_owned(),
                authors: vec!["Ada Lovelace".to_owned()],
                language: Some("en".to_owned()),
                identifier: Some("urn:uuid:single-chapter".to_owned()),
            }
        );
        assert_eq!(document.chapters.len(), 1);
        assert_eq!(document.chapters[0].index, 0);
        assert_eq!(document.chapters[0].href, "OEBPS/chapter1.xhtml");
        assert_eq!(document.chapters[0].title.as_deref(), Some("Chapter One"));
        assert!(
            document.chapters[0]
                .content
                .contains("Hello from a single chapter.")
        );
    }

    #[test]
    fn a_multi_chapter_book_maps_nested_toc_entries_to_spine_chapters() {
        let document = EpubDocument::open(&fixture("multi.epub")).expect("multi epub");

        assert_eq!(document.metadata.title, "Multi Chapter Book");
        assert_eq!(document.metadata.authors, ["Grace Hopper", "Alan Turing"]);
        assert_eq!(document.chapters.len(), 3);
        assert_eq!(
            document
                .chapters
                .iter()
                .map(|chapter| chapter.href.as_str())
                .collect::<Vec<_>>(),
            [
                "OEBPS/chapter1.xhtml",
                "OEBPS/chapter2.xhtml",
                "OEBPS/chapter3.xhtml"
            ]
        );

        assert_eq!(document.toc.len(), 2);
        assert_eq!(document.toc[0].title, "Chapter One");
        assert_eq!(document.toc[0].chapter, Some(0));
        assert_eq!(document.toc[1].title, "Chapter Two");
        assert_eq!(document.toc[1].chapter, Some(1));
        assert_eq!(document.toc[1].children.len(), 1);
        assert_eq!(document.toc[1].children[0].title, "Chapter Three");
        assert_eq!(document.toc[1].children[0].chapter, Some(2));
        assert_eq!(document.chapters[2].title.as_deref(), Some("Chapter Three"));
    }

    #[test]
    fn a_missing_epub_is_a_typed_open_error() {
        let error = EpubDocument::open(&fixture("missing.epub")).unwrap_err();

        assert!(matches!(error, EpubError::Open(_)));
    }

    #[test]
    fn archive_paths_drop_fragments_and_parent_segments() {
        assert_eq!(
            normalize_archive_path(Path::new("OEBPS/Text"), "../Text/chapter.xhtml#part"),
            Some("OEBPS/Text/chapter.xhtml".to_owned())
        );
        assert_eq!(normalize_archive_path(Path::new("OEBPS"), "#top"), None);
    }
}
