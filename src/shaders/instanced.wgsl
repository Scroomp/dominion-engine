// Instanced rendering shader
// Renders many cubes with single draw call using per-instance transforms

struct CameraUniform {
    view_proj: mat4x4<f32>,
}
@group(0) @binding(0)
var<uniform> camera: CameraUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
}

struct InstanceInput {
    @location(3) model_0: vec4<f32>,
    @location(4) model_1: vec4<f32>,
    @location(5) model_2: vec4<f32>,
    @location(6) model_3: vec4<f32>,
    @location(7) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) world_normal: vec3<f32>,
}

@vertex
fn vs_main(vertex: VertexInput, instance: InstanceInput) -> VertexOutput {
    // Reconstruct model matrix from instance data
    let model = mat4x4<f32>(
        instance.model_0,
        instance.model_1,
        instance.model_2,
        instance.model_3,
    );
    
    let world_pos = model * vec4<f32>(vertex.position, 1.0);
    
    var out: VertexOutput;
    out.clip_position = camera.view_proj * world_pos;
    out.color = instance.color;
    
    // Simple normal based on face direction (approximate)
    // For unit cube, normal is just normalized position
    out.world_normal = normalize(vertex.position);
    
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Simple directional lighting
    let light_dir = normalize(vec3<f32>(0.3, 1.0, 0.5));
    let ndotl = max(dot(in.world_normal, light_dir), 0.0);
    let ambient = 0.4;
    let lighting = ambient + (1.0 - ambient) * ndotl;
    
    return vec4<f32>(in.color.rgb * lighting, in.color.a);
}
