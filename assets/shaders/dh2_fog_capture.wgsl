struct Sizes { full:vec2<u32>, atlas:vec2<u32>, layers:u32, shadow_width:u32, shadow_height:u32, total:u32, }
@group(0) @binding(0) var<uniform> sizes:Sizes;
@group(0) @binding(1) var depth:texture_depth_2d;
@group(0) @binding(2) var atlas:texture_depth_2d_array;
@group(0) @binding(3) var shadow:texture_2d<f32>;
@group(0) @binding(4) var<storage,read> parallel:array<u32>;
@group(0) @binding(5) var<storage,read_write> output:array<u32>;
@compute @workgroup_size(64) fn capture(@builtin(global_invocation_id) id:vec3<u32>) {
    let index=id.x+id.y*16384u;
    if index>=sizes.total {return;}
    var i=index;
    let n=sizes.full.x*sizes.full.y;
    if i<n {output[index]=bitcast<u32>(textureLoad(depth,vec2<i32>(vec2<u32>(i%sizes.full.x,i/sizes.full.x)),0));return;}
    i-=n;let area=sizes.atlas.x*sizes.atlas.y;
    if i<area*sizes.layers {output[index]=bitcast<u32>(textureLoad(atlas,vec2<i32>(vec2<u32>(i%sizes.atlas.x,(i/sizes.atlas.x)%sizes.atlas.y)),i32(i/area),0));return;}
    i-=area*sizes.layers;
    if i<sizes.shadow_width*sizes.shadow_height {output[index]=bitcast<u32>(textureLoad(shadow,vec2<i32>(vec2<u32>(i%sizes.shadow_width,i/sizes.shadow_width)),0).x);return;}
    i-=sizes.shadow_width*sizes.shadow_height;
    let parallel_count=arrayLength(&parallel);
    if i<parallel_count {output[index]=parallel[i];return;}
    i-=parallel_count;
    // OPTIONAL_TEXTURES
}
