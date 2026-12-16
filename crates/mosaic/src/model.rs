use bytemuck::{Pod, Zeroable};
use serde_json::Value;

use crate::vec::hull;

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
pub struct ModelError(pub(crate) String);

type Result<T> = std::result::Result<T, ModelError>;

fn refuse<T>(reason: impl Into<String>) -> Result<T> {
    Err(ModelError(reason.into()))
}

const MAGIC: u32 = 0x4654_6C67;
const JSON_CHUNK: u32 = 0x4E4F_534A;
const BIN_CHUNK: u32 = 0x004E_4942;

const FLOAT: u64 = 5126;
const UNSIGNED_BYTE: u64 = 5121;
const UNSIGNED_SHORT: u64 = 5123;
const UNSIGNED_INT: u64 = 5125;

// Whether the map reads a look's model file; the error says why not.
pub fn check_model(bytes: &[u8]) -> Result<()> {
    read(bytes, true).map(|_| ())
}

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
        .is_none_or(|n| size(n) > bin.len())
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
    let (normal, mirrored) = normal_matrix(&matrix)?;
    let transform = Transform {
        matrix,
        normal,
        mirrored,
    };

    let mut data = ModelData::default();
    for primitive in primitives {
        read_primitive(&root, bin, primitive, &transform, srgb, &mut data)?;
    }
    if data.indices.is_empty() {
        return refuse("the model has no triangle");
    }
    Ok(data)
}

const SLABS: usize = 4;

// A model's ground outline: each slab's ring, in the model's x and z, covers the mesh from `low` to `high`.
#[derive(Debug, Default)]
pub struct Outline {
    pub slabs: Vec<Slab>,
}

#[derive(Debug)]
pub struct Slab {
    pub low: f32,
    pub high: f32,
    pub ring: Vec<[f32; 2]>,
}

// Equal slabs from the ground to the top; a slab holds every triangle that reaches into it.
pub fn outline(data: &ModelData) -> Outline {
    let top = data
        .vertices
        .iter()
        .fold(f32::MIN_POSITIVE, |top, v| top.max(v.position[1]));
    let step = top / SLABS as f32;
    let mut points: [Vec<[f64; 2]>; SLABS] = Default::default();
    for triangle in data.indices.as_chunks::<3>().0 {
        let corners = triangle.map(|i| data.vertices[usize::from(i)].position);
        let (low, high) = corners
            .iter()
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(l, h), p| {
                (l.min(p[1]), h.max(p[1]))
            });
        let slab = |y: f32| ((y / step) as usize).min(SLABS - 1);
        for into in &mut points[slab(low)..=slab(high)] {
            into.extend(corners.map(|p| [f64::from(p[0]), f64::from(p[2])]));
        }
    }
    let slabs = points
        .into_iter()
        .enumerate()
        .filter_map(|(k, points)| {
            let ring = hull(points);
            (ring.len() >= 3).then(|| Slab {
                low: step * k as f32,
                high: step * (k + 1) as f32,
                ring: ring.into_iter().map(|p| p.map(|v| v as f32)).collect(),
            })
        })
        .collect();
    Outline { slabs }
}

pub const PLAN_CELLS: usize = 256;
const UPRIGHT: f32 = 1e-3;

// What a model covers on the ground: a square grid over its x and z, `PLAN_CELLS` cells on its longer side.
#[derive(Clone, Debug)]
pub struct Plan {
    pub min: [f32; 2],
    pub max: [f32; 2],
    pub cell: f32,
    pub(crate) bits: Vec<u64>,
}

impl Plan {
    pub fn covers(&self, col: f64, row: f64) -> bool {
        let side = PLAN_CELLS as f64;
        if !(0.0..side).contains(&col) || !(0.0..side).contains(&row) {
            return false;
        }
        let i = row as usize * PLAN_CELLS + col as usize;
        self.bits[i / 64] >> (i % 64) & 1 == 1
    }

    pub fn bits(&self) -> &[u64] {
        &self.bits
    }
}

// A cell is set when its centre lies inside the x-z projection of a triangle; upright faces cover nothing.
pub fn plan(data: &ModelData) -> Plan {
    let (mut min, mut max) = ([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]);
    for v in &data.vertices {
        let [x, _, z] = v.position;
        min = [min[0].min(x), min[1].min(z)];
        max = [max[0].max(x), max[1].max(z)];
    }
    let cell = ((max[0] - min[0]).max(max[1] - min[1]) / PLAN_CELLS as f32).max(f32::EPSILON);
    let mut bits = vec![0u64; PLAN_CELLS * PLAN_CELLS / 64];
    let to_cells = |p: [f32; 3]| {
        [
            f64::from((p[0] - min[0]) / cell),
            f64::from((p[2] - min[1]) / cell),
        ]
    };
    let side = PLAN_CELLS as f64;
    for triangle in data.indices.as_chunks::<3>().0 {
        let [p, q, r] = triangle.map(|i| data.vertices[usize::from(i)].position);
        let (u, v) = (sub(q, p), sub(r, p));
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        let length = normal.iter().map(|c| c * c).sum::<f32>().sqrt();
        if normal[1].abs() <= length * UPRIGHT {
            continue;
        }
        let [a, b, c] = [p, q, r].map(to_cells);
        let turn = ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).signum();
        let inside = |p: [f64; 2], q: [f64; 2], x: f64, y: f64| {
            ((q[0] - p[0]) * (y - p[1]) - (x - p[0]) * (q[1] - p[1])) * turn >= 0.0
        };
        let first = |k: usize| (a[k].min(b[k]).min(c[k]) - 0.5).ceil().clamp(0.0, side) as usize;
        let end = |k: usize| (a[k].max(b[k]).max(c[k]) + 0.5).floor().clamp(0.0, side) as usize;
        for row in first(1)..end(1) {
            let y = row as f64 + 0.5;
            for col in first(0)..end(0) {
                let x = col as f64 + 0.5;
                if inside(a, b, x, y) && inside(b, c, x, y) && inside(c, a, x, y) {
                    let i = row * PLAN_CELLS + col;
                    bits[i / 64] |= 1 << (i % 64);
                }
            }
        }
    }
    Plan {
        min,
        max,
        cell,
        bits,
    }
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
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
        let Some(body) = (at + 8)
            .checked_add(length as usize)
            .and_then(|end| bytes.get(at + 8..end))
        else {
            return refuse("a chunk is cut short");
        };
        found.push((kind, body));
        at += 8 + body.len().next_multiple_of(4);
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

fn size(n: u64) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

fn array<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

type Matrix = [[f64; 4]; 4];

struct Transform {
    matrix: Matrix,
    normal: [[f64; 3]; 3],
    mirrored: bool,
}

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

fn normal_matrix(m: &Matrix) -> Result<([[f64; 3]; 3], bool)> {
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
    let inverse = std::array::from_fn(|r| std::array::from_fn(|c| cofactor(r, c) / det));
    Ok((inverse, det < 0.0))
}

struct Accessor<'a> {
    data: &'a [u8],
    stride: usize,
    count: usize,
    component: u64,
}

fn accessor<'a>(
    root: &Value,
    bin: &'a [u8],
    index: u64,
    kinds: &[&str],
    components: &[u64],
) -> Result<Accessor<'a>> {
    let Some(acc) = array(root, "accessors").get(size(index)) else {
        return refuse("an accessor does not exist");
    };
    if acc.get("sparse").is_some() {
        return refuse("sparse accessors are not read");
    }
    let kind = acc.get("type").and_then(Value::as_str).unwrap_or("");
    let length = match kind {
        "SCALAR" => 1,
        "VEC3" => 3,
        "VEC4" => 4,
        _ => 0,
    };
    if length == 0 || !kinds.contains(&kind) {
        return refuse(format!("an accessor is not {}", kinds.join(" or ")));
    }
    let component = acc
        .get("componentType")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    let bytes = match component {
        UNSIGNED_BYTE => 1,
        UNSIGNED_SHORT => 2,
        UNSIGNED_INT | FLOAT => 4,
        _ => 0,
    };
    if bytes == 0 || !components.contains(&component) {
        return refuse(format!(
            "an accessor's component type {component} is not read"
        ));
    }
    let width = length * bytes;
    let number = |v: &Value, key: &str| size(v.get(key).and_then(Value::as_u64).unwrap_or(0));
    let count = number(acc, "count");
    if count == 0 || count > bin.len() / width {
        return refuse("an accessor reaches outside its buffer");
    }
    let Some(view) = acc
        .get("bufferView")
        .and_then(Value::as_u64)
        .and_then(|v| array(root, "bufferViews").get(size(v)))
    else {
        return refuse("an accessor has no buffer view");
    };
    if view.get("buffer").and_then(Value::as_u64).unwrap_or(0) != 0 {
        return refuse("a buffer view names a buffer that is not read");
    }
    let stride = match number(view, "byteStride") {
        0 => width,
        s if s >= width => s,
        _ => return refuse("a buffer view's stride is shorter than its element"),
    };
    let offset = number(view, "byteOffset").checked_add(number(acc, "byteOffset"));
    let end = offset.and_then(|o| {
        stride
            .checked_mul(count - 1)?
            .checked_add(width)?
            .checked_add(o)
    });
    let view_end = number(view, "byteOffset").checked_add(number(view, "byteLength"));
    let (Some(offset), Some(end), Some(view_end)) = (offset, end, view_end) else {
        return refuse("an accessor reaches outside its buffer");
    };
    if end > view_end || end > bin.len() {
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
            UNSIGNED_BYTE => u32::from(self.data[at]),
            UNSIGNED_SHORT => u32::from(u16::from_le_bytes([self.data[at], self.data[at + 1]])),
            _ => u32::from_le_bytes(std::array::from_fn(|k| self.data[at + k])),
        }
    }

    fn rgb(&self, i: usize) -> [f64; 3] {
        let at = i * self.stride;
        std::array::from_fn(|k| match self.component {
            UNSIGNED_BYTE => f64::from(self.data[at + k]) / 255.0,
            UNSIGNED_SHORT => {
                let b = &self.data[at + k * 2..at + k * 2 + 2];
                f64::from(u16::from_le_bytes([b[0], b[1]])) / 65535.0
            }
            _ => {
                let b = &self.data[at + k * 4..at + k * 4 + 4];
                f64::from(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            }
        })
    }
}

fn read_primitive(
    root: &Value,
    bin: &[u8],
    primitive: &Value,
    transform: &Transform,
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
    let mut shade = None;
    for (name, index) in attributes {
        match name.as_str() {
            "POSITION" => position = index.as_u64(),
            "NORMAL" => normal = index.as_u64(),
            "COLOR_0" => shade = index.as_u64(),
            n if n.starts_with("TEXCOORD_") => {}
            n => return refuse(format!("attribute {n} is not read")),
        }
    }
    let (Some(position), Some(normal)) = (position, normal) else {
        return refuse("a primitive needs POSITION and NORMAL");
    };
    let positions = accessor(root, bin, position, &["VEC3"], &[FLOAT])?;
    let normals = accessor(root, bin, normal, &["VEC3"], &[FLOAT])?;
    if positions.count != normals.count {
        return refuse("POSITION and NORMAL differ in count");
    }
    let shades = shade
        .map(|s| {
            accessor(
                root,
                bin,
                s,
                &["VEC3", "VEC4"],
                &[FLOAT, UNSIGNED_BYTE, UNSIGNED_SHORT],
            )
        })
        .transpose()?;
    if shades.as_ref().is_some_and(|s| s.count != positions.count) {
        return refuse("POSITION and COLOR_0 differ in count");
    }
    let Some(indices) = primitive.get("indices").and_then(Value::as_u64) else {
        return refuse("a primitive needs indices");
    };
    let indices = accessor(
        root,
        bin,
        indices,
        &["SCALAR"],
        &[UNSIGNED_BYTE, UNSIGNED_SHORT, UNSIGNED_INT],
    )?;
    if indices.count % 3 != 0 {
        return refuse("indices are not whole triangles");
    }

    let factor = base_colour(root, primitive)?;
    let flat = encode(factor, srgb);
    let base = data.vertices.len();
    if base + positions.count > MAX_VERTICES {
        return refuse(format!("more than {MAX_VERTICES} vertices"));
    }
    let (matrix, normal_matrix) = (&transform.matrix, &transform.normal);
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
            colour: match &shades {
                Some(shades) => {
                    let shade = shades.rgb(i);
                    encode(std::array::from_fn(|k| factor[k] * shade[k]), srgb)
                }
                None => flat,
            },
        });
    }
    let first = data.indices.len();
    for i in 0..indices.count {
        let index = indices.index(i) as usize;
        if index >= positions.count {
            return refuse("an index reaches past its vertices");
        }
        data.indices.push((base + index) as u16);
    }
    if transform.mirrored {
        for triangle in data.indices[first..].as_chunks_mut::<3>().0 {
            triangle.swap(1, 2);
        }
    }
    Ok(())
}

fn base_colour(root: &Value, primitive: &Value) -> Result<[f64; 3]> {
    let mut factor = [1.0; 4];
    if let Some(index) = primitive.get("material").and_then(Value::as_u64) {
        let Some(material) = array(root, "materials").get(size(index)) else {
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
    Ok([factor[0], factor[1], factor[2]])
}

fn encode(linear: [f64; 3], srgb: bool) -> [u8; 4] {
    let channel = |c: f64| {
        let c = c.clamp(0.0, 1.0);
        let c = match srgb {
            true => c,
            false if c <= 0.003_130_8 => c * 12.92,
            false => 1.055 * c.powf(1.0 / 2.4) - 0.055,
        };
        (c * 255.0).round() as u8
    };
    [
        channel(linear[0]),
        channel(linear[1]),
        channel(linear[2]),
        255,
    ]
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{BIN_CHUNK, JSON_CHUNK, MAGIC, read};

    fn glb(root: &Value, bin: &[u8]) -> Vec<u8> {
        let mut json = serde_json::to_vec(root).unwrap();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut bin = bin.to_vec();
        bin.resize(bin.len().next_multiple_of(4), 0);
        let total = 12 + 8 + json.len() + 8 + bin.len();
        let mut out = Vec::new();
        for word in [MAGIC, 2, total as u32, json.len() as u32, JSON_CHUNK] {
            out.extend(word.to_le_bytes());
        }
        out.extend(&json);
        for word in [bin.len() as u32, BIN_CHUNK] {
            out.extend(word.to_le_bytes());
        }
        out.extend(&bin);
        out
    }

    fn triangle() -> (Value, Vec<u8>) {
        let mut bin = Vec::new();
        for v in [[0.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]] {
            bin.extend(v.iter().flat_map(|c| c.to_le_bytes()));
        }
        for _ in 0..3 {
            bin.extend([0.0f32, 0.0, 1.0].iter().flat_map(|c| c.to_le_bytes()));
        }
        bin.extend([0u16, 1, 2].iter().flat_map(|i| i.to_le_bytes()));
        let root = json!({
            "asset": { "version": "2.0" },
            "buffers": [{ "byteLength": bin.len() }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 36 },
                { "buffer": 0, "byteOffset": 36, "byteLength": 36 },
                { "buffer": 0, "byteOffset": 72, "byteLength": 6 }
            ],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" },
                { "bufferView": 1, "componentType": 5126, "count": 3, "type": "VEC3" },
                { "bufferView": 2, "componentType": 5123, "count": 3, "type": "SCALAR" }
            ],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0, "NORMAL": 1 }, "indices": 2 }] }],
            "nodes": [{ "mesh": 0 }]
        });
        (root, bin)
    }

    #[test]
    fn hostile_files_are_refused() {
        let (root, bin) = triangle();
        assert!(read(&glb(&root, &bin), true).is_ok());

        let mut huge = root.clone();
        huge["accessors"][0]["count"] = json!(u64::MAX);
        assert!(read(&glb(&huge, &bin), true).is_err());

        let mut wrapping = root.clone();
        wrapping["bufferViews"][0]["byteOffset"] = json!(u64::MAX);
        wrapping["accessors"][0]["byteOffset"] = json!(1);
        assert!(read(&glb(&wrapping, &bin), true).is_err());

        let mut wide = root.clone();
        wide["bufferViews"][0]["byteStride"] = json!(u64::MAX);
        assert!(read(&glb(&wide, &bin), true).is_err());

        let mut oversized = glb(&root, &bin);
        let bin_at = oversized.len() - bin.len().next_multiple_of(4) - 8;
        oversized[bin_at..bin_at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(read(&oversized, true).is_err());
    }

    #[test]
    fn vertex_colours_are_read_in_the_gltf_forms_and_nothing_else() {
        // Pins which COLOR_0 forms the reader takes, so a tree file that would draw wrongly is refused instead.
        let with = |kind: &str, component: u64, count: usize, colours: &[u8]| {
            let (mut root, mut bin) = triangle();
            bin.resize(80, 0);
            bin.extend_from_slice(colours);
            root["buffers"][0]["byteLength"] = json!(bin.len());
            root["bufferViews"]
                .as_array_mut()
                .unwrap()
                .push(json!({ "buffer": 0, "byteOffset": 80, "byteLength": colours.len() }));
            root["accessors"].as_array_mut().unwrap().push(
                json!({ "bufferView": 3, "componentType": component, "count": count, "type": kind }),
            );
            root["meshes"][0]["primitives"][0]["attributes"]["COLOR_0"] = json!(3);
            read(&glb(&root, &bin), true).map(|m| {
                m.vertices
                    .iter()
                    .map(|v| v.colour)
                    .collect::<Vec<[u8; 4]>>()
            })
        };
        let shorts = |v: &[u16]| v.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>();
        let floats = |v: &[f32]| v.iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>();
        let u8_rgb = [255, 0, 0, 0, 128, 255, 10, 20, 30];
        let u16_rgba = shorts(&[
            65_535, 0, 0, 7, 0, 25_700, 65_535, 0, 2_570, 5_140, 7_710, 9,
        ]);
        let f32_rgb = floats(&[1.0, 0.5, 0.0, 0.25, 2.0, -1.0, 0.0, 0.0, 1.0]);
        assert_eq!(
            with("VEC3", 5121, 3, &u8_rgb).unwrap(),
            [[255, 0, 0, 255], [0, 128, 255, 255], [10, 20, 30, 255]]
        );
        assert_eq!(
            with("VEC4", 5123, 3, &u16_rgba).unwrap(),
            [[255, 0, 0, 255], [0, 100, 255, 255], [10, 20, 30, 255]]
        );
        assert_eq!(
            with("VEC3", 5126, 3, &f32_rgb).unwrap(),
            [[255, 128, 0, 255], [64, 255, 0, 255], [0, 0, 255, 255]]
        );
        assert!(with("VEC2", 5121, 3, &u8_rgb).is_err(), "VEC2");
        assert!(with("VEC3", 5120, 3, &u8_rgb).is_err(), "signed bytes");
        assert!(
            with("VEC3", 5122, 3, &shorts(&[0; 9])).is_err(),
            "signed shorts"
        );
        assert!(
            with("VEC3", 5121, 2, &u8_rgb).is_err(),
            "a count unlike POSITION's"
        );

        let (root, bin) = triangle();
        let plain = read(&glb(&root, &bin), true).unwrap();
        let vertices: Vec<_> = plain
            .vertices
            .iter()
            .map(|v| (v.position, v.normal, v.colour))
            .collect();
        let up = [0, 0, 127, 0];
        assert_eq!(
            vertices,
            [
                ([0.0, 0.0, 0.0], up, [255; 4]),
                ([1.0, 0.0, 0.0], up, [255; 4]),
                ([0.0, 1.0, 0.0], up, [255; 4]),
            ]
        );
    }
}
