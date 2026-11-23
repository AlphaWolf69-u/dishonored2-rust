//! One immutable, game-coordinate matrix stream for every world-geometry pass.
use crate::rendering::bevy_backend::asset_preparation::AssetWrite;
use bevy::{prelude::*, render::storage::ShaderBuffer};

/// Level-owned, independently of whether sunlight or local shadows are enabled.
/// Replacing the level must replace this owner together with its scene data.
#[derive(Resource, Default)]
pub(super) struct WorldMatrices(Option<Handle<ShaderBuffer>>);

impl WorldMatrices {
    pub(super) fn get_or_upload(
        &mut self,
        matrices: &[[f32; 12]],
        buffers: &mut (impl AssetWrite<ShaderBuffer> + ?Sized),
    ) -> Option<Handle<ShaderBuffer>> {
        if self.0.is_none() && !matrices.is_empty() {
            // The world shaders index original 48-byte affine rows. No host
            // coordinate conversion, decomposition, or per-pass copy belongs here.
            let mut buffer = ShaderBuffer::default();
            buffer.set_data(matrices);
            buffer.buffer_description.size = buffer.data.as_ref().map_or(0, Vec::len) as u64;
            buffer.asset_usage = bevy::asset::RenderAssetUsages::RENDER_WORLD;
            self.0 = Some(buffers.add(buffer));
        }
        self.0.clone()
    }
}

