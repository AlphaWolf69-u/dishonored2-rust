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
    /// The uploaded bank, after `upload_world_matrices` ran this frame.
    pub(super) fn handle(&self) -> Option<Handle<ShaderBuffer>> {
        self.0.clone()
    }
}

/// Uploads the immutable BWM matrix bank once, before the shadow draw
/// preparations that share it read the handle.
pub(super) fn upload_world_matrices(
    scene: Option<Res<super::SceneData>>,
    mut bank: ResMut<WorldMatrices>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
) {
    if let (None, Some(scene)) = (&bank.0, scene) {
        bank.get_or_upload(&scene.world.matrices, &mut buffers);
    }
}

