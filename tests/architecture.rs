use archunit::{
    extract_graph, locate_project, Edge, ExtractionDiagnostic, ExtractionDiagnosticKind, Graph,
    ImportKind, SourceOptions,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Layer {
    Core,
    Repositories,
    Clients,
    Services,
    Schemes,
}

impl Layer {
    fn parse(segment: &str) -> Option<Self> {
        match segment.strip_suffix(".rs").unwrap_or(segment) {
            "core" => Some(Self::Core),
            "repositories" => Some(Self::Repositories),
            "clients" => Some(Self::Clients),
            "services" => Some(Self::Services),
            "schemes" => Some(Self::Schemes),
            _ => None,
        }
    }

    const fn is_isolated(self) -> bool {
        matches!(self, Self::Core | Self::Repositories | Self::Clients)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Location<'a> {
    domain: &'a str,
    layer: Layer,
}

fn locate(path: &str) -> Option<Location<'_>> {
    let mut segments = path.strip_prefix("src/domains/")?.split('/');
    let domain = segments.next()?;
    let layer = segments.next().and_then(Layer::parse)?;
    Some(Location { domain, layer })
}

fn same_domain_layers(graph: &Graph) -> impl Iterator<Item = (&Edge, Layer, Layer)> {
    graph
        .iter()
        .filter(|edge| !edge.external && !edge.is_self_edge())
        .filter_map(|edge| Some((edge, locate(&edge.source)?, locate(&edge.target)?)))
        .filter(|(_, source, target)| source.domain == target.domain)
        .map(|(edge, source, target)| (edge, source.layer, target.layer))
}

fn is_forbidden(source: Layer, target: Layer) -> bool {
    source != target && source.is_isolated() && target.is_isolated()
}

fn violations(graph: &Graph) -> Vec<String> {
    same_domain_layers(graph)
        .filter(|(_, source, target)| is_forbidden(*source, *target))
        .map(|(edge, _, _)| edge.to_string())
        .collect()
}

fn is_blocking(diagnostic: &ExtractionDiagnostic) -> bool {
    !matches!(
        diagnostic.kind(),
        ExtractionDiagnosticKind::AmbiguousReference | ExtractionDiagnosticKind::UnknownReference
    )
}

fn violation_count(source: &str, target: &str) -> usize {
    let edge = Edge::new(
        format!("src/domains/{source}"),
        format!("src/domains/{target}"),
        false,
        [ImportKind::Use],
    );
    violations(&Graph::from_edges([edge])).len()
}

#[test]
fn source_tree_respects_domain_layer_boundaries() {
    let project = locate_project().expect("locate Cargo project");
    let extraction = extract_graph(&project, SourceOptions::new()).expect("extract graph");
    let blocking: Vec<_> = extraction
        .diagnostics()
        .iter()
        .filter(|diagnostic| is_blocking(diagnostic))
        .collect();
    assert!(blocking.is_empty(), "incomplete analysis: {blocking:#?}");
    assert!(
        same_domain_layers(extraction.graph()).next().is_some(),
        "no same-domain layer edges were extracted"
    );
    let found = violations(extraction.graph());
    assert!(
        found.is_empty(),
        "forbidden same-domain layer dependencies:\n{}",
        found.join("\n")
    );
}

#[test]
fn locate_derives_domain_and_layer_from_module_path() {
    let cases = [
        (
            "src/domains/guardrail/core/policy.rs",
            Some(("guardrail", Layer::Core)),
        ),
        (
            "src/domains/judgment/core.rs",
            Some(("judgment", Layer::Core)),
        ),
        (
            "src/domains/notify/repositories.rs",
            Some(("notify", Layer::Repositories)),
        ),
        (
            "src/domains/notify/clients.rs",
            Some(("notify", Layer::Clients)),
        ),
        (
            "src/domains/session/services/persist.rs",
            Some(("session", Layer::Services)),
        ),
        (
            "src/domains/telemetry/schemes.rs",
            Some(("telemetry", Layer::Schemes)),
        ),
        ("src/domains/guardrail/mod.rs", None),
        ("src/domains/mod.rs", None),
        ("src/shared/schemes.rs", None),
        ("src/main.rs", None),
    ];
    for (path, expected) in cases {
        let actual = locate(path).map(|location| (location.domain, location.layer));
        assert_eq!(actual, expected, "{path}");
    }
}

#[test]
fn isolated_layers_in_one_domain_cannot_depend_on_each_other() {
    let isolated = ["core.rs", "repositories.rs", "clients/http.rs"];
    for source in isolated {
        for target in isolated.iter().filter(|target| **target != source) {
            let (source, target) = (format!("notify/{source}"), format!("notify/{target}"));
            assert_eq!(violation_count(&source, &target), 1, "{source} -> {target}");
        }
    }
}

#[test]
fn other_dependencies_are_allowed() {
    let cases = [
        ("notify/services/stop.rs", "notify/core.rs"),
        ("notify/services/stop.rs", "notify/repositories.rs"),
        ("notify/services/stop.rs", "notify/clients.rs"),
        ("notify/core.rs", "notify/services/stop.rs"),
        ("notify/core.rs", "notify/schemes.rs"),
        ("notify/schemes.rs", "notify/core.rs"),
        ("session/core/a.rs", "session/core/b.rs"),
        ("guardrail/core/policy.rs", "judgment/repositories.rs"),
        ("guardrail/repositories.rs", "judgment/core.rs"),
    ];
    for (source, target) in cases {
        assert_eq!(violation_count(source, target), 0, "{source} -> {target}");
    }
}

#[test]
fn edges_outside_domain_layers_are_ignored() {
    let graph = Graph::from_edges([
        Edge::new(
            "src/domains/judgment/core.rs",
            "src/shared/schemes.rs",
            false,
            [ImportKind::Use],
        ),
        Edge::new(
            "src/main.rs",
            "src/domains/judgment/core.rs",
            false,
            [ImportKind::Use],
        ),
    ]);
    assert!(violations(&graph).is_empty());
}
