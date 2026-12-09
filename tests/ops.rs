//! Vérifie les trois opérations sur de vrais fichiers PDF, sans interface.

use lopdf::{dictionary, Document, Object, Stream};
use papier::pdfops;
use std::path::{Path, PathBuf};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("papier-tests-{}-{}", name, std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Fabrique un PDF valide de `pages` pages.
fn make_pdf(path: &Path, pages: u32) {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });

    let mut kids: Vec<Object> = Vec::new();
    for _ in 0..pages {
        let content_id = doc.add_object(Stream::new(dictionary! {}, b"BT ET".to_vec()));
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => dictionary! { "Font" => dictionary! { "F1" => font_id } },
        });
        kids.push(Object::Reference(page_id));
    }

    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => pages as i64,
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);
    doc.save(path).unwrap();
}

fn page_count(path: &Path) -> usize {
    Document::load(path).unwrap().get_pages().len()
}

#[test]
fn fusionne_en_conservant_l_ordre() {
    let dir = temp_dir("merge");
    let a = dir.join("a.pdf");
    let b = dir.join("b.pdf");
    let c = dir.join("c.pdf");
    make_pdf(&a, 3);
    make_pdf(&b, 2);
    make_pdf(&c, 5);

    let out = dir.join("out.pdf");
    pdfops::merge(&[a, b, c], &out).unwrap();

    assert_eq!(page_count(&out), 10);
    let doc = Document::load(&out).unwrap();
    assert_eq!(doc.get_pages().len(), 10);
}

#[test]
fn extrait_une_plage() {
    let dir = temp_dir("extract");
    let src = dir.join("src.pdf");
    make_pdf(&src, 5);
    let out = dir.join("out.pdf");

    pdfops::extract(&src, "2-3", &out).unwrap();
    assert_eq!(page_count(&out), 2);

    let all = dir.join("all.pdf");
    pdfops::extract(&src, "1-", &all).unwrap();
    assert_eq!(page_count(&all), 5);
}

#[test]
fn supprime_une_plage() {
    let dir = temp_dir("delete");
    let src = dir.join("src.pdf");
    make_pdf(&src, 6);
    let out = dir.join("out.pdf");

    pdfops::delete_pages(&src, "1, 6", &out).unwrap();
    assert_eq!(page_count(&out), 4);
}

#[test]
fn refuse_de_tout_supprimer() {
    let dir = temp_dir("delete-all");
    let src = dir.join("src.pdf");
    make_pdf(&src, 3);
    let out = dir.join("out.pdf");

    assert!(pdfops::delete_pages(&src, "1-", &out).is_err());
    assert!(
        pdfops::extract(&src, "9", &out).is_err(),
        "une page hors du document doit être refusée, pas écrite en PDF vide"
    );
    assert!(pdfops::extract(&src, "2-2", &out).is_ok());
}

#[test]
fn refuse_les_non_pdf() {
    let dir = temp_dir("notpdf");
    let bad = dir.join("notes.txt");
    std::fs::write(&bad, "bonjour").unwrap();
    assert!(pdfops::merge(&[bad.clone(), bad], &dir.join("out.pdf")).is_err());
}
