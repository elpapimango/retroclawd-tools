//! `docs/ai-usage.md` is what programs are written against: it lists exactly the codes the tools can give.

use rc_common::report::{CODES, SCHEMA};

#[test]
fn the_document_lists_the_codes_of_the_source() {
    let docs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs");
    let text = std::fs::read_to_string(format!("{docs}/ai-usage.md")).unwrap();
    let text = text.replace('\r', "");
    let mut table = String::from("| Code | Meaning |\n|---|---|\n");
    for c in CODES {
        table.push_str(&format!("| `{}` | {} |\n", c.id, c.meaning));
    }
    assert!(
        text.contains(&format!("\n\n{table}\n")),
        "docs/ai-usage.md needs this table:\n\n{table}"
    );
    assert!(text.contains(&format!("\"schema\": {SCHEMA},")));
    assert!(std::path::Path::new(&format!("{docs}/schema/rc-output-v{SCHEMA}.json")).exists());
}
