// Dominion Engine - Basic 3D Shader
// WGSL shader for rendering 3D geometry with vertex colors

// Camera uniform buffer containing the view-projection matrix
struct CameraUniform {
    view_proj: mat4x4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

// Vertex input from the vertex buffer
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) color: vec3<f32>,
    @location(2) tex_coords: vec2<f32>,
};

// Data passed from vertex to fragment shader
struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec3<f32>,
    @location(1) tex_coords: vec2<f32>,
};

// Vertex shader - transforms world positions to clip space
@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    
    // Transform position by view-projection matrix
    out.clip_position = camera.view_proj * vec4<f32>(in.position, 1.0);
    
    // Pass through color and texture coordinates
    out.color = in.color;
    out.tex_coords = in.tex_coords;
    
    return out;
}

// Fragment shader - outputs the final color
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // For now, just use the vertex color
    // Later we'll add texture sampling here
    return vec4<f32>(in.color, 1.0);
}
