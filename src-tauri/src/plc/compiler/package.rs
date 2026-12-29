//! Hash, export and import of the bytecode.

use super::*;

pub(super) fn hash_program(
    instructions: &[Instruction],
    version: &str,
    name: &str,
) -> Result<String, CompileError> {
    let payload = bincode::serialize(&(name, version, instructions))
        .map_err(|e| CompileError::Serialize(e.to_string()))?;
    Ok(hash_bytes(&payload))
}

pub(super) fn hash_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct BytecodePackage {
    pub(super) name: String,
    pub(super) version: String,
    pub(super) hash: String,
    pub(super) instructions: Vec<Instruction>,
    pub(super) debug_map: BTreeMap<String, usize>,
    source_json: String,
}

pub fn export_bytecode(program: &CompiledProgram) -> Result<Vec<u8>, CompileError> {
    let source_json = serde_json::to_string(&program.source)
        .map_err(|e| CompileError::Serialize(e.to_string()))?;
    let pkg = BytecodePackage {
        name: program.name.clone(),
        version: program.version.clone(),
        hash: program.hash.clone(),
        instructions: program.instructions.clone(),
        debug_map: program.debug_map.clone(),
        source_json,
    };
    bincode::serialize(&pkg).map_err(|e| CompileError::Serialize(e.to_string()))
}

/// Whether the instructions are those that the hash of the package was made of.
pub fn is_intact(program: &CompiledProgram) -> bool {
    let empty = program.instructions.is_empty() && program.hash == hash_bytes(b"empty");
    let hash = hash_program(&program.instructions, &program.version, &program.name);
    empty || hash.is_ok_and(|hash| hash == program.hash)
}

pub fn import_bytecode(data: &[u8]) -> Result<CompiledProgram, CompileError> {
    let pkg: BytecodePackage =
        bincode::deserialize(data).map_err(|e| CompileError::Serialize(e.to_string()))?;
    let source: LadderProgram = serde_json::from_str(&pkg.source_json)
        .map_err(|e| CompileError::Serialize(e.to_string()))?;
    Ok(CompiledProgram {
        name: pkg.name,
        version: pkg.version,
        hash: pkg.hash,
        instructions: pkg.instructions,
        debug_map: pkg.debug_map,
        source,
    })
}
