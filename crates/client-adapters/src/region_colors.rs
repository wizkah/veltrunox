//! Requests about the colours of regions.

use crate::HttpServerLink;
use veltrunox_client_app::{LinkError, RegionColorLink};
use veltrunox_core::RegionColors;
use veltrunox_protocol::{
    REGION_COLORS_PATH, RegionColorsDto, region_colors_from_dto, region_colors_to_dto,
};

impl RegionColorLink for HttpServerLink {
    async fn fetch_region_colors(&self) -> Result<RegionColors, LinkError> {
        let request = self.get(format!("{}{}", self.base_url, REGION_COLORS_PATH));
        let list: RegionColorsDto = Self::account_json(request).await?;
        region_colors_from_dto(&list).map_err(|error| LinkError::InvalidResponse(error.to_string()))
    }

    async fn store_region_colors(&self, colors: &RegionColors) -> Result<(), LinkError> {
        let request = self
            .put(format!("{}{}", self.base_url, REGION_COLORS_PATH))
            .json(&region_colors_to_dto(colors));
        Self::account_call(request).await.map(drop)
    }
}
