// Las 9 clases de TF2 y las armas del killfeed que delatan con qué clase juegas.

pub const COUNT: usize = 9;
pub const IDS: [&str; COUNT] = ["scout", "soldier", "pyro", "demoman", "heavy", "engineer", "medic", "sniper", "spy"];

// Nombres de arma tal y como salen en console.log ("X killed Y with <arma>.").
// Solo armas exclusivas de una clase: las compartidas (sartén, escopeta genérica...) no dicen nada.
const SCOUT: &[&str] = &[
    "scattergun", "force_a_nature", "shortstop", "soda_popper", "pep_brawlerblaster", "back_scatter", "pistol_scout", "pep_pistol", "the_winger", "winger", "bat",
    "bat_wood", "ball", "warfan", "atomizer", "candy_cane", "boston_basher", "scout_sword", "lava_bat", "sun_bat", "holymackerel", "unarmed_combat", "wrap_assassin",
    "bat_giftwrap", "guillotine",
];
const SOLDIER: &[&str] = &[
    "tf_projectile_rocket", "rocketlauncher_directhit", "liberty_launcher", "blackbox", "cow_mangler", "tf_projectile_energy_ball", "quake_rl", "dumpster_device",
    "airstrike", "shotgun_soldier", "unique_pickaxe", "unique_pickaxe_escape", "pickaxe", "market_gardener", "disciplinary_action", "shovel", "mantreads",
    "righteous_bison", "tf_projectile_energy_ring",
];
const PYRO: &[&str] = &[
    "flamethrower", "backburner", "degreaser", "phlogistinator", "rainblower", "dragons_fury", "dragons_fury_bonus", "flaregun", "detonator", "manmelter",
    "scorch_shot", "axtinguisher", "powerjack", "back_scratcher", "lava_axe", "sledgehammer", "maul", "the_maul", "thirddegree", "mailbox", "annihilator",
    "rocketpack_stomp", "armageddon", "gas_blast", "fireaxe", "lollichop", "shotgun_pyro", "ai_flamethrower", "hot_hand", "flaregun_explosion",
];
const DEMOMAN: &[&str] = &[
    "loch_n_load", "iron_bomber", "quickiebomb_launcher", "sticky_resistance", "demoshield", "splendid_screen", "tide_turner", "sword", "claidheamohmor",
    "headtaker", "persian_persuader", "battleaxe", "nessieclub", "bottle",
];
const HEAVY: &[&str] = &[
    "minigun", "natascha", "brass_beast", "tomislav", "long_heatmaker", "iron_curtain", "shotgun_hwg", "family_business", "fists", "gloves",
    "gloves_running_urgently", "warrior_spirit", "steel_fists", "eviction_notice", "apocofists", "holiday_punch", "bread_bite",
];
const ENGINEER: &[&str] = &[
    "wrangler_kill", "frontier_justice", "widowmaker", "pomson", "rescue_ranger", "shotgun_primary", "wrench", "southern_hospitality", "wrench_jag", "jag",
    "eureka_effect", "wrench_golden", "short_circuit", "tf_projectile_mechanicalarmorb", "frontier_kill",
];
const MEDIC: &[&str] = &["blutsauger", "crusaders_crossbow", "proto_syringe", "bonesaw", "ubersaw", "battleneedle", "amputator", "solemn_vow"];
const SNIPER: &[&str] = &[
    "awper_hand", "machina", "player_penetration", "sydney_sleeper", "bazaar_bargain", "pro_rifle", "the_classic", "shooting_star", "huntsman", "compound_bow",
    "smg", "pro_smg", "club", "tribalkukri", "bushwacka", "shahanshah",
];
const SPY: &[&str] = &[
    "knife", "eternal_reward", "kunai", "big_earner", "spy_cicle", "black_rose", "sharp_dresser", "voodoo_pin", "revolver", "ambassador", "letranger", "enforcer",
    "diamondback", "samrevolver",
];

const PREFIXES: &[(&str, u8)] = &[
    ("obj_sentrygun", 5),
    ("obj_minisentry", 5),
    ("robot_arm", 5),
    ("deflect_", 2),
    ("tf_projectile_pipe", 3),
    ("loose_cannon", 3),
    ("ullapool_caber", 3),
    ("sniperrifle", 7),
    ("tf_projectile_arrow", 7),
    ("syringegun", 6),
];

/// Clase (0..9) que delata un arma, si es exclusiva de una.
pub fn from_weapon(weapon: &str) -> Option<u8> {
    let w = weapon.trim().trim_end_matches('.').to_ascii_lowercase();
    if w.is_empty() {
        return None;
    }
    if let Some(t) = w.strip_prefix("taunt_") {
        // taunt_scout, taunt_soldier_lumbricus, taunt_demoman...
        return IDS.iter().position(|c| t.starts_with(c)).map(|i| i as u8);
    }
    for (p, c) in PREFIXES {
        if w.starts_with(p) {
            return Some(*c);
        }
    }
    let lists: [&[&str]; COUNT] = [SCOUT, SOLDIER, PYRO, DEMOMAN, HEAVY, ENGINEER, MEDIC, SNIPER, SPY];
    lists.iter().position(|l| l.contains(&w.as_str())).map(|i| i as u8)
}

pub fn from_id(id: &str) -> Option<u8> {
    let id = id.trim().to_ascii_lowercase();
    IDS.iter().position(|c| *c == id).map(|i| i as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weapons() {
        assert_eq!(from_weapon("kunai"), Some(8));
        assert_eq!(from_weapon("diamondback"), Some(8));
        assert_eq!(from_weapon("tomislav"), Some(4));
        assert_eq!(from_weapon("tf_projectile_rocket"), Some(1));
        assert_eq!(from_weapon("tf_projectile_pipe_remote"), Some(3));
        assert_eq!(from_weapon("obj_sentrygun3"), Some(5));
        assert_eq!(from_weapon("deflect_rocket"), Some(2));
        assert_eq!(from_weapon("taunt_heavy"), Some(4));
        assert_eq!(from_weapon("panic_attack"), None);
        assert_eq!(from_weapon("frying_pan"), None);
        assert_eq!(from_weapon("world"), None);
    }
}
