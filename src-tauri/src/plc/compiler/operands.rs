//! Which addresses an instruction takes, and how they are shown.

use super::*;
use crate::plc::memory::{BLOCK_BANK, TIMER_HR_BASE};
use crate::plc::notation::{format_address, is_bit_area};

/// (area, word/bit index, optional bit 0–15 inside holding/input word)
pub type BitRef = (MemArea, u16, Option<u8>);

pub(super) fn bit_ref(a: &Address) -> BitRef {
    (a.area, a.index, a.bit)
}

/// A bit address written the way the editor shows it: R1.3, MR1.3, IW4.2.
fn bit_address_label(area: MemArea, index: u16, bit: u8) -> String {
    let prefix = match area {
        MemArea::Coil => "Q",
        MemArea::Discrete => "I",
        MemArea::Holding => "R",
        MemArea::InputReg => "IW",
        MemArea::MemoryBit => "M",
        MemArea::MemoryWord => "MR",
        MemArea::Constant => "",
    };
    format!("{prefix}{index}.{bit}")
}

/// Operand of MOVE, MATH or CMP. These work on whole words, so a bit number is
/// an error: dropping it would overwrite or compare the other fifteen bits.
pub(super) fn word_ref(
    network: usize,
    element: &str,
    operand: &'static str,
    a: &Address,
) -> Result<(MemArea, u16), CompileError> {
    match a.bit {
        None => Ok((a.area, a.index)),
        Some(bit) => Err(CompileError::BitAddressAsWord {
            address: bit_address_label(a.area, a.index, bit),
            network,
            element: element.to_string(),
            operand,
        }),
    }
}

/// Operand of a box with a number type. A 32-bit number needs two registers, and
/// those of timers and counters are single values.
pub(super) fn place_ref(
    network: usize,
    element: &str,
    operand: &'static str,
    data_type: NumType,
    a: &Address,
) -> Result<(MemArea, u16), CompileError> {
    let place = word_ref(network, element, operand, a)?;
    let single = is_bit_area(a.area)
        || (a.area == MemArea::Holding
            && (BLOCK_BANK.contains(&a.index) || a.index.checked_add(1) == Some(TIMER_HR_BASE)))
        || a.index == u16::MAX;
    if data_type.is_double() && single {
        return Err(CompileError::NotTwoWords {
            address: format_address(a),
            network,
            element: element.to_string(),
            operand,
        });
    }
    Ok(place)
}

pub(super) fn value_ref(
    network: usize,
    element: &str,
    operand: &'static str,
    data_type: NumType,
    a: &Address,
) -> Result<ValueRef, CompileError> {
    if a.area == MemArea::Constant {
        return Ok(ValueRef::Constant(data_type.constant_bits(a)));
    }
    place_ref(network, element, operand, data_type, a)
        .map(|(area, index)| ValueRef::At(area, index))
}

/// A constant can only be read as a word. Anywhere else it would fault the scan.
pub(super) fn check_constants(network: usize, element: &LadderElement) -> Result<(), CompileError> {
    use LadderElement as E;
    let (id, bits, dest) = match element {
        E::ContactNo { id, address }
        | E::ContactNc { id, address }
        | E::ContactRising { id, address }
        | E::ContactFalling { id, address }
        | E::Coil { id, address }
        | E::CoilNegated { id, address }
        | E::CoilSet { id, address }
        | E::CoilReset { id, address } => (id, vec![Some(address)], None),
        E::Ton {
            id, done_address, ..
        }
        | E::Tof {
            id, done_address, ..
        }
        | E::Tp {
            id, done_address, ..
        } => (id, vec![done_address.as_ref()], None),
        E::Rto {
            id,
            done_address,
            reset_address: input,
            ..
        }
        | E::Ctu {
            id,
            done_address,
            reset_address: input,
            ..
        }
        | E::Ctd {
            id,
            done_address,
            load_address: input,
            ..
        } => (id, vec![done_address.as_ref(), input.as_ref()], None),
        E::Ctud {
            id,
            down_address,
            reset_address,
            load_address,
            done_address,
            zero_address,
            ..
        } => {
            let bits = [
                done_address,
                down_address,
                reset_address,
                load_address,
                zero_address,
            ];
            (id, bits.into_iter().map(Option::as_ref).collect(), None)
        }
        E::Math { id, dest, .. } | E::Move { id, dest, .. } | E::Convert { id, dest, .. } => {
            (id, Vec::new(), Some(dest))
        }
        E::Bistable {
            id,
            address,
            other_address,
            ..
        } => (id, vec![Some(address), Some(other_address)], None),
        E::Function {
            id, op, a, dest, ..
        } => (id, vec![(*op == FnOp::Sel).then_some(a)], Some(dest)),
        E::Compare { .. } | E::Wire { .. } | E::Edge { .. } | E::ParallelGroup { .. } => {
            return Ok(())
        }
    };
    let bits = bits.into_iter().flatten().map(|a| (a, "a bit"));
    let dest = dest.into_iter().map(|a| (a, "a destination"));
    match bits.chain(dest).find(|(a, _)| a.area == MemArea::Constant) {
        Some((a, operand)) => Err(CompileError::ConstantMisused {
            value: a.index,
            network,
            element: id.clone(),
            operand,
        }),
        None => Ok(()),
    }
}

/// The addresses that an element writes.
fn written(element: &LadderElement) -> (&str, Vec<&Address>) {
    use LadderElement as E;
    match element {
        E::Coil { id, address }
        | E::CoilNegated { id, address }
        | E::CoilSet { id, address }
        | E::CoilReset { id, address } => (id, vec![address]),
        E::Ton {
            id, done_address, ..
        }
        | E::Tof {
            id, done_address, ..
        }
        | E::Tp {
            id, done_address, ..
        }
        | E::Rto {
            id, done_address, ..
        }
        | E::Ctu {
            id, done_address, ..
        }
        | E::Ctd {
            id, done_address, ..
        } => (id, done_address.iter().collect()),
        E::Ctud {
            id,
            done_address,
            zero_address,
            ..
        } => (id, done_address.iter().chain(zero_address).collect()),
        E::Math { id, dest, .. } | E::Move { id, dest, .. } | E::Convert { id, dest, .. } => {
            (id, vec![dest])
        }
        E::Bistable { id, address, .. } => (id, vec![address]),
        E::Function { id, dest, .. } => (id, vec![dest]),
        E::ContactNo { id, .. }
        | E::ContactNc { id, .. }
        | E::Edge { id, .. }
        | E::ContactRising { id, .. }
        | E::ContactFalling { id, .. }
        | E::Compare { id, .. }
        | E::Wire { id }
        | E::ParallelGroup { id, .. } => (id, Vec::new()),
    }
}

/// Inputs come from the plant, and the registers of timers and counters from their blocks. What
/// a program writes there is gone in the next scan or mixes up a block.
pub(super) fn check_writes(network: usize, element: &LadderElement) -> Result<(), CompileError> {
    let (id, addresses) = written(element);
    for a in addresses {
        let reason = match a.area {
            MemArea::Discrete | MemArea::InputReg => "it is an input",
            MemArea::Holding if BLOCK_BANK.contains(&a.index) => {
                "it belongs to the timers and counters"
            }
            _ => continue,
        };
        return Err(CompileError::NotWritable {
            address: match a.bit {
                Some(bit) => bit_address_label(a.area, a.index, bit),
                None => format_address(a),
            },
            network,
            element: id.to_string(),
            reason,
        });
    }
    Ok(())
}

/// Coils stand on the rail at the right only, never inside a branch.
pub(super) fn check_branch(network: usize, branch: &[LadderElement]) -> Result<(), CompileError> {
    use LadderElement as E;
    let coil = branch.iter().find_map(|element| match element {
        E::Coil { id, .. }
        | E::CoilNegated { id, .. }
        | E::CoilSet { id, .. }
        | E::CoilReset { id, .. } => Some(id),
        _ => None,
    });
    match coil {
        Some(id) => Err(CompileError::CoilInBranch {
            network,
            element: id.clone(),
        }),
        None => Ok(()),
    }
}
