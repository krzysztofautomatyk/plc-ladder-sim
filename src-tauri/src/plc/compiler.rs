//! =============================================================================
//! Ladder AST → bytecode compiler.
//! Elements: NO/NC, coils, TON/TOF/RTO/TP, CTU/CTD/CTUD, MOVE, CONV, compare, math.
//! Parallel OR branches: or_branches merge then series `elements` continue.
//! =============================================================================

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

mod address;
mod bytecode;
mod demo;
mod lower;
mod numbers;
mod operands;
mod package;
mod program;

pub use address::*;
pub use bytecode::*;
pub use demo::*;
use lower::*;
pub use numbers::*;
pub use operands::*;
pub use package::*;
pub use program::*;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::btree_map::{BTreeMap, Entry};

#[derive(Debug, thiserror::Error)]
pub enum CompileError {
    #[error("rung {0}: empty (no elements and no OR branches)")]
    EmptyRung(String),
    #[error("rung {0}: invalid element: {1}")]
    InvalidElement(String, String),
    // The messages below start with the fault itself, because the message bar
    // shows only the beginning. `network` is the number in the diagram header.
    #[error(
        "bit address {address} used as word: network {network}, element {element} ({operand})"
    )]
    BitAddressAsWord {
        address: String,
        network: usize,
        element: String,
        operand: &'static str,
    },
    #[error(
        "{pool}{number} used twice: network {network}, element {element} \
         (first: network {first_network}, element {first_element})"
    )]
    DuplicateInstance {
        pool: &'static str,
        number: u16,
        network: usize,
        element: String,
        first_network: usize,
        first_element: String,
    },
    #[error(
        "{address} cannot hold a 32-bit number: network {network}, element {element} \
         ({operand}); use two registers of R, MR or IW"
    )]
    NotTwoWords {
        address: String,
        network: usize,
        element: String,
        operand: &'static str,
    },
    #[error("constant {value} cannot be {operand}: network {network}, element {element}")]
    ConstantMisused {
        value: u16,
        network: usize,
        element: String,
        operand: &'static str,
    },
    #[error("{address} cannot be written: network {network}, element {element}; {reason}")]
    NotWritable {
        address: String,
        network: usize,
        element: String,
        reason: &'static str,
    },
    #[error(
        "a coil inside a parallel branch: network {network}, element {element}; \
         coils stand at the end of the network"
    )]
    CoilInBranch { network: usize, element: String },
    #[error("serialization failed: {0}")]
    Serialize(String),
}

/// Compile ladder AST to bytecode with content hash for traceability.
pub fn compile(program: LadderProgram) -> Result<CompiledProgram, CompileError> {
    if program.rungs.is_empty() {
        let hash = hash_bytes(b"empty");
        return Ok(CompiledProgram {
            name: program.name.clone(),
            version: program.version.clone(),
            hash,
            instructions: Vec::new(),
            debug_map: BTreeMap::new(),
            source: program,
        });
    }

    let mut instructions = Vec::new();
    let mut debug_map = BTreeMap::new();
    let mut context = CompileContext::default();

    // Counted before the disabled networks are skipped, as the diagram does.
    for (network, rung) in program.rungs.iter().enumerate() {
        if !rung.enabled {
            continue;
        }
        context.network = network;
        let has_or = !rung.or_branches.is_empty();
        if !has_or && rung.elements.is_empty() {
            return Err(CompileError::EmptyRung(rung.id.clone()));
        }

        if has_or {
            instructions.push(Instruction::OrBegin);
            for (bi, branch) in rung.or_branches.iter().enumerate() {
                if bi > 0 {
                    instructions.push(Instruction::OrAlt);
                }
                if branch.is_empty() {
                    return Err(CompileError::InvalidElement(
                        rung.id.clone(),
                        format!("empty OR branch {bi}"),
                    ));
                }
                check_branch(network, branch)?;
                compile_elements(branch, &mut context, &mut instructions, &mut debug_map)?;
            }
            instructions.push(Instruction::OrEnd);
        }

        compile_elements(
            &rung.elements,
            &mut context,
            &mut instructions,
            &mut debug_map,
        )?;

        instructions.push(Instruction::EndRung {
            rung_id: rung.id.clone(),
        });
    }

    let hash = hash_program(&instructions, &program.version, &program.name)?;

    Ok(CompiledProgram {
        name: program.name.clone(),
        version: program.version.clone(),
        hash,
        instructions,
        debug_map,
        source: program,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests;
