use super::*;

/// Each kind of file has its own title, and the example in the field is a path of its kind.
#[test]
fn each_kind_of_file_has_its_own_title_and_an_example_of_its_kind() {
    assert_eq!(title(Find::Program), "Write where the program is");
    assert_eq!(title(Find::Folder), "Write where the folder is");
    assert_eq!(title(Find::Script), "Write where the script is");
    assert!(example(Find::Folder).contains("Stories"));
    assert!(example(Find::Script).contains("script"));
}
