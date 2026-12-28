// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{Serialized, Typed};

/// The layouts of the objects that this file makes, with the fields that a reader needs, as a text that `Trees::supply` reads.
/// The hash of each is its class, sixteen times.
pub const MODEL: &str = "43 2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b2b Mesh
  m_Name: string
    Array: Array, aligned
      size: int
      data: char
  m_SubMeshes: vector
    Array: Array, aligned
      size: int
      data: SubMesh, version 2
        firstByte: unsigned int
        indexCount: unsigned int
        topology: int
        baseVertex: unsigned int
        firstVertex: unsigned int
        vertexCount: unsigned int
  m_Shapes: BlendShapeData
    vertices: vector
      Array: Array, aligned
        size: int
        data: BlendShapeVertex
          vertex: Vector3f
            x: float
            y: float
            z: float
          normal: Vector3f
            x: float
            y: float
            z: float
          tangent: Vector3f
            x: float
            y: float
            z: float
          index: unsigned int
    shapes: vector
      Array: Array, aligned
        size: int
        data: MeshBlendShape
          firstVertex: unsigned int
          vertexCount: unsigned int
          hasNormals: bool
          hasTangents: bool, aligned
    channels: vector
      Array: Array, aligned
        size: int
        data: MeshBlendShapeChannel
          name: string
            Array: Array, aligned
              size: int
              data: char
          nameHash: unsigned int
          frameIndex: int
          frameCount: int
    fullWeights: vector
      Array: Array, aligned
        size: int
        data: float
  m_BindPose: vector
    Array: Array, aligned
      size: int
      data: Matrix4x4f
        e00: float
        e01: float
        e02: float
        e03: float
        e10: float
        e11: float
        e12: float
        e13: float
        e20: float
        e21: float
        e22: float
        e23: float
        e30: float
        e31: float
        e32: float
        e33: float
  m_BoneNameHashes: vector
    Array: Array, aligned
      size: int
      data: unsigned int
  m_RootBoneNameHash: unsigned int
  m_VariableBoneCountWeights: VariableBoneCountWeights
    m_Data: vector
      Array: Array, aligned
        size: int
        data: unsigned int
  m_IndexFormat: int
  m_IndexBuffer: vector
    Array: Array, aligned
      size: int
      data: UInt8
  m_VertexData: VertexData, version 3, aligned
    m_VertexCount: unsigned int
    m_Channels: vector
      Array: Array, aligned
        size: int
        data: ChannelInfo
          stream: UInt8
          offset: UInt8
          format: UInt8
          dimension: UInt8
    m_DataSize: TypelessData, array, aligned
      size: int
      data: UInt8
  m_CompressedMesh: CompressedMesh
    m_Vertices: PackedBitVector
      m_NumItems: unsigned int
  m_StreamData: StreamingInfo
    offset: unsigned int
    size: unsigned int
    path: string
      Array: Array, aligned
        size: int
        data: char
137 89898989898989898989898989898989 SkinnedMeshRenderer
  m_GameObject: PPtr<GameObject>
    m_FileID: int
    m_PathID: SInt64
  m_Materials: vector
    Array: Array, aligned
      size: int
      data: PPtr<Material>
        m_FileID: int
        m_PathID: SInt64
  m_Mesh: PPtr<Mesh>
    m_FileID: int
    m_PathID: SInt64
  m_Bones: vector
    Array: Array, aligned
      size: int
      data: PPtr<Transform>
        m_FileID: int
        m_PathID: SInt64
  m_RootBone: PPtr<Transform>
    m_FileID: int
    m_PathID: SInt64
4 04040404040404040404040404040404 Transform
  m_GameObject: PPtr<GameObject>
    m_FileID: int
    m_PathID: SInt64
  m_LocalRotation: Quaternionf
    x: float
    y: float
    z: float
    w: float
  m_LocalPosition: Vector3f
    x: float
    y: float
    z: float
  m_LocalScale: Vector3f
    x: float
    y: float
    z: float
  m_Father: PPtr<Transform>
    m_FileID: int
    m_PathID: SInt64
28 1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c1c Texture2D
  m_Name: string
    Array: Array, aligned
      size: int
      data: char
  m_Width: int
  m_Height: int
  m_TextureFormat: int
  m_MipCount: int
  m_ImageCount: int
  m_ColorSpace: int
  m_PlatformBlob: vector
    Array: Array, aligned
      size: int
      data: UInt8
  image data: TypelessData, array, aligned
    size: int
    data: UInt8
  m_StreamData: StreamingInfo
    offset: unsigned int
    size: unsigned int
    path: string
      Array: Array, aligned
        size: int
        data: char
21 15151515151515151515151515151515 Material
  m_Name: string
    Array: Array, aligned
      size: int
      data: char
  m_Shader: PPtr<Shader>
    m_FileID: int
    m_PathID: SInt64
  m_ShaderKeywords: string
    Array: Array, aligned
      size: int
      data: char
  m_CustomRenderQueue: int
  m_SavedProperties: UnityPropertySheet
    m_TexEnvs: map
      Array: Array
        size: int
        data: pair
          first: string
            Array: Array, aligned
              size: int
              data: char
          second: UnityTexEnv
            m_Texture: PPtr<Texture>
              m_FileID: int
              m_PathID: SInt64
            m_Scale: Vector2f
              x: float
              y: float
            m_Offset: Vector2f
              x: float
              y: float
    m_Floats: map
      Array: Array
        size: int
        data: pair
          first: string
            Array: Array, aligned
              size: int
              data: char
          second: float
    m_Ints: map
      Array: Array
        size: int
        data: pair
          first: string
            Array: Array, aligned
              size: int
              data: char
          second: int
    m_Colors: map
      Array: Array
        size: int
        data: pair
          first: string
            Array: Array, aligned
              size: int
              data: char
          second: ColorRGBA
            r: float
            g: float
            b: float
            a: float
48 30303030303030303030303030303030 Shader
  m_Name: string
    Array: Array, aligned
      size: int
      data: char
  m_ParsedForm: SerializedShader
    m_Name: string
      Array: Array, aligned
        size: int
        data: char
1 01010101010101010101010101010101 GameObject
  m_Name: string
    Array: Array, aligned
      size: int
      data: char
";

/// A mesh, class 43.
#[derive(Clone, Debug, Default)]
pub struct MadeMesh {
    /// The first byte, the number of indices, the topology, the base vertex, the first vertex and the number of vertices of
    /// each section.
    pub sections: Vec<[u32; 6]>,
    /// Each vertex that a frame moves: nine offsets and its number.
    pub moved: Vec<([f32; 9], u32)>,
    /// The first moved vertex and their number, and the weight, of each frame.
    pub frames: Vec<(u32, u32, f32)>,
    /// The name, the first frame and the number of frames of each blend shape.
    pub shapes: Vec<(&'static str, u32, u32)>,
    /// The bind pose of each bone.
    pub bind_poses: Vec<[f32; 16]>,
    /// The hash of each bone's path.
    pub bones: Vec<u32>,
    /// The words of the weights of more than four bones a vertex.
    pub more: Vec<u32>,
    /// Whether an index takes four bytes.
    pub wide: bool,
    /// The index buffer.
    pub indices: Vec<u8>,
    /// The number of vertices.
    pub vertices: u32,
    /// The stream, the offset, the format and the dimension of each channel.
    pub channels: Vec<[u8; 4]>,
    /// The vertices, if they lie in the mesh.
    pub data: Vec<u8>,
    /// The number of compressed vertices.
    pub compressed: u32,
    /// The offset, the size and the file of the vertices, if they lie elsewhere.
    pub stream: (u32, u32, &'static str),
}

/// A texture, class 28.
#[derive(Clone, Debug)]
pub struct MadeTexture {
    /// The width and height in pixels.
    pub size: (u32, u32),
    /// The number of its format.
    pub format: u32,
    /// The number of its levels.
    pub levels: u32,
    /// The number of its images.
    pub images: u32,
    /// The number of its colour space.
    pub space: u32,
    /// How a console lays out its pixels.
    pub console: Vec<u8>,
    /// Its pixels.
    pub data: Vec<u8>,
    /// The offset, the size and the file of the pixels, if they lie elsewhere.
    pub stream: (u32, u32, &'static str),
}

/// A material, class 21, of the shader numbered 48.
#[derive(Clone, Debug, Default)]
pub struct MadeMaterial {
    /// Its keywords, with spaces between them.
    pub keywords: &'static str,
    /// The number of its render queue.
    pub queue: i32,
    /// The name, the number of the texture, the scale and the offset of each texture.
    pub textures: Vec<(&'static str, i64, [f32; 4])>,
    /// The floats by their names.
    pub floats: Vec<(&'static str, f32)>,
    /// The whole numbers by their names.
    pub integers: Vec<(&'static str, i32)>,
    /// The colours by their names.
    pub colours: Vec<(&'static str, [f32; 4])>,
}

#[derive(Default)]
pub(crate) struct Out(pub(crate) Vec<u8>);

impl Out {
    pub(crate) fn put(&mut self, bytes: impl AsRef<[u8]>) -> &mut Out {
        self.0.extend(bytes.as_ref());
        self
    }

    pub(crate) fn word(&mut self, word: u32) -> &mut Out {
        self.put(word.to_le_bytes())
    }

    pub(crate) fn floats(&mut self, floats: &[f32]) -> &mut Out {
        floats.iter().for_each(|float| _ = self.put(float.to_le_bytes()));
        self
    }

    // An array of bytes, or a string.
    pub(crate) fn bytes(&mut self, bytes: impl AsRef<[u8]>) -> &mut Out {
        self.word(bytes.as_ref().len() as u32).put(bytes);
        self.0.resize(self.0.len().next_multiple_of(4), 0);
        self
    }

    pub(crate) fn array<T>(&mut self, all: &[T], put: impl Fn(&mut Out, &T)) -> &mut Out {
        self.word(all.len() as u32);
        all.iter().for_each(|one| put(self, one));
        self
    }

    // A reference to an object of the same file, or to none if `id` is 0.
    pub(crate) fn reference(&mut self, id: i64) -> &mut Out {
        self.word(0).put(id.to_le_bytes())
    }
}

impl MadeMesh {
    /// Returns the object's bytes. Its name is `Hat`.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.bytes("Hat").array(&self.sections, |out, section| section.iter().for_each(|&word| _ = out.word(word)));
        out.array(&self.moved, |out, (offsets, vertex)| _ = out.floats(offsets).word(*vertex));
        out.array(&self.frames, |out, &(first, count, _)| _ = out.word(first).word(count).put([1, 0, 0, 0]));
        out.array(&self.shapes, |out, &(name, first, count)| _ = out.bytes(name).word(name.len() as u32).word(first).word(count));
        out.array(&self.frames, |out, frame| _ = out.floats(&[frame.2]));
        out.array(&self.bind_poses, |out, pose| _ = out.floats(pose));
        out.array(&self.bones, |out, &hash| _ = out.word(hash)).word(7);
        out.array(&self.more, |out, &word| _ = out.word(word));
        out.word(self.wide.into()).bytes(&self.indices);
        out.word(self.vertices).array(&self.channels, |out, channel| _ = out.put(channel)).bytes(&self.data);
        out.word(self.compressed).word(self.stream.0).word(self.stream.1).bytes(self.stream.2);
        out.0
    }
}

impl Default for MadeTexture {
    fn default() -> Self {
        MadeTexture { size: (1, 1), format: 4, levels: 1, images: 1, space: 0, console: Vec::new(), data: Vec::new(), stream: (0, 0, "") }
    }
}

impl MadeTexture {
    /// Returns the object's bytes. Its name is `Felt`.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.bytes("Felt").word(self.size.0).word(self.size.1).word(self.format).word(self.levels);
        out.word(self.images).word(self.space).bytes(&self.console).bytes(&self.data);
        out.word(self.stream.0).word(self.stream.1).bytes(self.stream.2);
        out.0
    }
}

impl MadeMaterial {
    /// Returns the object's bytes. Its name is `Wool`.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Out::default();
        out.bytes("Wool").reference(48).bytes(self.keywords).word(self.queue as u32);
        out.array(&self.textures, |out, &(name, texture, place)| _ = out.bytes(name).reference(texture).floats(&place));
        out.array(&self.floats, |out, &(name, float)| _ = out.bytes(name).floats(&[float]));
        out.array(&self.integers, |out, &(name, number)| _ = out.bytes(name).word(number as u32));
        out.array(&self.colours, |out, (name, colour)| _ = out.bytes(name).floats(colour));
        out.0
    }
}

/// Returns a shader, class 48, which has its name only where the engine keeps the name that its author gave it.
pub fn shader(name: &str) -> Vec<u8> {
    let mut out = Out::default();
    out.bytes("").bytes(name);
    out.0
}

/// Returns a renderer, class 137, of the object numbered 1 and the mesh numbered `mesh`, with no material in its first section and number 21 in its
/// second. The number 0 is no object.
pub fn skinned_renderer(mesh: i64, bones: &[i64], root: i64) -> Vec<u8> {
    let mut out = Out::default();
    let references = |out: &mut Out, ids: &[i64]| _ = out.array(ids, |out, &id| _ = out.reference(id));
    out.reference(1);
    references(&mut out, &[0, 21]);
    out.reference(mesh);
    references(&mut out, bones);
    out.reference(root);
    out.0
}

/// Returns a transform, class 4, of the object numbered `owner`, in the transform numbered `father`, at that place.
pub fn transform(owner: i64, father: i64, place: [f32; 3]) -> Vec<u8> {
    let mut out = Out::default();
    out.reference(owner).floats(&[0.0, 0.0, 0.0, 1.0]).floats(&place).floats(&[1.0, 1.0, 2.0]).reference(father);
    out.0
}

/// Returns a file, without type trees, of transforms: each with its number, its name and the number of its father. Its object
/// has a number that is 100 larger, and lies at its number on the first axis.
pub fn scene(joints: &[(i64, &str, i64)]) -> Serialized {
    let kind = |class: i32| Typed { class, hash: [class as u8; 16], nodes: Vec::new() };
    let objects = joints.iter().flat_map(|&(id, name, father)| [(id, 0, transform(id + 100, father, [id as f32, 0.0, 0.0])), (id + 100, 1, game_object(name))]).collect();
    Serialized { trees: false, kinds: vec![kind(4), kind(1), kind(137), kind(43)], objects, ..Serialized::default() }
}

/// Returns an object of a scene, class 1.
pub fn game_object(name: &str) -> Vec<u8> {
    let mut out = Out::default();
    out.bytes(name);
    out.0
}
