//! The spans a request produces, captured in memory instead of sent to Cloud
//! Trace. Run with `rust/port/trace-test.sh` (needs the emulator).

use std::collections::HashMap;
use std::path::PathBuf;

use axum::body::Body;
use axum::http::Request;
use opentelemetry::trace::TracerProvider;
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::{InMemorySpanExporter, Sampler, SdkTracerProvider, SpanData};
use tower::ServiceExt;
use tracing_subscriber::Layer;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::layer::SubscriberExt;

const TRACE: &str = "4bf92f3577b34da6a3ce929d0e0e4736";

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the emulator; run rust/port/trace-test.sh"]
async fn a_page_is_traced_from_request_to_database() {
    let project = std::env::var("FIRESTORE_PROJECT_ID").unwrap_or_default();
    assert!(project.starts_with("demo-"), "only a demo- project");

    let exporter = InMemorySpanExporter::default();
    let provider = SdkTracerProvider::builder()
        // As in production: record even what Cloud Run chose not to sample.
        .with_sampler(Sampler::AlwaysOn)
        .with_simple_exporter(exporter.clone())
        .build();
    opentelemetry::global::set_text_map_propagator(TraceContextPropagator::new());
    let filter: Targets = "carrot=info,firestore=debug".parse().expect("targets");
    let layer = tracing_opentelemetry::layer()
        .with_tracer(provider.tracer("test"))
        .with_filter(filter);
    tracing::subscriber::set_global_default(tracing_subscriber::registry().with(layer))
        .expect("one subscriber");

    let dist = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/dist"));
    let app = carrot::web::app(dist).await.expect("the app");
    exporter.reset();

    let cookies: serde_json::Value =
        serde_json::from_str(include_str!("../rust/port/fixtures/cookies.json")).expect("cookies");
    let cookie = format!("userid={}", cookies["user"].as_str().expect("a cookie"));
    for uri in ["/?search=private", "/dist/app.js"] {
        let request = Request::builder()
            .uri(uri)
            .header("cookie", &cookie)
            .header("traceparent", format!("00-{TRACE}-00f067aa0ba902b7-00"))
            .body(Body::empty())
            .expect("a request");
        let response = app.clone().oneshot(request).await.expect("a response");
        assert_eq!(response.status(), 200, "{uri}");
    }
    provider.force_flush().expect("flushed");

    let spans = exporter.get_finished_spans().expect("spans");
    let by_id: HashMap<_, &SpanData> = spans
        .iter()
        .map(|s| (s.span_context.span_id(), s))
        .collect();
    // Each span with the names of those above it.
    let paths: Vec<String> = spans
        .iter()
        .map(|span| {
            let mut names = vec![span.name.to_string()];
            let mut parent = by_id.get(&span.parent_span_id);
            while let Some(p) = parent {
                names.insert(0, p.name.to_string());
                parent = by_id.get(&p.parent_span_id);
            }
            names.join(" > ")
        })
        .collect();
    for path in &paths {
        println!("{path}");
    }
    for wanted in [
        "GET /",
        "GET / > authenticate",
        "GET / > authenticate > db.state",
        "GET / > authenticate > db.state > Firestore Get Doc",
        "GET / > render",
        "GET / > render > groceries",
    ] {
        assert!(paths.iter().any(|p| p == wanted), "missing {wanted}");
    }
    // One request, joined to the trace it arrived with; the script got none.
    assert_eq!(paths.iter().filter(|p| !p.contains(" > ")).count(), 1);
    assert!(
        spans
            .iter()
            .all(|s| s.span_context.trace_id().to_string() == TRACE)
    );
    let attributes = format!("{spans:?}");
    assert!(!attributes.contains("private"), "a query reached a span");
}
