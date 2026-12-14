//! Reusable assemblies: a bay, stage or set of fins built once and used in any rocket, as a definition plus instances whose members
//! are ordinary parts (so mass, aerodynamics and every other reader see no difference).

mod edit;
pub(crate) mod fragment;
mod ops;
#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::format::{body_with_materials, read_body, read_container, write_container, FormatError, FormatVersion};
use crate::meta::{Meta, SaveInfo, Vendor};
use crate::rocket::{InsertError, InternalError, RadialError};
use crate::PartId;

pub use fragment::{Fragment, FragmentKind, Host};
pub use ops::{Fit, InstanceUpdate, Placed, Placement};

/// Identifies one use of an assembly in a document.
pub type InstanceId = u64;

/// The first eight bytes of a standalone assembly file ([`AssemblyDef::to_file`]); the version and layout are those of [`FORMAT`](crate::FORMAT).
pub const ASSEMBLY_MAGIC: &[u8; 8] = b"BOWSHASM";

/// The permanent identity of an assembly: 128 random bits as 32 lower-case hex digits, carried by every copy of the definition
/// so versions of one assembly can be told from different ones.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AssemblyId(String);

impl AssemblyId {
    /// A new identity from the operating system's random source; if it gives none the bytes come from the clock, a counter and the
    /// std hasher's per-process random keys.
    pub fn random() -> AssemblyId {
        let mut bytes = [0u8; 16];
        if getrandom::fill(&mut bytes).is_err() {
            bytes = fallback_bytes();
        }
        AssemblyId(bytes.iter().map(|b| format!("{b:02x}")).collect())
    }

    /// Reads an identity written by [`as_str`](Self::as_str): 32 hex digits (any case).
    pub fn parse(text: &str) -> Option<AssemblyId> {
        (text.len() == 32 && text.bytes().all(|b| b.is_ascii_hexdigit())).then(|| AssemblyId(text.to_ascii_lowercase()))
    }

    /// The 32 hex digits.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AssemblyId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<String> for AssemblyId {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        AssemblyId::parse(&text).ok_or_else(|| format!("'{text}' is not an assembly identity (32 hex digits)"))
    }
}

impl From<AssemblyId> for String {
    fn from(id: AssemblyId) -> String {
        id.0
    }
}

fn fallback_bytes() -> [u8; 16] {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let count = COUNTER.fetch_add(1, Ordering::Relaxed);
    let mut out = [0u8; 16];
    for half in out.chunks_mut(8) {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u128(nanos);
        hasher.write_u64(count);
        hasher.write_u32(std::process::id());
        half.copy_from_slice(&hasher.finish().to_le_bytes());
    }
    out
}

/// A reusable definition: identity, version, name and the fragment that is its content. Members are edited through it
/// (`to_rocket`/`from_rocket`/[`Rocket::update_assembly`]); a direct edit of a member lasts until the next update (the UI asks [`Rocket::is_member`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssemblyDef {
    /// Permanent identity, shared by every copy and every version.
    pub identity: AssemblyId,
    /// Bumped on every committed change of the definition; starts at 1.
    pub version: u32,
    /// The name shown on the shelf.
    pub name: String,
    /// What the assembly is made of.
    pub fragment: Fragment,
    /// Who publishes it, for an assembly sold as a part (an av-bay kit).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor: Option<Vendor>,
    /// What it is.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

impl AssemblyDef {
    /// Which kind of assembly this is (see [`FragmentKind`]).
    pub fn kind(&self) -> FragmentKind {
        self.fragment.kind()
    }

    /// The least format version that reads this definition (the rule of [`Rocket::requires`](crate::Rocket::requires)).
    pub fn requires(&self) -> FormatVersion {
        crate::format::required_by(self)
    }

    /// The definition as a standalone file: the container of [`crate::format`] with the magic `BOWSHASM` and the body
    /// `{"assembly": <AssemblyDef>, "materials": [...]}`.
    pub fn to_file(&self, save: &SaveInfo) -> Vec<u8> {
        let meta = Meta {
            written_with: save.app_version.to_string(),
            modified: save.now.to_string(),
            id: self.identity.as_str().to_string(),
            name: self.name.clone(),
            description: self.description.clone(),
            summary: save.summary.clone(),
            vendor: self.vendor.clone(),
            ..Meta::default()
        };
        write_container(ASSEMBLY_MAGIC, self.requires(), &meta, save.thumbnail, &body_with_materials("assembly", self))
    }

    /// [`to_file`](Self::to_file) with no app version, time, summary or thumbnail.
    pub fn to_bytes(&self) -> Vec<u8> {
        self.to_file(&SaveInfo::anonymous())
    }

    /// Loads a definition written by [`to_file`](Self::to_file) and checks it ([`Fragment::check`]); with the file's metadata and writer version.
    /// Fails with [`FormatError`]: `NotBowshock` (no assembly magic), `NeedsNewer`, `Corrupt` or `Invalid`.
    pub fn from_file(bytes: &[u8]) -> Result<(AssemblyDef, Meta, FormatVersion), FormatError> {
        let c = read_container(bytes, ASSEMBLY_MAGIC)?;
        let def: AssemblyDef = read_body(&c, "assembly")?;
        def.fragment.check().map_err(|e| FormatError::Invalid(e.to_string()))?;
        Ok((def, c.meta, c.version))
    }

    /// The definition of [`from_file`](Self::from_file); the errors are the same.
    pub fn from_bytes(bytes: &[u8]) -> Result<AssemblyDef, FormatError> {
        Self::from_file(bytes).map(|(def, ..)| def)
    }
}

/// One use of a definition in a document; instance ids come from the part id space, so they never equal a part id.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssemblyInstance {
    /// This use's id.
    pub id: InstanceId,
    /// The definition it is a use of.
    pub assembly: AssemblyId,
    /// The version of the definition the members were materialised from.
    pub version: u32,
    /// Each definition-local id of the fragment and the real id of the member in the rocket.
    pub members: BTreeMap<PartId, PartId>,
}

/// Why an assembly operation was refused. The document is unchanged when one is returned.
#[derive(Debug, PartialEq)]
pub enum AssemblyError {
    /// Nothing was selected.
    Empty,
    /// No part has this id.
    NoSuchPart(PartId),
    /// No airframe part has this id (a host).
    NoSuchHost(PartId),
    /// The part already belongs to an instance (assemblies do not nest and a member is in one instance only).
    AlreadyMember {
        /// The part.
        part: PartId,
        /// The instance it belongs to.
        instance: InstanceId,
    },
    /// The chosen airframe parts are not one unbroken run: `gap` lies between them and was not chosen.
    NotContiguous {
        /// An airframe part between the chosen ones that is not chosen.
        gap: PartId,
    },
    /// The chosen airframe parts are not in one stack (the core's, or the same pod's).
    AcrossStacks,
    /// A radial or internal part was chosen with airframe parts, but the part it is on or in was not.
    NotCarried(PartId),
    /// Radial parts and internal parts were chosen with no airframe part to hold them: an assembly is a stack, internal parts
    /// of one tube, or radial parts of one body.
    MixedClasses,
    /// The chosen internal (or radial) parts are on or in different host parts and no airframe part was chosen: choose the host
    /// tubes too, or one host's parts.
    DifferentHosts,
    /// No assembly has this identity.
    NoSuchAssembly(AssemblyId),
    /// No instance has this id.
    NoSuchInstance(InstanceId),
    /// An assembly with this identity is already in the document.
    Duplicate(AssemblyId),
    /// The definition cannot be removed while it has instances.
    InUse {
        /// How many instances use it.
        instances: usize,
    },
    /// The definition is not newer than the stored one.
    NotNewer {
        /// The stored version.
        stored: u32,
        /// The version offered.
        offered: u32,
    },
    /// The new definition is of another kind than the stored one (a stack cannot become an internal assembly in place).
    KindChanged {
        /// The stored kind.
        from: FragmentKind,
        /// The offered kind.
        to: FragmentKind,
    },
    /// The placement is for another kind of assembly.
    WrongTarget {
        /// The kind the assembly is of.
        expected: FragmentKind,
    },
    /// The assembly is longer than the host's length (or the room left on it).
    TooLong {
        /// The length the assembly needs.
        needs: f64,
        /// The length the host has.
        available: f64,
    },
    /// A pod does not nest: it cannot go on a pod's part or into a pod's stack.
    PodInPod,
    /// Moving between the core and a pod (or between pods) is refused, as it is for single parts.
    AcrossPods,
    /// A member of the instance is missing from the rocket (a damaged instance): detach it.
    BrokenInstance(InstanceId),
    /// The stack rules refused the insertion.
    Insert(InsertError),
    /// The radial part could not be placed.
    Radial(RadialError),
    /// The internal part could not be placed.
    Internal(InternalError),
    /// The fragment is not a well-formed definition.
    Invalid(String),
}

impl fmt::Display for AssemblyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssemblyError::Empty => f.write_str("nothing is selected"),
            AssemblyError::NoSuchPart(id) => write!(f, "part {id} is not in the rocket"),
            AssemblyError::NoSuchHost(id) => write!(f, "part {id} is not an airframe part to put the assembly on or in"),
            AssemblyError::AlreadyMember { part, instance } => write!(f, "part {part} already belongs to assembly use {instance}"),
            AssemblyError::NotContiguous { gap } => {
                write!(f, "the airframe parts are not next to each other: part {gap} lies between them and is not selected")
            }
            AssemblyError::AcrossStacks => f.write_str("the airframe parts are not in one stack (the rocket's or one pod's)"),
            AssemblyError::NotCarried(id) => write!(f, "part {id} is on or in an airframe part that is not selected"),
            AssemblyError::MixedClasses => f.write_str("radial and internal parts need an airframe part selected with them, or must be grouped separately"),
            AssemblyError::DifferentHosts => f.write_str("the parts are on or in different host parts and no airframe part is selected"),
            AssemblyError::NoSuchAssembly(id) => write!(f, "no assembly {id} in this document"),
            AssemblyError::NoSuchInstance(id) => write!(f, "no assembly use {id}"),
            AssemblyError::Duplicate(id) => write!(f, "assembly {id} is already in this document"),
            AssemblyError::InUse { instances } => write!(f, "the assembly is used {instances} time(s) in this rocket"),
            AssemblyError::NotNewer { stored, offered } => write!(f, "version {offered} is not newer than the stored version {stored}"),
            AssemblyError::KindChanged { from, to } => write!(f, "the assembly cannot change from {from:?} to {to:?} in place"),
            AssemblyError::WrongTarget { expected } => write!(f, "this assembly is of kind {expected:?} and goes elsewhere"),
            AssemblyError::TooLong { needs, available } => write!(f, "the assembly needs {needs:.4} m and the host has {available:.4} m"),
            AssemblyError::PodInPod => f.write_str("a pod cannot go on or in another pod"),
            AssemblyError::AcrossPods => f.write_str("an assembly cannot move between the rocket and a pod, or between pods"),
            AssemblyError::BrokenInstance(id) => write!(f, "assembly use {id} has lost a member"),
            AssemblyError::Insert(e) => e.fmt(f),
            AssemblyError::Radial(e) => e.fmt(f),
            AssemblyError::Internal(e) => e.fmt(f),
            AssemblyError::Invalid(why) => write!(f, "not a well-formed assembly: {why}"),
        }
    }
}

impl std::error::Error for AssemblyError {}
