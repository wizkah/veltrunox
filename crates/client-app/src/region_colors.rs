//! The colours regions are drawn in, chosen by the start of their name.

use crate::LinkError;
use std::future::Future;
use veltrunox_core::RegionColors;

/// Port: the server's list of terms and colours.
pub trait RegionColorLink {
    fn fetch_region_colors(&self) -> impl Future<Output = Result<RegionColors, LinkError>>;
    /// Replaces the whole list; needs the right to manage recordings.
    fn store_region_colors(
        &self,
        colors: &RegionColors,
    ) -> impl Future<Output = Result<(), LinkError>>;
}
