//! Signals that the plant reads and writes.

use super::*;

/// A variable that the plant writes.
#[derive(Debug, Clone, Copy)]
pub struct Goal {
    pub(super) at: Ptr,
    pub(super) elem: Elem,
}
impl Goal {
    pub fn read(prog: &Program, text: &str) -> Result<Self, String> {
        let at = find::locate(prog, text).ok_or_else(|| text.to_string())?;
        match prog.types.info(at.ty).ty {
            Ty::El(elem) => Ok(Self { at, elem }),
            _ => Err(text.to_string()),
        }
    }

    /// Whether somebody can type this for it.
    pub fn takes(&self, text: &str) -> bool {
        find::typed(text, self.elem).is_some()
    }

    pub fn write(&self, cpu: &mut Cpu, v: &V, from: Elem) {
        cpu.write(self.at, self.elem, &cast(v, from, self.elem));
    }

    pub fn bit(&self, cpu: &mut Cpu, on: bool) {
        self.write(cpu, &V::B(on), Elem::Bool);
    }
}
