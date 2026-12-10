use helm_forge::helm_backend::HelmBackend;
use iac_forge::backend::{Backend, GeneratedArtifact};
use iac_forge::testing::noop::{self, KEPT_API, NOOP_CANONICAL};
use iac_forge::testing::test_provider;
use iac_forge::IacResource;
use serde_json::Value;

const NOOP_KEY: &str = "legacy-mode";

fn render(resource: &IacResource) -> Vec<GeneratedArtifact> {
    HelmBackend::default()
        .generate_resource(resource, &test_provider("acme"))
        .expect("helm backend renders the fixture")
}

fn artifact<'a>(artifacts: &'a [GeneratedArtifact], suffix: &str) -> &'a str {
    &artifacts
        .iter()
        .find(|a| a.path.ends_with(suffix))
        .unwrap_or_else(|| panic!("no artifact ending in {suffix}"))
        .content
}

fn values(artifacts: &[GeneratedArtifact]) -> serde_norway::Value {
    serde_norway::from_str(artifact(artifacts, "/values.yaml")).expect("values.yaml parses")
}

fn schema(artifacts: &[GeneratedArtifact], section: &str) -> Value {
    let root: Value =
        serde_json::from_str(artifact(artifacts, "/values.schema.json")).expect("schema parses");
    root["properties"][section].clone()
}

fn rendered_onward(artifacts: &[GeneratedArtifact]) -> Vec<&GeneratedArtifact> {
    artifacts
        .iter()
        .filter(|a| !a.path.ends_with("/values.yaml") && !a.path.ends_with("/values.schema.json"))
        .collect()
}

fn mentions_noop(a: &GeneratedArtifact) -> bool {
    a.content.contains(NOOP_CANONICAL) || a.content.contains(NOOP_KEY)
}

#[test]
fn noop_marker_value_is_kept_in_values_yaml() {
    let artifacts = render(&noop::carried_resource());
    let values = values(&artifacts);
    assert!(values["config"].get(NOOP_CANONICAL).is_some());
    assert!(values["config"].get(KEPT_API).is_some());
}

#[test]
fn noop_marker_schema_marks_the_value_deprecated_with_the_note() {
    let artifacts = render(&noop::carried_resource());
    let config = schema(&artifacts, "config");
    let field = &config["properties"][NOOP_CANONICAL];
    assert_eq!(field["deprecated"], Value::Bool(true));
    assert_eq!(field["description"], Value::String(noop::message()));
    assert!(noop::message().contains(noop::NOTE));
    let required = config["required"].as_array().cloned().unwrap_or_default();
    assert!(!required.contains(&Value::String(NOOP_CANONICAL.into())));
    assert!(required.contains(&Value::String(KEPT_API.into())));
    assert!(config["properties"][KEPT_API].get("deprecated").is_none());
}

#[test]
fn noop_marker_value_is_never_rendered_into_templates() {
    let artifacts = render(&noop::carried_resource());
    let configmap = artifact(&artifacts, "/templates/configmap.yaml");
    assert!(configmap.contains(&format!(".Values.config.{KEPT_API}")));
    for a in rendered_onward(&artifacts) {
        assert!(!mentions_noop(a), "{} renders the no-op value", a.path);
    }
}

#[test]
fn noop_marker_sensitive_value_is_kept_but_not_rendered_into_the_secret() {
    let mut resource = noop::carried_resource();
    let attr = resource
        .attributes
        .iter_mut()
        .find(|a| a.canonical_name == NOOP_CANONICAL)
        .expect("fixture carries the no-op attribute");
    attr.sensitive = true;
    let artifacts = render(&resource);
    assert!(values(&artifacts)["secrets"].get(NOOP_CANONICAL).is_some());
    assert_eq!(
        schema(&artifacts, "secrets")["properties"][NOOP_CANONICAL]["deprecated"],
        Value::Bool(true)
    );
    assert!(!artifacts.iter().any(|a| a.path.ends_with("/templates/secret.yaml")));
    for a in rendered_onward(&artifacts) {
        assert!(!mentions_noop(a), "{} renders the no-op value", a.path);
    }
}

#[test]
fn noop_marker_absent_on_the_old_resource_renders_as_before() {
    let resource = noop::old_resource();
    assert!(resource.attributes.iter().all(|a| a.noop.is_none()));
    let artifacts = render(&resource);
    let configmap = artifact(&artifacts, "/templates/configmap.yaml");
    assert!(configmap.contains(&format!("{NOOP_KEY}: {{{{ .Values.config.{NOOP_CANONICAL} | quote }}}}")));
    let field = &schema(&artifacts, "config")["properties"][NOOP_CANONICAL];
    assert!(field.get("deprecated").is_none());
    assert_ne!(field["description"], Value::String(noop::message()));
    assert!(values(&artifacts)["config"].get(NOOP_CANONICAL).is_some());
}
