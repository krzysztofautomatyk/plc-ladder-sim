//! From elements of a network to instructions.

use super::*;

/// What `compile_elements` needs beyond the elements it is given. One value
/// covers the whole program, including OR branches and parallel groups.
#[derive(Default)]
pub(super) struct CompileContext {
    /// Network being compiled, numbered from 0 as in the diagram header.
    pub(super) network: usize,
    /// Instance numbers taken so far. The engine keys the state by number:
    /// TON, TOF and RTO share one pool, CTU and CTD the other.
    pub(super) timers: InstancePool,
    pub(super) counters: InstancePool,
}

/// Instance number to the network and ID of the element that took it.
type InstancePool = BTreeMap<u16, (usize, String)>;

/// Take `number` for `element`, unless an earlier element already has it.
/// `pool` starts the error message: "timer T" or "counter C".
fn claim_instance(
    used: &mut InstancePool,
    pool: &'static str,
    number: u16,
    network: usize,
    element: &str,
) -> Result<(), CompileError> {
    match used.entry(number) {
        Entry::Vacant(slot) => {
            slot.insert((network, element.to_string()));
            Ok(())
        }
        Entry::Occupied(first) => {
            let (first_network, first_element) = first.get();
            Err(CompileError::DuplicateInstance {
                pool,
                number,
                network,
                element: element.to_string(),
                first_network: *first_network,
                first_element: first_element.clone(),
            })
        }
    }
}

pub(super) fn compile_elements(
    elements: &[LadderElement],
    context: &mut CompileContext,
    instructions: &mut Vec<Instruction>,
    debug_map: &mut BTreeMap<String, usize>,
) -> Result<(), CompileError> {
    for el in elements {
        check_constants(context.network, el)?;
        check_writes(context.network, el)?;
        let idx = instructions.len();
        match el {
            LadderElement::ContactNo { id, address } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::LoadNo {
                    area: address.area,
                    index: address.index,
                    bit: address.bit,
                });
            }
            LadderElement::ContactNc { id, address } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::LoadNc {
                    area: address.area,
                    index: address.index,
                    bit: address.bit,
                });
            }
            LadderElement::ContactRising { id, address } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::LoadRising {
                    area: address.area,
                    index: address.index,
                    bit: address.bit,
                    element_id: id.clone(),
                });
            }
            LadderElement::ContactFalling { id, address } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::LoadFalling {
                    area: address.area,
                    index: address.index,
                    bit: address.bit,
                    element_id: id.clone(),
                });
            }
            LadderElement::Coil { id, address } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::StoreCoil {
                    area: address.area,
                    index: address.index,
                    bit: address.bit,
                });
            }
            LadderElement::CoilNegated { id, address } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::StoreCoilNegated {
                    area: address.area,
                    index: address.index,
                    bit: address.bit,
                });
            }
            LadderElement::CoilSet { id, address } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::StoreSet {
                    area: address.area,
                    index: address.index,
                    bit: address.bit,
                });
            }
            LadderElement::CoilReset { id, address } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::StoreReset {
                    area: address.area,
                    index: address.index,
                    bit: address.bit,
                });
            }
            LadderElement::Ton {
                id,
                preset_ms,
                timer_index,
                done_address,
            } => {
                debug_map.insert(id.clone(), idx);
                claim_instance(
                    &mut context.timers,
                    "timer T",
                    *timer_index,
                    context.network,
                    id,
                )?;
                instructions.push(Instruction::Ton {
                    preset_ms: *preset_ms,
                    timer_index: *timer_index,
                    done: done_address.as_ref().map(bit_ref),
                    element_id: id.clone(),
                });
            }
            LadderElement::Tof {
                id,
                preset_ms,
                timer_index,
                done_address,
            } => {
                debug_map.insert(id.clone(), idx);
                claim_instance(
                    &mut context.timers,
                    "timer T",
                    *timer_index,
                    context.network,
                    id,
                )?;
                instructions.push(Instruction::Tof {
                    preset_ms: *preset_ms,
                    timer_index: *timer_index,
                    done: done_address.as_ref().map(bit_ref),
                    element_id: id.clone(),
                });
            }
            LadderElement::Rto {
                id,
                preset_ms,
                timer_index,
                done_address,
                reset_address,
            } => {
                debug_map.insert(id.clone(), idx);
                claim_instance(
                    &mut context.timers,
                    "timer T",
                    *timer_index,
                    context.network,
                    id,
                )?;
                instructions.push(Instruction::Rto {
                    preset_ms: *preset_ms,
                    timer_index: *timer_index,
                    done: done_address.as_ref().map(bit_ref),
                    reset: reset_address.as_ref().map(bit_ref),
                    element_id: id.clone(),
                });
            }
            LadderElement::Ctu {
                id,
                preset,
                counter_index,
                done_address,
                reset_address,
            } => {
                debug_map.insert(id.clone(), idx);
                claim_instance(
                    &mut context.counters,
                    "counter C",
                    *counter_index,
                    context.network,
                    id,
                )?;
                instructions.push(Instruction::Ctu {
                    preset: *preset,
                    counter_index: *counter_index,
                    done: done_address.as_ref().map(bit_ref),
                    reset: reset_address.as_ref().map(bit_ref),
                    element_id: id.clone(),
                });
            }
            LadderElement::Ctd {
                id,
                preset,
                counter_index,
                done_address,
                load_address,
            } => {
                debug_map.insert(id.clone(), idx);
                claim_instance(
                    &mut context.counters,
                    "counter C",
                    *counter_index,
                    context.network,
                    id,
                )?;
                instructions.push(Instruction::Ctd {
                    preset: *preset,
                    counter_index: *counter_index,
                    done: done_address.as_ref().map(bit_ref),
                    load: load_address.as_ref().map(bit_ref),
                    element_id: id.clone(),
                });
            }
            LadderElement::Math {
                id,
                op,
                a,
                b,
                dest,
                data_type: NumType::Word,
            } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::Math {
                    op: *op,
                    a: word_ref(context.network, id, "MATH a", a)?,
                    b: word_ref(context.network, id, "MATH b", b)?,
                    dest: word_ref(context.network, id, "MATH dest", dest)?,
                    element_id: id.clone(),
                });
            }
            LadderElement::Move {
                id,
                source,
                dest,
                data_type: NumType::Word | NumType::Int,
            } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::Move {
                    source: word_ref(context.network, id, "MOVE source", source)?,
                    dest: word_ref(context.network, id, "MOVE dest", dest)?,
                    element_id: id.clone(),
                });
            }
            LadderElement::Compare {
                id,
                op,
                a,
                b,
                data_type: NumType::Word,
            } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::Compare {
                    op: *op,
                    a: word_ref(context.network, id, "CMP a", a)?,
                    b: word_ref(context.network, id, "CMP b", b)?,
                    element_id: id.clone(),
                });
            }
            LadderElement::Tp {
                id,
                preset_ms,
                timer_index,
                done_address,
            } => {
                debug_map.insert(id.clone(), idx);
                claim_instance(
                    &mut context.timers,
                    "timer T",
                    *timer_index,
                    context.network,
                    id,
                )?;
                instructions.push(Instruction::Tp {
                    preset_ms: *preset_ms,
                    timer_index: *timer_index,
                    done: done_address.as_ref().map(bit_ref),
                    element_id: id.clone(),
                });
            }
            LadderElement::Ctud {
                id,
                preset,
                counter_index,
                down_address,
                reset_address,
                load_address,
                done_address,
                zero_address,
            } => {
                debug_map.insert(id.clone(), idx);
                claim_instance(
                    &mut context.counters,
                    "counter C",
                    *counter_index,
                    context.network,
                    id,
                )?;
                instructions.push(Instruction::Ctud {
                    preset: *preset,
                    counter_index: *counter_index,
                    down: down_address.as_ref().map(bit_ref),
                    reset: reset_address.as_ref().map(bit_ref),
                    load: load_address.as_ref().map(bit_ref),
                    done: done_address.as_ref().map(bit_ref),
                    zero: zero_address.as_ref().map(bit_ref),
                    element_id: id.clone(),
                });
            }
            LadderElement::Math {
                id,
                op,
                a,
                b,
                dest,
                data_type,
            } => {
                debug_map.insert(id.clone(), idx);
                let network = context.network;
                if op.needs_whole() && *data_type == NumType::Real {
                    return Err(CompileError::BadType {
                        name: op.name(),
                        network,
                        element: id.clone(),
                    });
                }
                instructions.push(Instruction::MathTyped {
                    op: *op,
                    data_type: *data_type,
                    a: value_ref(network, id, "MATH a", *data_type, a)?,
                    b: value_ref(network, id, "MATH b", *data_type, b)?,
                    dest: place_ref(network, id, "MATH dest", *data_type, dest)?,
                    element_id: id.clone(),
                });
            }
            LadderElement::Compare {
                id,
                op,
                a,
                b,
                data_type,
            } => {
                debug_map.insert(id.clone(), idx);
                let network = context.network;
                instructions.push(Instruction::CompareTyped {
                    op: *op,
                    data_type: *data_type,
                    a: value_ref(network, id, "CMP a", *data_type, a)?,
                    b: value_ref(network, id, "CMP b", *data_type, b)?,
                    element_id: id.clone(),
                });
            }
            LadderElement::Move {
                id,
                source,
                dest,
                data_type,
            } => {
                debug_map.insert(id.clone(), idx);
                let network = context.network;
                instructions.push(Instruction::Convert {
                    from: *data_type,
                    to: *data_type,
                    source: value_ref(network, id, "MOVE source", *data_type, source)?,
                    dest: place_ref(network, id, "MOVE dest", *data_type, dest)?,
                    element_id: id.clone(),
                });
            }
            LadderElement::Convert {
                id,
                from,
                to,
                source,
                dest,
            } => {
                debug_map.insert(id.clone(), idx);
                let network = context.network;
                instructions.push(Instruction::Convert {
                    from: *from,
                    to: *to,
                    source: value_ref(network, id, "CONV source", *from, source)?,
                    dest: place_ref(network, id, "CONV dest", *to, dest)?,
                    element_id: id.clone(),
                });
            }
            LadderElement::Edge { id, op } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::EdgePower {
                    op: *op,
                    element_id: id.clone(),
                });
            }
            LadderElement::Bistable {
                id,
                op,
                address,
                other_address,
            } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::Bistable {
                    op: *op,
                    target: bit_ref(address),
                    other: bit_ref(other_address),
                    element_id: id.clone(),
                });
            }
            LadderElement::Function {
                id,
                op,
                a,
                b,
                c,
                d,
                dest,
                data_type,
            } => {
                debug_map.insert(id.clone(), idx);
                let network = context.network;
                let [of_a, of_b, of_c, of_dest] = op.types(*data_type);
                let value = |of, a| value_ref(network, id, op.name(), of, a);
                instructions.push(Instruction::Function {
                    op: *op,
                    data_type: *data_type,
                    a: match op {
                        FnOp::Sel => {
                            let (area, index, bit) = bit_ref(a);
                            Choice::Bit(area, index, bit)
                        }
                        _ => Choice::Number(value(of_a, a)?),
                    },
                    b: value(of_b, b)?,
                    c: value(of_c, c)?,
                    d: match (op, d) {
                        (FnOp::Mux, Some(d)) => Some(value(*data_type, d)?),
                        _ => None,
                    },
                    dest: place_ref(network, id, op.name(), of_dest, dest)?,
                    element_id: id.clone(),
                });
            }
            LadderElement::Wire { id } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::Nop);
            }
            LadderElement::ParallelGroup { id, branches } => {
                debug_map.insert(id.clone(), idx);
                instructions.push(Instruction::OrBegin);
                for (bi, branch) in branches.iter().enumerate() {
                    if bi > 0 {
                        instructions.push(Instruction::OrAlt);
                    }
                    if branch.is_empty() {
                        return Err(CompileError::InvalidElement(
                            id.clone(),
                            format!("empty parallel branch {bi}"),
                        ));
                    }
                    check_branch(context.network, branch)?;
                    compile_elements(branch, context, instructions, debug_map)?;
                }
                instructions.push(Instruction::OrEnd);
            }
        }
    }
    Ok(())
}
