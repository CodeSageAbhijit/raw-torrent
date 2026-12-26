//! RawTorrent multi-source torrent search aggregator.
//!
//! Architecture (free-tier friendly, no paid servers required):
//!
//! - **Primary path (serverless-free):** [`client::search`] runs entirely in-process and can be
//!   called directly from the app (rust_core / GPUI / Flutter-via-FFI) with zero hosted servers.
//!   It fans out to every [`sources`] adapter in parallel, merges into the [`UnifiedTorrent`]
//!   model, and applies the [`pipeline`] filtering rules.
//! - **Optional scale path:** [`server`] exposes the same pipeline as an axum HTTP service
//!   (`GET /api/v1/all/search`). Runs locally in dev, deploys to any free tier later (Fly.io
//!   free allowance, a $5 VPS, etc.) with no code change.
//! - **Domain churn resilience:** [`mirrors`] holds a registry of current domains per site with a
//!   remote-overridable JSON manifest, so a site changing TLDs is a config update, not a rebuild.
//!
//! Design rules honored:
//! - Aggregation services / public APIs are preferred over hand-written scrapers; scrapers are
//!   only used where no covered source exists (FitGirl, Dodi, TPB HTML).
//! - Optional metadata fields stay `Option` and are left `None` when a source lacks them — never
//!   a hard failure.
//! - No UI dependencies (rule 9): this crate is pure engine-adjacent logic.

pub mod client;
pub mod mirrors;
pub mod model;
pub mod pipeline;
pub mod server;
pub mod sources;

pub use model::UnifiedTorrent;