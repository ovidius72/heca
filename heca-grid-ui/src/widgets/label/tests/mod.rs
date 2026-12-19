use super::*;

mod optional;
mod padding;

#[test]
fn a_text_leaf_reports_its_current_words_even_when_empty() {
    let label = Label::new("");
    assert_eq!(label.text_summary().as_deref(), Some(""));
    assert!(label.set_text("Updated".into()));
    assert_eq!(label.text_summary().as_deref(), Some("Updated"));
    assert_eq!(
        crate::widgets::Badge::new("Ready")
            .text_summary()
            .as_deref(),
        Some("Ready")
    );
}
