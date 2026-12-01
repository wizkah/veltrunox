//! Requests about the models of the analysis (ADR-018).

use crate::HttpServerLink;
use veltrunox_client_app::{
    GraphicsCard, LinkError, ModelLink, ModelList, ModelState, ModelSummary,
};
use veltrunox_core::CatalogueModel;
use veltrunox_protocol::{
    GRAPHICS_CARD_PATH, MODEL_DOWNLOAD_PATH, MODEL_PATH, MODELS_PATH, ModelListDto, ModelStateDto,
    UseGraphicsCardDto,
};

impl HttpServerLink {
    fn model_url(&self, path: &str, model: CatalogueModel) -> String {
        format!("{}{}", self.base_url, path.replace("{id}", model.id()))
    }
}

impl ModelLink for HttpServerLink {
    async fn fetch_models(&self) -> Result<ModelList, LinkError> {
        let request = self.get(format!("{}{}", self.base_url, MODELS_PATH));
        let list: ModelListDto = Self::account_json(request).await?;
        Ok(ModelList {
            available: list.available,
            models: list
                .models
                .into_iter()
                .map(|model| ModelSummary {
                    id: model.id,
                    bytes: model.bytes,
                    source: model.source,
                    terms: model.terms,
                    state: match model.state {
                        ModelStateDto::NotInstalled => ModelState::NotInstalled,
                        ModelStateDto::Downloading { received } => {
                            ModelState::Downloading { received }
                        }
                        ModelStateDto::Installed => ModelState::Installed,
                        ModelStateDto::Failed { code } => ModelState::Failed(code),
                    },
                })
                .collect(),
            graphics_card: list.graphics_card.map(|card| GraphicsCard {
                enabled: card.enabled,
                ready: card.ready,
            }),
        })
    }

    async fn request_model_download(&self, model: CatalogueModel) -> Result<(), LinkError> {
        let request = self.post(self.model_url(MODEL_DOWNLOAD_PATH, model));
        Self::account_call(request).await.map(|_| ())
    }

    async fn cancel_model_download(&self, model: CatalogueModel) -> Result<(), LinkError> {
        let request = self.delete(self.model_url(MODEL_DOWNLOAD_PATH, model));
        Self::account_call(request).await.map(|_| ())
    }

    async fn remove_model(&self, model: CatalogueModel) -> Result<(), LinkError> {
        let request = self.delete(self.model_url(MODEL_PATH, model));
        Self::account_call(request).await.map(|_| ())
    }

    async fn use_graphics_card(&self, enabled: bool) -> Result<(), LinkError> {
        let url = format!("{}{}", self.base_url, GRAPHICS_CARD_PATH);
        let request = self.put(url).json(&UseGraphicsCardDto { enabled });
        Self::account_call(request).await.map(|_| ())
    }
}
