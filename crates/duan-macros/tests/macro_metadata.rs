#[test]
fn macros_generate_catalog_metadata() {
    let tests = trybuild::TestCases::new();
    tests.pass("tests/ui/catalog_metadata.rs");
    tests.compile_fail("tests/ui/invalid_id.rs");
}
