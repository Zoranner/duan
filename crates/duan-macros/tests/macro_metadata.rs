#[test]
fn macros_generate_catalog_metadata() {
    let tests = trybuild::TestCases::new();
    tests.pass("tests/ui/catalog_metadata.rs");
}
