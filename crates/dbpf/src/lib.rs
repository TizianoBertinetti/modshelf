//! Lectura y escritura de archivos `.package` de Los Sims 4 (formato DBPF 2.1).
//!
//! Un `.package` tiene tres partes:
//! - una cabecera de 96 bytes (firma `DBPF`, versión, dónde está el índice);
//! - los datos de cada recurso, uno detrás de otro;
//! - un índice con una entrada por recurso: clave TGI, posición, tamaño y compresión.
//!
//! [`Package`] lee la cabecera y el índice y carga los recursos bajo demanda, así que
//! abrir un archivo de cientos de MB es instantáneo. [`PackageWriter`] arma un
//! `.package` nuevo copiando los bytes ya comprimidos, sin recomprimir.

mod casp;
mod compression;
mod error;
mod geom;
mod texture;
mod lrle;
mod rig;
mod bond;
mod dmap;
mod model;
mod tone;
mod key;
mod package;
mod stbl;
mod types;
mod writer;

pub use casp::{age_gender_labels, body_type_name, parse_casp, CasLod, CasPart, CaspError, PARM_ALLOW_LIVE_RANDOM, PARM_ALLOW_RANDOM, CASP_TYPE, CAS_THUMB_TYPE, GEOM_TYPE};
pub use geom::{geom_triangles, parse_geom, GeomError, Mesh};
pub use lrle::{decode_lrle, LRLE_TYPE};
pub use bond::{parse_bond, parse_smod, BoneDelta, SimModifier, BOND_TYPE, DMAP_TYPE, SMOD_TYPE};
pub use dmap::{parse_dmap, DeformerMap};
pub use model::{fnv32, object_meshes, object_states, parse_rcol, ObjectMesh, Rcol, Ref, MLOD_TYPE, MODL_TYPE};
pub use rig::{axis_angle, parse_rig, qmul, qrot, Bone, Quat, Rig, Vec3, RIG_TYPE};
pub use tone::{parse_tone, Tone, TONE_TYPE};
pub use texture::{decode_texture, downscale, encode_png, texture_refs, Image, TextureError, IMG_TYPE, RLE2_TYPE};
pub use compression::{decompress, Compression};
pub use error::{Error, Result};
pub use key::ResourceKey;
pub use package::{IndexEntry, Package};
pub use stbl::{parse_stbl, STBL_TYPE};
pub use types::{type_by_tag, type_info, TypeInfo};
pub use writer::{copy_filtered, PackageWriter, RawResource, StreamWriter};
