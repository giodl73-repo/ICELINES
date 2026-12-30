# IceLines site renderer boundary

At ICELINES 7b508f06, the BICK review found that the deferred site renderer
still loaded snapshots through icelines-fetch. No workspace crate consumes
icelines-site, and its legacy CLI entry points have been retired. The renderer
already accepts a populated StatsRepository through build_from_repository.

Remove the snapshot-loading convenience method, its SiteConfig snapshot
directory, and its snapshot-specific error. A Rust caller migrating from
SiteBuilder::build loads the regular-season repository through
icelines-fetch::stats_loader in its own entry point, then passes that
repository to SiteBuilder::build_from_repository.

The BICK report from CHARTER c1a7bd9a drops from 23 to 22 internal normal
dependency edges. The site's icelines-core dependency remains because it
provides the repository, scoring, and view types used during rendering.

All 20 checks in cargo test --locked -p icelines-site passed on Windows,
including Markdown generation from a supplied repository.
