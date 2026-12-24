//! Le contrat publié doit suivre le code.

#![allow(clippy::unwrap_used)]

#[test]
fn the_published_contract_is_up_to_date() {
    let published = include_str!("../../../api/openapi.json");
    let published: serde_json::Value = serde_json::from_str(published).unwrap();
    let current = serde_json::to_value(relay_agent::http::openapi()).unwrap();
    assert!(
        published == current,
        "api/openapi.json est périmé : relay-agent openapi > api/openapi.json"
    );
}

#[test]
fn operations_have_unique_names_and_queries_are_declared_as_such() {
    let document = serde_json::to_value(relay_agent::http::openapi()).unwrap();
    let mut names = std::collections::HashSet::new();
    for (path, item) in document["paths"].as_object().unwrap() {
        for operation in item.as_object().unwrap().values() {
            let name = operation["operationId"].as_str().unwrap();
            assert!(names.insert(name.to_owned()), "{name} est en double");
            for parameter in operation["parameters"].as_array().into_iter().flatten() {
                let in_path =
                    path.contains(&format!("{{{}}}", parameter["name"].as_str().unwrap()));
                assert_eq!(parameter["in"] == "path", in_path, "{path} : {parameter}");
            }
        }
    }
}
