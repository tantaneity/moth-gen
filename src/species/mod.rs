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
        hawkmoths::daphnis_nerii(),
        hawkmoths::deilephila_elpenor(),
        tigers::ernassa_sanguinolenta(),
        hawkmoths::eumorpha_fasciata(),
        hawkmoths::eumorpha_labruscae(),
        emperors::graellsia_isabellae(),
        hawkmoths::hemaris_thysbe(),
        hawkmoths::hyles_lineata(),
        geometers::lymantria_monacha(),
        geometers::ourapteryx_sambucaria(),
        emperors::rothschildia_aurota(),
        emperors::saturnia_pavonia(),
        hawkmoths::smerinthus_ocellatus(),
        geometers::urania_leilus(),
        tigers::zygaena_fausta(),
    ]
}
