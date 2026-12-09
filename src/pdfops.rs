//! Les trois opérations, en Rust pur (lopdf), sans réseau ni service externe.
//! Aucun texte destiné à l'écran ici : les erreurs et les résultats sont des
//! valeurs, l'interface les traduit dans la langue choisie.

use lopdf::{Document, Object, ObjectId};
use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

/// Ce qui a empêché l'opération d'aboutir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fail {
    NotPdf(String),
    Encrypted(String),
    Unreadable(String, String),
    Structure,
    Write(String),
    TooFew,
    NoPages,
    WouldEraseAll,
}

impl fmt::Display for Fail {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fail::NotPdf(name) => write!(f, "{name}: not a PDF"),
            Fail::Encrypted(name) => write!(f, "{name}: password-protected"),
            Fail::Unreadable(name, error) => write!(f, "{name}: {error}"),
            Fail::Structure => write!(f, "unexpected PDF structure"),
            Fail::Write(error) => write!(f, "cannot write: {error}"),
            Fail::TooFew => write!(f, "at least two files are needed"),
            Fail::NoPages => write!(f, "no page requested"),
            Fail::WouldEraseAll => write!(f, "this would delete every page"),
        }
    }
}

/// Ce qui a été fait, en nombres : l'interface en fait une phrase.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Merged { files: usize, pages: usize },
    Extracted { kept: usize, total: u32 },
    ExtractedAll { total: u32 },
    Deleted { removed: usize, kept: usize, total: u32 },
}

#[derive(Debug, Clone)]
pub struct Outcome {
    pub path: PathBuf,
    pub done: Done,
    pub size: u64,
}

fn load(path: &Path) -> Result<Document, Fail> {
    let name = file_name(path);
    if !name.to_lowercase().ends_with(".pdf") {
        return Err(Fail::NotPdf(name));
    }
    let doc = Document::load(path).map_err(|e| Fail::Unreadable(name.clone(), e.to_string()))?;
    if doc.is_encrypted() {
        return Err(Fail::Encrypted(name));
    }
    Ok(doc)
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string())
}

pub fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "document".to_string())
}

/// « 1-3, 7, 9- » -> {1,2,3,7,9,10,...} borné à `total`.
pub fn parse_pages(spec: &str, total: u32) -> Result<BTreeSet<u32>, String> {
    let mut out = BTreeSet::new();
    let cleaned = spec.replace(';', ",").replace(' ', "");
    if cleaned.is_empty() {
        return Ok(out);
    }
    for token in cleaned.split(',').filter(|t| !t.is_empty()) {
        let (start, end) = match token.split_once('-') {
            None => {
                let n: u32 = token.parse().map_err(|_| token.to_string())?;
                (n, n)
            }
            Some((a, b)) => {
                let start = if a.is_empty() { 1 } else { a.parse().map_err(|_| token.to_string())? };
                let end = if b.is_empty() { total } else { b.parse().map_err(|_| token.to_string())? };
                (start, end)
            }
        };
        if start == 0 || start > end {
            return Err(token.to_string());
        }
        for n in start..=end.min(total) {
            out.insert(n);
        }
    }
    Ok(out)
}

fn rebuild_pages(doc: &mut Document, page_ids: &[ObjectId]) -> Result<(), Fail> {
    let root_id = doc
        .trailer
        .get(b"Root")
        .ok()
        .and_then(|o| o.as_reference().ok())
        .ok_or(Fail::Structure)?;

    let catalog = doc
        .get_dictionary(root_id)
        .map_err(|_| Fail::Structure)?
        .clone();

    let pages_id = match catalog.get(b"Pages").ok().cloned() {
        Some(Object::Reference(id)) => {
            let mut dict = doc.get_dictionary(id).map_err(|_| Fail::Structure)?.clone();
            dict.remove(b"Parent");
            dict.set("Kids", page_ids.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>());
            dict.set("Count", page_ids.len() as i64);
            doc.objects.insert(id, Object::Dictionary(dict));
            id
        }
        Some(Object::Dictionary(dict)) => {
            let mut dict = dict;
            dict.remove(b"Parent");
            dict.set("Kids", page_ids.iter().map(|id| Object::Reference(*id)).collect::<Vec<_>>());
            dict.set("Count", page_ids.len() as i64);
            let id = doc.add_object(Object::Dictionary(dict));
            let mut cat = catalog.clone();
            cat.set("Pages", id);
            doc.objects.insert(root_id, Object::Dictionary(cat));
            id
        }
        _ => return Err(Fail::Structure),
    };

    for id in page_ids {
        if let Ok(dict) = doc.get_dictionary_mut(*id) {
            dict.set("Parent", pages_id);
        }
    }
    Ok(())
}

fn finish(doc: &mut Document, out: &Path, done: Done) -> Result<Outcome, Fail> {
    doc.compress();
    doc.save(out).map_err(|e| Fail::Write(e.to_string()))?;
    let size = std::fs::metadata(out).map(|m| m.len()).unwrap_or(0);
    Ok(Outcome {
        path: out.to_path_buf(),
        done,
        size,
    })
}

pub fn merge(paths: &[PathBuf], out: &Path) -> Result<Outcome, Fail> {
    if paths.len() < 2 {
        return Err(Fail::TooFew);
    }

    let mut base: Option<Document> = None;
    let mut page_ids: Vec<ObjectId> = Vec::new();
    let mut max_id = 1u32;

    for path in paths {
        let mut doc = load(path)?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;
        page_ids.extend(doc.get_pages().values().copied());

        match base.as_mut() {
            None => base = Some(doc),
            Some(acc) => {
                for (id, object) in doc.objects {
                    acc.objects.insert(id, object);
                }
            }
        }
    }

    let mut doc = base.ok_or(Fail::TooFew)?;
    let count = page_ids.len();
    rebuild_pages(&mut doc, &page_ids)?;
    finish(
        &mut doc,
        out,
        Done::Merged {
            files: paths.len(),
            pages: count,
        },
    )
}

pub fn extract(input: &Path, spec: &str, out: &Path) -> Result<Outcome, Fail> {
    let mut doc = load(input)?;
    let total = doc.get_pages().len() as u32;
    let keep = parse_pages(spec, total).map_err(|_| Fail::NoPages)?;
    if keep.is_empty() {
        return Err(Fail::NoPages);
    }
    if keep.len() as u32 == total {
        return finish(&mut doc, out, Done::ExtractedAll { total });
    }
    let drop: Vec<u32> = (1..=total).filter(|n| !keep.contains(n)).collect();
    doc.delete_pages(&drop);
    finish(
        &mut doc,
        out,
        Done::Extracted {
            kept: keep.len(),
            total,
        },
    )
}

pub fn delete_pages(input: &Path, spec: &str, out: &Path) -> Result<Outcome, Fail> {
    let mut doc = load(input)?;
    let total = doc.get_pages().len() as u32;
    let doomed = parse_pages(spec, total).map_err(|_| Fail::NoPages)?;
    if doomed.is_empty() {
        return Err(Fail::NoPages);
    }
    if doomed.len() as u32 >= total {
        return Err(Fail::WouldEraseAll);
    }
    let list: Vec<u32> = doomed.into_iter().collect();
    doc.delete_pages(&list);
    finish(
        &mut doc,
        out,
        Done::Deleted {
            removed: list.len(),
            kept: total as usize - list.len(),
            total,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_simple() {
        let set = parse_pages("1-3, 7", 10).unwrap();
        assert_eq!(set.into_iter().collect::<Vec<_>>(), vec![1, 2, 3, 7]);
    }

    #[test]
    fn pages_ouvertes() {
        let set = parse_pages("8-", 10).unwrap();
        assert_eq!(set.into_iter().collect::<Vec<_>>(), vec![8, 9, 10]);
        let set = parse_pages("-2", 10).unwrap();
        assert_eq!(set.into_iter().collect::<Vec<_>>(), vec![1, 2]);
    }

    #[test]
    fn pages_bornees() {
        let set = parse_pages("1-99", 3).unwrap();
        assert_eq!(set.len(), 3);
    }

    #[test]
    fn pages_invalides() {
        assert!(parse_pages("abc", 5).is_err());
        assert!(parse_pages("0-2", 5).is_err());
        assert!(parse_pages("5-2", 5).is_err());
    }
}
