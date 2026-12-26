mod emperors;
mod geometers;
mod hawkmoths;
mod tigers;

use crate::moth::Moth;

pub fn all() -> Vec<Moth> {
    vec![
        geometers::abraxas_sylvata(),
        hawkmoths::acherontia_atropos(),
        emperors::aglia_tau(),
        tigers::arctia_caja(),
        emperors::brahmaea_europaea(),
        hawkmoths::callambulyx_tatarinovii(),
        geometers::chrysiridia_rhipheus(),
        tigers::cymbalophora_oertzeni(),
        hawkmoths::hyles_lineata(),
        emperors::saturnia_pavonia(),
    ]
}
