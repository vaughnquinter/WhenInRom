pub mod awesome_decomp;
pub mod decompbuddy;
pub mod fallback_catalog;
pub mod quiver;
pub mod recomplauncher;

use super::NativePortProvider;

pub fn all_providers() -> Vec<Box<dyn NativePortProvider>> {
    vec![
        Box::new(fallback_catalog::FallbackCatalogProvider),
        Box::new(awesome_decomp::AwesomeDecompGamesProvider),
        Box::new(decompbuddy::DecompBuddyProvider),
        Box::new(recomplauncher::RecompLauncherProvider),
        Box::new(quiver::QuiverProvider),
    ]
}
