use crate::limb::Limb;
use crate::pelt::Pelt;

#[derive(Clone)]
pub struct Moth {
    pub name: &'static str,
    pub limbs: Vec<Limb>,
    pub pelts: Vec<Pelt>,
    pub beads: Vec<Limb>,
}
