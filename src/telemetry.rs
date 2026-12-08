//! Logging, and on Cloud Run tracing too: spans go to Cloud Trace, and log lines
//! are written as Cloud Logging reads them, linked to their trace.

use std::time::Duration;

use gcloud_observability::logs::GcpCloudLoggingLayerBuilder;
use gcloud_observability::trace_api::GcpCloudTraceExporterBuilder;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::propagation::TraceContextPropagator;
use opentelemetry_sdk::trace::{Sampler, SdkTracerProvider};
use tracing_subscriber::filter::{EnvFilter, Targets};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, Registry};

/// Firestore's own spans, one per database call, are at debug.
const TRACED: &str = "carrot=info,firestore=debug";

/// Sends any spans still waiting when dropped.
#[must_use]
pub struct Telemetry(Option<SdkTracerProvider>);

impl Telemetry {
    pub fn shutdown(self) {
        if let Some(provider) = self.0
            && let Err(error) = provider.shutdown()
        {
            tracing::warn!(%error, "traces were not all sent");
        }
    }
}

fn log_filter(development: bool) -> EnvFilter {
    let level = if development { "debug" } else { "info" };
    EnvFilter::try_from_default_env()
        // Other crates stay quiet even in development.
        .unwrap_or_else(|_| EnvFilter::new(format!("warn,carrot={level}")))
}

fn plain(development: bool) -> Telemetry {
    tracing_subscriber::fmt()
        .with_env_filter(log_filter(development))
        .with_ansi(development)
        .init();
    Telemetry(None)
}

async fn cloud(project: String, service: String) -> Result<Telemetry, Box<dyn std::error::Error>> {
    let exporter = GcpCloudTraceExporterBuilder::new(project.clone())
        .with_resource(Resource::builder().with_service_name(service).build())
        // Cloud Run allows ten seconds to stop.
        .with_max_export_timeout(Duration::from_secs(3));
    // Every request: the default would follow Cloud Run, which samples one in
    // ten seconds, and this app has one user.
    let provider = exporter
        .create_provider_from_builder(SdkTracerProvider::builder().with_sampler(Sampler::AlwaysOn))
        .await?;
    let tracer = exporter.install(&provider);
    let logs = GcpCloudLoggingLayerBuilder::new(project).build()?;
    // Cloud Run passes the request's trace on in a `traceparent` header.
    opentelemetry::global::set_text_map_propagator(TraceContextPropagator::new());
    let traced: Targets = TRACED.parse()?;
    Registry::default()
        // Before the log layer, which reads each line's trace from it.
        .with(
            tracing_opentelemetry::layer()
                .with_tracer(tracer)
                .with_filter(traced),
        )
        .with(logs.with_filter(log_filter(false)))
        .init();
    Ok(Telemetry(Some(provider)))
}

/// Chooses by where this runs. Cloud Run sets `K_SERVICE`; anywhere else, logs
/// go to the terminal and nothing is sent.
pub async fn init(development: bool) -> Telemetry {
    let Ok(service) = std::env::var("K_SERVICE") else {
        return plain(development);
    };
    // The exporter connects over TLS before the app is built.
    crate::web::install_crypto_provider();
    match cloud(crate::db::project_id(), service).await {
        Ok(telemetry) => telemetry,
        Err(error) => {
            let telemetry = plain(development);
            tracing::warn!(%error, "running without tracing");
            telemetry
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_traced_targets_parse() {
        assert!(TRACED.parse::<Targets>().is_ok());
    }
}
