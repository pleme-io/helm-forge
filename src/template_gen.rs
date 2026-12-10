use iac_forge::{IacAttribute, IacResource, IacType, to_kebab_case};

use crate::traits::{AttributeFilter, DefaultAttributeFilter};

/// Check whether an `IacType` is a collection (List, Set, or Map) that should
/// be rendered via `toJson | quote` rather than plain `quote`.
fn is_collection_type(iac_type: &IacType) -> bool {
    matches!(iac_type, IacType::List(_) | IacType::Set(_) | IacType::Map(_) | IacType::Object { .. })
}

fn sent(attrs: Vec<&IacAttribute>) -> Vec<&IacAttribute> {
    attrs.into_iter().filter(|a| a.is_sent()).collect()
}

/// Generate `_helpers.tpl` that delegates to pleme-lib.
#[must_use]
pub fn generate_helpers_tpl(resource: &IacResource) -> String {
    let n = to_kebab_case(&resource.name);
    let mut s = String::new();

    s.push_str("{{/*\n");
    s.push_str(&format!("Helpers for {n} — delegates to pleme-lib.\n"));
    s.push_str("*/}}\n\n");

    for (helper, lib_helper) in [
        ("name", "pleme-lib.name"),
        ("fullname", "pleme-lib.fullname"),
        ("labels", "pleme-lib.labels"),
        ("selectorLabels", "pleme-lib.selectorLabels"),
    ] {
        s.push_str(&format!("{{{{- define \"{n}.{helper}\" -}}}}\n"));
        s.push_str(&format!("{{{{- include \"{lib_helper}\" . -}}}}\n"));
        s.push_str("{{- end -}}\n\n");
    }

    s.trim_end().to_string() + "\n"
}

/// Generate a single-line template that delegates to a pleme-lib named template.
fn pleme_lib_delegate(template_name: &str) -> String {
    format!("{{{{- include \"pleme-lib.{template_name}\" . }}}}\n")
}

/// Generate `deployment.yaml` delegating to pleme-lib.
#[must_use]
pub fn generate_deployment_template() -> String {
    pleme_lib_delegate("deployment")
}

/// Generate `service.yaml` delegating to pleme-lib.
#[must_use]
pub fn generate_service_template() -> String {
    pleme_lib_delegate("service")
}

/// Generate `serviceaccount.yaml` delegating to pleme-lib.
#[must_use]
pub fn generate_serviceaccount_template() -> String {
    pleme_lib_delegate("serviceaccount")
}

/// Generate `servicemonitor.yaml` delegating to pleme-lib.
#[must_use]
pub fn generate_servicemonitor_template() -> String {
    pleme_lib_delegate("servicemonitor")
}

/// Generate `networkpolicy.yaml` delegating to pleme-lib.
#[must_use]
pub fn generate_networkpolicy_template() -> String {
    pleme_lib_delegate("networkpolicy")
}

/// Generate `pdb.yaml` delegating to pleme-lib.
#[must_use]
pub fn generate_pdb_template() -> String {
    pleme_lib_delegate("pdb")
}

/// Generate `hpa.yaml` delegating to pleme-lib.
#[must_use]
pub fn generate_hpa_template() -> String {
    pleme_lib_delegate("hpa")
}

/// Generate `podmonitor.yaml` delegating to pleme-lib.
#[must_use]
pub fn generate_podmonitor_template() -> String {
    pleme_lib_delegate("podmonitor")
}

/// Generate `prometheusrule.yaml` for alerting rules.
///
/// Produces a `PrometheusRule` resource gated on `.Values.monitoring.alerting.enabled`.
#[must_use]
pub fn generate_prometheusrule_template(resource: &IacResource) -> String {
    let n = to_kebab_case(&resource.name);
    let mut lines = Vec::new();

    lines.push("{{- if .Values.monitoring.alerting.enabled }}".into());
    lines.push("apiVersion: monitoring.coreos.com/v1".into());
    lines.push("kind: PrometheusRule".into());
    lines.push("metadata:".into());
    lines.push(format!(
        "  name: {{{{ include \"{n}.fullname\" . }}}}"
    ));
    lines.push("  labels:".into());
    lines.push(format!(
        "    {{{{- include \"{n}.labels\" . | nindent 4 }}}}"
    ));
    lines.push("spec:".into());
    lines.push("  groups:".into());
    lines.push(format!(
        "    - name: {{{{ include \"{n}.fullname\" . }}}}.availability"
    ));
    lines.push("      interval: 30s".into());
    lines.push("      rules:".into());
    lines.push(format!(
        "        - alert: {{{{ include \"{n}.fullname\" . | title | replace \"-\" \"\" }}}}Down"
    ));
    lines.push(format!(
        "          expr: up{{{{job=\"{{{{ include \"{n}.fullname\" . }}}}\"}}}} == 0"
    ));
    lines.push("          for: 2m".into());
    lines.push("          labels:".into());
    lines.push("            severity: critical".into());
    lines.push("          annotations:".into());
    lines.push(format!(
        "            summary: \"{{{{ include \"{n}.fullname\" . }}}} is down\""
    ));
    lines.push(format!(
        "            description: \"{{{{ include \"{n}.fullname\" . }}}} has been down for more than 2 minutes.\""
    ));
    lines.push("{{- end }}".into());
    lines.push(String::new());

    lines.join("\n")
}

/// Generate `configmap.yaml` for non-sensitive resource attributes.
#[must_use]
pub fn generate_configmap_template(resource: &IacResource) -> String {
    let filter = DefaultAttributeFilter;
    let config_attrs = sent(filter.config_attributes(resource));

    if config_attrs.is_empty() {
        return String::new();
    }

    let n = to_kebab_case(&resource.name);
    let mut lines = Vec::new();

    lines.push("{{- if .Values.config }}".into());
    lines.push("apiVersion: v1".into());
    lines.push("kind: ConfigMap".into());
    lines.push("metadata:".into());
    lines.push(format!("  name: {{{{ include \"{n}.fullname\" . }}}}"));
    lines.push("  labels:".into());
    lines.push(format!(
        "    {{{{- include \"{n}.labels\" . | nindent 4 }}}}"
    ));
    lines.push("data:".into());

    for attr in &config_attrs {
        let key = attr.canonical_name.replace('_', "-");
        if is_collection_type(&attr.iac_type) {
            lines.push(format!(
                "  {key}: {{{{ .Values.config.{} | toJson | quote }}}}",
                attr.canonical_name
            ));
        } else {
            lines.push(format!(
                "  {key}: {{{{ .Values.config.{} | quote }}}}",
                attr.canonical_name
            ));
        }
    }

    lines.push("{{- end }}".into());
    lines.push(String::new());

    lines.join("\n")
}

/// Generate `secret.yaml` for sensitive resource attributes.
#[must_use]
pub fn generate_secret_template(resource: &IacResource) -> String {
    let filter = DefaultAttributeFilter;
    let secret_attrs = sent(filter.secret_attributes(resource));

    if secret_attrs.is_empty() {
        return String::new();
    }

    let n = to_kebab_case(&resource.name);
    let mut lines = Vec::new();

    lines.push("{{- if .Values.secrets }}".into());
    lines.push("apiVersion: v1".into());
    lines.push("kind: Secret".into());
    lines.push("metadata:".into());
    lines.push(format!("  name: {{{{ include \"{n}.fullname\" . }}}}"));
    lines.push("  labels:".into());
    lines.push(format!(
        "    {{{{- include \"{n}.labels\" . | nindent 4 }}}}"
    ));
    lines.push("type: Opaque".into());
    lines.push("stringData:".into());

    for attr in &secret_attrs {
        let key = attr.canonical_name.replace('_', "-");
        if is_collection_type(&attr.iac_type) {
            lines.push(format!(
                "  {key}: {{{{ .Values.secrets.{} | toJson | quote }}}}",
                attr.canonical_name
            ));
        } else {
            lines.push(format!(
                "  {key}: {{{{ .Values.secrets.{} | quote }}}}",
                attr.canonical_name
            ));
        }
    }

    lines.push("{{- end }}".into());
    lines.push(String::new());

    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use iac_forge::testing::{test_resource, test_resource_with_type};
    use iac_forge::IacType;

    #[test]
    fn helpers_contains_all_four_delegates() {
        let resource = test_resource("static_secret");
        let tpl = generate_helpers_tpl(&resource);
        for helper in ["name", "fullname", "labels", "selectorLabels"] {
            assert!(
                tpl.contains(&format!("static-secret.{helper}")),
                "missing define for {helper}"
            );
        }
        for lib in [
            "pleme-lib.name",
            "pleme-lib.fullname",
            "pleme-lib.labels",
            "pleme-lib.selectorLabels",
        ] {
            assert!(tpl.contains(lib), "missing include for {lib}");
        }
    }

    #[test]
    fn helpers_produces_valid_helm_syntax() {
        let resource = test_resource("test_res");
        let tpl = generate_helpers_tpl(&resource);
        // Must have balanced {{ and }} delimiters
        assert!(tpl.contains("{{- define \"test-res.name\" -}}"));
        assert!(tpl.contains("{{- include \"pleme-lib.name\" . -}}"));
        assert!(tpl.contains("{{- end -}}"));
        // Must NOT have triple braces
        assert!(!tpl.contains("{{{"), "triple open braces in helpers");
        assert!(!tpl.contains("}}}"), "triple close braces in helpers");
    }

    #[test]
    fn all_delegate_templates_have_valid_helm_syntax() {
        let delegates = [
            ("deployment", generate_deployment_template()),
            ("service", generate_service_template()),
            ("serviceaccount", generate_serviceaccount_template()),
            ("servicemonitor", generate_servicemonitor_template()),
            ("networkpolicy", generate_networkpolicy_template()),
            ("pdb", generate_pdb_template()),
            ("hpa", generate_hpa_template()),
            ("podmonitor", generate_podmonitor_template()),
        ];

        for (name, tpl) in &delegates {
            assert!(
                tpl.contains(&format!("pleme-lib.{name}")),
                "{name} missing pleme-lib reference"
            );
            assert!(
                tpl.starts_with("{{- include"),
                "{name} must start with Helm include"
            );
            assert!(
                tpl.trim_end().ends_with("}}"),
                "{name} must end with Helm closing braces"
            );
            assert!(
                !tpl.contains("{{{"),
                "{name} has triple open braces"
            );
            assert!(
                !tpl.contains("}}}"),
                "{name} has triple close braces"
            );
        }
    }

    #[test]
    fn configmap_has_valid_helm_syntax() {
        let resource = test_resource("static_secret");
        let tpl = generate_configmap_template(&resource);

        assert!(tpl.contains("kind: ConfigMap"));
        assert!(tpl.contains("{{- if .Values.config }}"));
        assert!(tpl.contains("{{ include \"static-secret.fullname\" . }}"));
        assert!(tpl.contains("{{- include \"static-secret.labels\" . | nindent 4 }}"));
        assert!(tpl.contains(".Values.config."));
        assert!(tpl.contains("| quote }}"));
        assert!(tpl.contains("{{- end }}"));
        // No triple braces
        assert!(!tpl.contains("{{{"), "triple open braces in configmap");
        assert!(!tpl.contains("}}}"), "triple close braces in configmap");
    }

    #[test]
    fn secret_has_valid_helm_syntax() {
        let resource = test_resource("static_secret");
        let tpl = generate_secret_template(&resource);

        assert!(tpl.contains("kind: Secret"));
        assert!(tpl.contains("type: Opaque"));
        assert!(tpl.contains("{{- if .Values.secrets }}"));
        assert!(tpl.contains("{{ include \"static-secret.fullname\" . }}"));
        assert!(tpl.contains("{{- include \"static-secret.labels\" . | nindent 4 }}"));
        assert!(tpl.contains(".Values.secrets."));
        assert!(tpl.contains("| quote }}"));
        assert!(tpl.contains("{{- end }}"));
        assert!(!tpl.contains("{{{"), "triple open braces in secret");
        assert!(!tpl.contains("}}}"), "triple close braces in secret");
    }

    #[test]
    fn configmap_empty_when_no_non_sensitive_attrs() {
        // All attributes are sensitive → no configmap
        let resource = test_resource_with_type("all_sensitive", "secret_val", IacType::String);
        // test_resource_with_type creates one attr; manually make it sensitive
        let mut r = resource;
        for attr in &mut r.attributes {
            attr.sensitive = true;
        }
        let tpl = generate_configmap_template(&r);
        assert!(tpl.is_empty());
    }

    #[test]
    fn secret_empty_when_no_sensitive_attrs() {
        let resource = test_resource_with_type("all_config", "plain_val", IacType::String);
        let tpl = generate_secret_template(&resource);
        assert!(tpl.is_empty());
    }

    #[test]
    fn prometheusrule_has_valid_structure() {
        let resource = test_resource("static_secret");
        let tpl = generate_prometheusrule_template(&resource);

        assert!(tpl.contains("{{- if .Values.monitoring.alerting.enabled }}"));
        assert!(tpl.contains("apiVersion: monitoring.coreos.com/v1"));
        assert!(tpl.contains("kind: PrometheusRule"));
        assert!(tpl.contains("{{ include \"static-secret.fullname\" . }}"));
        assert!(tpl.contains("{{- include \"static-secret.labels\" . | nindent 4 }}"));
        assert!(tpl.contains(".availability"));
        assert!(tpl.contains("interval: 30s"));
        assert!(tpl.contains("severity: critical"));
        assert!(tpl.contains("Down"));
        assert!(tpl.contains("for: 2m"));
        assert!(tpl.contains("{{- end }}"));
        // No triple braces
        assert!(!tpl.contains("{{{"), "triple open braces in prometheusrule");
        assert!(!tpl.contains("}}}"), "triple close braces in prometheusrule");
    }

    #[test]
    fn prometheusrule_uses_chart_name() {
        let resource = test_resource("my_service");
        let tpl = generate_prometheusrule_template(&resource);
        assert!(tpl.contains("my-service.fullname"));
        assert!(tpl.contains("my-service.labels"));
    }

    #[test]
    fn configmap_keys_are_kebab_cased() {
        let resource = test_resource("test_res");
        let tpl = generate_configmap_template(&resource);
        // test_resource has canonical_name with underscores; configmap key should use hyphens
        assert!(!tpl.is_empty());
        // Should not have underscored keys in the data section
        for line in tpl.lines() {
            if line.starts_with("  ") && line.contains("| quote") {
                let key = line.trim().split(':').next().unwrap();
                assert!(!key.contains('_'), "configmap key {key} has underscore");
            }
        }
    }

    #[test]
    fn configmap_list_attr_uses_to_json() {
        // test_resource has "tags" which is List(String) and non-sensitive
        let resource = test_resource("static_secret");
        let tpl = generate_configmap_template(&resource);
        assert!(
            tpl.contains("| toJson | quote"),
            "list attribute should use toJson | quote, got:\n{tpl}"
        );
    }

    #[test]
    fn configmap_string_attr_uses_plain_quote() {
        // test_resource has "name" which is String and non-sensitive
        let resource = test_resource("static_secret");
        let tpl = generate_configmap_template(&resource);
        // Find the "name" line specifically
        let name_line = tpl
            .lines()
            .find(|l| l.contains(".Values.config.name"))
            .expect("should have a name config line");
        assert!(
            name_line.contains("| quote") && !name_line.contains("toJson"),
            "string attribute should use plain | quote, got: {name_line}"
        );
    }

    #[test]
    fn secret_string_attr_uses_plain_quote() {
        // test_resource has "value" which is String and sensitive
        let resource = test_resource("static_secret");
        let tpl = generate_secret_template(&resource);
        let value_line = tpl
            .lines()
            .find(|l| l.contains(".Values.secrets.value"))
            .expect("should have a value secret line");
        assert!(
            value_line.contains("| quote") && !value_line.contains("toJson"),
            "string secret should use plain | quote, got: {value_line}"
        );
    }

    #[test]
    fn configmap_map_attr_uses_to_json() {
        let mut resource = test_resource_with_type(
            "map_test",
            "settings",
            IacType::Map(Box::new(IacType::String)),
        );
        // Ensure it's non-sensitive
        resource.attributes[0].sensitive = false;
        let tpl = generate_configmap_template(&resource);
        assert!(
            tpl.contains("| toJson | quote"),
            "map attribute should use toJson | quote, got:\n{tpl}"
        );
    }

    #[test]
    fn secret_list_attr_uses_to_json() {
        let mut resource = test_resource_with_type(
            "secret_list",
            "keys",
            IacType::List(Box::new(IacType::String)),
        );
        resource.attributes[0].sensitive = true;
        let tpl = generate_secret_template(&resource);
        assert!(
            tpl.contains("| toJson | quote"),
            "list secret should use toJson | quote, got:\n{tpl}"
        );
    }
}
