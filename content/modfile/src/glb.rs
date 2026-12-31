//! glTF 2.0 binary (`.glb`), written and read by the game's own code: nodes with matrices and extras, meshes whose
//! primitives share one set of vertices, any named vertex attribute (the game's own start with `_GTL_`), triangles and
//! lines, materials, and images by file name or inside the file.
//!
//! The writer is fixed: the same [`Glb`] gives the same bytes. The reader takes what Blender writes back
//! (vertices split a primitive, strips and fans, lines as `LINES`, move / turn / scale in place of a matrix,
//! images embedded) and refuses what would change the meaning of a file (compressed meshes, sparse accessors, a
//! buffer outside the file) with a line a player can act on. Every count is checked against the bytes that are
//! really there before memory is taken, and no index is trusted.

use serde_json::Value;

mod accessor;
mod read;
mod write;

pub use read::read;

/// The deepest node tree.
pub(crate) const MAX_DEPTH: usize = 64;

/// How a primitive's indices are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Three indices a triangle (strips and fans are read into this).
    Triangles,
    /// Two indices an edge.
    Lines,
    /// One index a point of a line that runs through them in order.
    LineStrip,
}

/// One vertex attribute: `comps` numbers a vertex.
#[derive(Clone, Debug, PartialEq)]
pub struct Attr {
    /// glTF's name (`POSITION`, `NORMAL`, `TEXCOORD_0`, `COLOR_0`, `_GTL_V`).
    pub name: String,
    /// Numbers a vertex (1 to 4).
    pub comps: usize,
    /// The numbers, vertex after vertex.
    pub data: Vec<f32>,
    /// Written as bytes that stand for 0..1 (a color stored as bytes: `data` is each byte / 255). Read: whether
    /// the file held it so.
    pub bytes: bool,
}

/// A set of vertices: attributes of one length. Primitives name one by index, so those of one mesh can share it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Verts {
    /// How many vertices.
    pub count: usize,
    /// The attributes; `POSITION` is among them.
    pub attrs: Vec<Attr>,
}

impl Verts {
    /// The attribute named `name`.
    pub fn attr(&self, name: &str) -> Option<&Attr> {
        self.attrs.iter().find(|a| a.name == name)
    }

    /// Adds an attribute of `comps` numbers a vertex.
    pub(crate) fn push(&mut self, name: &str, comps: usize, data: Vec<f32>) {
        self.attrs.push(Attr {
            name: name.to_string(),
            comps,
            data,
            bytes: false,
        });
    }
}

/// A primitive: indices into a vertex set, under one material.
#[derive(Clone, Debug, PartialEq)]
pub struct Prim {
    /// Triangles or lines.
    pub mode: Mode,
    /// Which vertex set of [`Glb::verts`].
    pub verts: usize,
    /// The indices.
    pub indices: Vec<u32>,
    /// Which material of [`Glb::materials`].
    pub material: Option<usize>,
}

/// A mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    /// Its name.
    pub name: String,
    /// Its primitives.
    pub prims: Vec<Prim>,
    /// Its `extras` (Null: none).
    pub extras: Value,
}

/// A node.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Its name.
    pub name: String,
    /// Its own matrix, column-major (glTF's order), relative to its parent.
    pub matrix: [f64; 16],
    /// Its mesh.
    pub mesh: Option<usize>,
    /// Its children.
    pub children: Vec<usize>,
    /// Its `extras` (Null: none).
    pub extras: Value,
}

/// The matrix that changes nothing.
pub(crate) const IDENTITY: [f64; 16] = [
    1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
];

impl Node {
    /// A node named `name` with no mesh, no children and no move.
    pub(crate) fn new(name: &str) -> Node {
        Node {
            name: name.to_string(),
            matrix: IDENTITY,
            mesh: None,
            children: Vec::new(),
            extras: Value::Null,
        }
    }
}

/// glTF's alpha mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AlphaMode {
    /// Solid.
    Opaque,
    /// Cut out under the cutoff.
    Mask(f64),
    /// Blended.
    Blend,
}

/// A material.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    /// Its name.
    pub name: String,
    /// `baseColorFactor`.
    pub base_color: [f64; 4],
    /// Its base color picture: an image of [`Glb::images`].
    pub image: Option<usize>,
    /// The picture is shown in whole texels (`magFilter` NEAREST).
    pub nearest: bool,
    /// glTF's wrap codes for S and T (10497 repeat, 33071 clamp, 33648 mirror).
    pub wrap: [u32; 2],
    /// The alpha mode.
    pub alpha: AlphaMode,
    /// Drawn from both sides.
    pub double_sided: bool,
    /// `emissiveFactor`.
    pub emissive: [f64; 3],
    /// Its `extras` (Null: none).
    pub extras: Value,
}

impl Material {
    /// A solid white material named `name`.
    pub(crate) fn new(name: &str) -> Material {
        Material {
            name: name.to_string(),
            base_color: [1.0; 4],
            image: None,
            nearest: false,
            wrap: [10497; 2],
            alpha: AlphaMode::Opaque,
            double_sided: false,
            emissive: [0.0; 3],
            extras: Value::Null,
        }
    }
}

/// An image: a file beside the `.glb`, or a PNG inside it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Image {
    /// Its name.
    pub name: String,
    /// The file, relative to the `.glb`, with `/` (as this writer puts it).
    pub uri: Option<String>,
    /// The picture's bytes when it is inside the file (what Blender may write).
    pub bytes: Option<Vec<u8>>,
}

/// A whole file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Glb {
    /// `asset.extras` (Null: none).
    pub extras: Value,
    /// The nodes.
    pub nodes: Vec<Node>,
    /// The scene's root nodes.
    pub roots: Vec<usize>,
    /// The meshes.
    pub meshes: Vec<Mesh>,
    /// The vertex sets the primitives name.
    pub verts: Vec<Verts>,
    /// The materials.
    pub materials: Vec<Material>,
    /// The images.
    pub images: Vec<Image>,
}

impl Glb {
    /// Each node's matrix in the scene (its own under its parents'), by node; a node no root reaches keeps its own.
    pub fn world(&self) -> Vec<[f64; 16]> {
        let mut w: Vec<[f64; 16]> = self.nodes.iter().map(|n| n.matrix).collect();
        let mut seen = vec![false; self.nodes.len()];
        let mut stack: Vec<(usize, [f64; 16], usize)> = self.roots.iter().map(|r| (*r, IDENTITY, 0)).collect();
        while let Some((i, parent, depth)) = stack.pop() {
            let Some(n) = self.nodes.get(i) else { continue };
            if seen[i] || depth > MAX_DEPTH {
                continue;
            }
            seen[i] = true;
            w[i] = mat_mul(&parent, &n.matrix);
            for c in &n.children {
                stack.push((*c, w[i], depth + 1));
            }
        }
        w
    }
}

/// `a` times `b` (column-major).
pub(crate) fn mat_mul(a: &[f64; 16], b: &[f64; 16]) -> [f64; 16] {
    let mut m = [0.0; 16];
    for c in 0..4 {
        for r in 0..4 {
            m[c * 4 + r] = (0..4).map(|k| a[k * 4 + r] * b[c * 4 + k]).sum();
        }
    }
    m
}

#[cfg(test)]
mod tests;
