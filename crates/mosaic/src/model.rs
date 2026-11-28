#![expect(dead_code, reason = "drawn by the raised-layer piece")]

use bytemuck::{Pod, Zeroable};
use serde_json::Value;

pub const MAX_VERTICES: usize = 65_535;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ModelVertex {
    pub position: [f32; 3],
    pub normal: [i8; 4],
    pub colour: [u8; 4],
}

#[derive(Debug, Default)]
pub struct ModelData {
    pub vertices: Vec<ModelVertex>,
    pub indices: Vec<u16>,
}

// The reason a file is refused; the caller prefixes the file's name.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct ModelError(String);

type Result<T> = std::result::Result<T, ModelError>;

fn refuse<T>(reason: impl Into<String>) -> Result<T> {
    Err(ModelError(reason.into()))
}

const MAGIC: u32 = 0x4654_6C67;
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BIN_CHUNK: u32 = 0x004E_4942;

const FLOAT: u64 = 5126;

pub fn read(bytes: &[u8], srgb: bool) -> Result<ModelData> {
    let (json, bin) = chunks(bytes)?;
    let root: Value = serde_json::from_slice(json)
        .map_err(|e| ModelError(format!("the JSON chunk is not valid: {e}")))?;

    if root.pointer("/asset/version").and_then(Value::as_str) != Some("2.0") {
        return refuse("only glTF 2.0 is read");
    }
    if let Some(first) = array(&root, "extensionsRequired").first() {
        return refuse(format!(
            "extension {} is required and not read",
            first.as_str().unwrap_or("?")
        ));
    }
    for key in [
        "animations",
        "skins",
        "cameras",
        "textures",
        "images",
        "samplers",
    ] {
        if !array(&root, key).is_empty() {
            return refuse(match key {
                "textures" | "images" | "samplers" => "textures are not read".to_string(),
                _ => format!("{key} are not read"),
            });
        }
    }

    let buffers = array(&root, "buffers");
    let [buffer] = buffers else {
        return refuse("exactly one buffer is read");
    };
    if buffer.get("uri").is_some() {
        return refuse("a buffer with a uri is not read");
    }
    if buffer
        .get("byteLength")
        .and_then(Value::as_u64)
        .is_none_or(|n| n as usize > bin.len())
    {
        return refuse("the buffer is longer than the BIN chunk");
    }

    let [node] = array(&root, "nodes") else {
        return refuse("exactly one node is read");
    };
    for key in ["children", "skin", "camera", "weights"] {
        if node
            .get(key)
            .is_some_and(|v| !v.as_array().is_some_and(Vec::is_empty))
        {
            return refuse(format!("a node with {key} is not read"));
        }
    }
    let Some(mesh) = node.get("mesh").and_then(Value::as_u64) else {
        return refuse("the node has no mesh");
    };
    let [mesh_slot] = array(&root, "meshes") else {
        return refuse("exactly one mesh is read");
    };
    if mesh != 0 {
        return refuse("the node's mesh does not exist");
    }
    if mesh_slot.get("weights").is_some() {
        return refuse("morph weights are not read");
    }
    let primitives = array(mesh_slot, "primitives");
    if primitives.is_empty() {
        return refuse("the mesh has no primitives");
    }

    let matrix = node_matrix(node)?;
    let normal_matrix = normal_matrix(&matrix)?;

    let mut data = ModelData::default();
    for primitive in primitives {
        read_primitive(
            &root,
            bin,
            primitive,
            &matrix,
            &normal_matrix,
            srgb,
            &mut data,
        )?;
    }
    if data.indices.is_empty() {
        return refuse("the model has no triangle");
    }
    Ok(data)
}

fn chunks(bytes: &[u8]) -> Result<(&[u8], &[u8])> {
    let word = |at: usize| -> Option<u32> {
        bytes
            .get(at..at + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    };
    if word(0) != Some(MAGIC) {
        return refuse("not a binary glTF file");
    }
    if word(4) != Some(2) {
        return refuse("only glTF version 2 is read");
    }
    if word(8).is_none_or(|n| n as usize != bytes.len()) {
        return refuse("the header's length is not the file's");
    }
    let mut at = 12;
    let mut found: Vec<(u32, &[u8])> = Vec::new();
    while at < bytes.len() {
        let (Some(length), Some(kind)) = (word(at), word(at + 4)) else {
            return refuse("a chunk is cut short");
        };
        let body = bytes
            .get(at + 8..at + 8 + length as usize)
            .map_or_else(|| refuse("a chunk is cut short"), Ok)?;
        found.push((kind, body));
        at += 8 + (length as usize).next_multiple_of(4);
    }
    match found[..] {
        [(JSON_CHUNK, json), (BIN_CHUNK, bin)] => Ok((json, bin)),
        _ => {
            if let Some((kind, _)) = found
                .iter()
                .find(|(k, _)| *k != JSON_CHUNK && *k != BIN_CHUNK)
            {
                refuse(format!("chunk {kind:#010x} is not read"))
            } else {
                refuse("a JSON chunk then a BIN chunk is required")
            }
        }
    }
}

fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

type Matrix = [[f64; 4]; 4];

fn floats<const N: usize>(value: Option<&Value>) -> Result<Option<[f64; N]>> {
    let Some(value) = value else { return Ok(None) };
    let list = value.as_array().filter(|a| a.len() == N);
    let mut out = [0.0; N];
    for (slot, v) in out.iter_mut().zip(list.into_iter().flatten()) {
        *slot = v.as_f64().unwrap_or(f64::NAN);
    }
    match list.is_some() && out.iter().all(|v| v.is_finite()) {
        true => Ok(Some(out)),
        false => refuse(format!("a transform needs {N} numbers")),
    }
}

// Row-major, so that `m * point`.
fn node_matrix(node: &Value) -> Result<Matrix> {
    if let Some(m) = floats::<16>(node.get("matrix"))? {
        return Ok(std::array::from_fn(|r| {
            std::array::from_fn(|c| m[c * 4 + r])
        }));
    }
    let t = floats::<3>(node.get("translation"))?.unwrap_or([0.0; 3]);
    let [x, y, z, w] = floats::<4>(node.get("rotation"))?.unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let s = floats::<3>(node.get("scale"))?.unwrap_or([1.0; 3]);
    let length = (x * x + y * y + z * z + w * w).sqrt();
    if length == 0.0 {
        return refuse("a rotation has no length");
    }
    let (x, y, z, w) = (x / length, y / length, z / length, w / length);
    let r = [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - z * w),
            2.0 * (x * z + y * w),
        ],
        [
            2.0 * (x * y + z * w),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - x * w),
        ],
        [
            2.0 * (x * z - y * w),
            2.0 * (y * z + x * w),
            1.0 - 2.0 * (x * x + y * y),
        ],
    ];
    Ok(std::array::from_fn(|row| {
        std::array::from_fn(|col| match (row, col) {
            (3, 3) => 1.0,
            (3, _) => 0.0,
            (_, 3) => t[row],
            _ => r[row][col] * s[col],
        })
    }))
}

// The inverse transpose of the matrix's upper 3x3.
fn normal_matrix(m: &Matrix) -> Result<[[f64; 3]; 3]> {
    let a = |r: usize, c: usize| m[r][c];
    let cofactor = |r: usize, c: usize| {
        let (r1, r2) = ((r + 1) % 3, (r + 2) % 3);
        let (c1, c2) = ((c + 1) % 3, (c + 2) % 3);
        a(r1, c1) * a(r2, c2) - a(r1, c2) * a(r2, c1)
    };
    let det = a(0, 0) * cofactor(0, 0) + a(0, 1) * cofactor(0, 1) + a(0, 2) * cofactor(0, 2);
    if det.abs() < 1e-12 {
        return refuse("the node's transform cannot be turned over");
    }
    Ok(std::array::from_fn(|r| {
        std::array::from_fn(|c| cofactor(r, c) / det)
    }))
}

struct Accessor<'a> {
    data: &'a [u8],
    stride: usize,
    count: usize,
    component: u64,
}

fn accessor<'a>(root: &Value, bin: &'a [u8], index: u64, kind: &str) -> Result<Accessor<'a>> {
    let Some(acc) = array(root, "accessors").get(index as usize) else {
        return refuse("an accessor does not exist");
    };
    if acc.get("sparse").is_some() {
        return refuse("sparse accessors are not read");
    }
    if acc.get("type").and_then(Value::as_str) != Some(kind) {
        return refuse(format!("an accessor is not {kind}"));
    }
    let component = acc
        .get("componentType")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let width = match (kind, component) {
        ("VEC3", FLOAT) => 12,
        ("SCALAR", 5121) => 1,
        ("SCALAR", 5123) => 2,
        ("SCALAR", 5125) => 4,
        _ => {
            return refuse(format!(
                "an accessor's component type {component} is not read"
            ));
        }
    };
    let count = acc.get("count").and_then(Value::as_u64).unwrap_or(0) as usize;
    let Some(view) = acc
        .get("bufferView")
        .and_then(Value::as_u64)
        .and_then(|v| array(root, "bufferViews").get(v as usize))
    else {
        return refuse("an accessor has no buffer view");
    };
    if view.get("buffer").and_then(Value::as_u64).unwrap_or(0) != 0 {
        return refuse("a buffer view names a buffer that is not read");
    }
    let number = |v: &Value, key: &str| v.get(key).and_then(Value::as_u64).unwrap_or(0) as usize;
    let offset = number(view, "byteOffset") + number(acc, "byteOffset");
    let stride = match number(view, "byteStride") {
        0 => width,
        s if s >= width => s,
        _ => return refuse("a buffer view's stride is shorter than its element"),
    };
    let end = match count {
        0 => offset,
        n => offset + stride * (n - 1) + width,
    };
    let view_end = number(view, "byteOffset") + number(view, "byteLength");
    if count == 0 || end > view_end || end > bin.len() {
        return refuse("an accessor reaches outside its buffer");
    }
    Ok(Accessor {
        data: &bin[offset..end],
        stride,
        count,
        component,
    })
}

impl Accessor<'_> {
    fn vec3(&self, i: usize) -> [f32; 3] {
        let at = i * self.stride;
        std::array::from_fn(|k| {
            let b = &self.data[at + k * 4..at + k * 4 + 4];
            f32::from_le_bytes([b[0], b[1], b[2], b[3]])
        })
    }

    fn index(&self, i: usize) -> u32 {
        let at = i * self.stride;
        match self.component {
            5121 => u32::from(self.data[at]),
            5123 => u32::from(u16::from_le_bytes([self.data[at], self.data[at + 1]])),
            _ => u32::from_le_bytes(std::array::from_fn(|k| self.data[at + k])),
        }
    }
}

fn read_primitive(
    root: &Value,
    bin: &[u8],
    primitive: &Value,
    matrix: &Matrix,
    normal_matrix: &[[f64; 3]; 3],
    srgb: bool,
    data: &mut ModelData,
) -> Result<()> {
    if primitive
        .get("mode")
        .and_then(Value::as_u64)
        .is_some_and(|m| m != 4)
    {
        return refuse("only triangle primitives are read");
    }
    if primitive.get("targets").is_some() {
        return refuse("morph targets are not read");
    }
    let Some(attributes) = primitive.get("attributes").and_then(Value::as_object) else {
        return refuse("a primitive has no attributes");
    };
    let mut position = None;
    let mut normal = None;
    for (name, index) in attributes {
        match name.as_str() {
            "POSITION" => position = index.as_u64(),
            "NORMAL" => normal = index.as_u64(),
            n if n.starts_with("TEXCOORD_") => {}
            n => return refuse(format!("attribute {n} is not read")),
        }
    }
    let (Some(position), Some(normal)) = (position, normal) else {
        return refuse("a primitive needs POSITION and NORMAL");
    };
    let positions = accessor(root, bin, position, "VEC3")?;
    let normals = accessor(root, bin, normal, "VEC3")?;
    if positions.count != normals.count {
        return refuse("POSITION and NORMAL differ in count");
    }
    let Some(indices) = primitive.get("indices").and_then(Value::as_u64) else {
        return refuse("a primitive needs indices");
    };
    let indices = accessor(root, bin, indices, "SCALAR")?;
    if indices.count % 3 != 0 {
        return refuse("indices are not whole triangles");
    }

    let colour = colour(root, primitive, srgb)?;
    let base = data.vertices.len();
    if base + positions.count > MAX_VERTICES {
        return refuse(format!("more than {MAX_VERTICES} vertices"));
    }
    for i in 0..positions.count {
        let p = positions.vec3(i).map(f64::from);
        let n = normals.vec3(i).map(f64::from);
        let moved: [f64; 3] = std::array::from_fn(|r| {
            matrix[r][0] * p[0] + matrix[r][1] * p[1] + matrix[r][2] * p[2] + matrix[r][3]
        });
        let turned: [f64; 3] =
            std::array::from_fn(|r| (0..3).map(|c| normal_matrix[r][c] * n[c]).sum());
        let length = turned.iter().map(|v| v * v).sum::<f64>().sqrt();
        if !moved.iter().all(|v| v.is_finite()) || length.is_nan() || length <= 0.0 {
            return refuse("a vertex has no position or no normal");
        }
        let snorm = |v: f64| (v / length * 127.0).round() as i8;
        data.vertices.push(ModelVertex {
            position: moved.map(|v| v as f32),
            normal: [snorm(turned[0]), snorm(turned[1]), snorm(turned[2]), 0],
            colour,
        });
    }
    for i in 0..indices.count {
        let index = indices.index(i) as usize;
        if index >= positions.count {
            return refuse("an index reaches past its vertices");
        }
        data.indices.push((base + index) as u16);
    }
    Ok(())
}

fn colour(root: &Value, primitive: &Value, srgb: bool) -> Result<[u8; 4]> {
    let mut factor = [1.0; 4];
    if let Some(index) = primitive.get("material").and_then(Value::as_u64) {
        let Some(material) = array(root, "materials").get(index as usize) else {
            return refuse("a material does not exist");
        };
        if material
            .get("alphaMode")
            .and_then(Value::as_str)
            .is_some_and(|m| m != "OPAQUE")
        {
            return refuse("alphaMode other than OPAQUE is not read");
        }
        for key in ["normalTexture", "occlusionTexture", "emissiveTexture"] {
            if material.get(key).is_some() {
                return refuse("textures are not read");
            }
        }
        if let Some(pbr) = material.get("pbrMetallicRoughness") {
            for key in ["baseColorTexture", "metallicRoughnessTexture"] {
                if pbr.get(key).is_some() {
                    return refuse("textures are not read");
                }
            }
            if let Some(f) = floats::<4>(pbr.get("baseColorFactor"))? {
                factor = f;
            }
        }
    }
    let channel = |c: f64| {
        let c = c.clamp(0.0, 1.0);
        let c = match srgb {
            true => c,
            false if c <= 0.003_130_8 => c * 12.92,
            false => 1.055 * c.powf(1.0 / 2.4) - 0.055,
        };
        (c * 255.0).round() as u8
    };
    Ok([
        channel(factor[0]),
        channel(factor[1]),
        channel(factor[2]),
        255,
    ])
}
