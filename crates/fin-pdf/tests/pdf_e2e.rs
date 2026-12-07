//! Bout en bout sur un vrai PDF (synthétique). Nécessite PDFium :
//! `PDFIUM_DIR=/chemin/vers/lib cargo test -p fin-pdf`. Sans PDFium, le test est sauté.

use std::path::{Path, PathBuf};

use fin_pdf::{extract_lines, parse_statement, shape::shape, PdfEngine, StatementKind};

fn engine() -> Option<PdfEngine> {
    let dir = std::env::var_os("PDFIUM_DIR").map(PathBuf::from)?;
    PdfEngine::load(Some(&dir)).ok()
}

#[test]
fn synthetic_rbc_account_pdf() {
    let Some(engine) = engine() else {
        eprintln!("PDFIUM_DIR absent : test sauté");
        return;
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rbc-compte-fr-synthetique.pdf");
    let pages = extract_lines(&engine, &path).unwrap();
    let st = parse_statement(&pages).unwrap_or_else(|e| panic!("{e}\n{}", shape(&pages)));
    assert_eq!(st.kind, StatementKind::Account);
    assert_eq!(st.transactions.len(), 4, "{:#?}\n{}", st.transactions, shape(&pages));
    assert_eq!(st.check.ok, Some(true), "{:?}\n{}", st.check, shape(&pages));
}
