pub const MAX_RESOURCE: f32 = 100.0;
pub const POTION_AMOUNT: f32 = 50.0;
pub const POTION_DURATION: f32 = 5.0;
pub const MANA_RECHARGE: f32 = 10.0;
pub const MANA_DELAY: f32 = 0.75;

macro_rules! catalogued_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$attribute:meta])* $variant:ident),+ $(,)? }) => {
        $(#[$meta])*
        pub enum $name {
            $($(#[$attribute])* $variant),+
        }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
        }
    };
}

catalogued_enum! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    Weapon {
        #[default]
        Moonblade,
        Emberstaff,
        Stormspear,
        Watchblade,
        Frostscepter,
        Bow,
        Pebble,
        Wolftotem,
        Enchantedblade,
        Rosestaff,
        Fairycharm,
        Stormbow,
    }
}

impl Weapon {
    pub const fn is_blade(self) -> bool {
        matches!(
            self,
            Self::Moonblade | Self::Watchblade | Self::Enchantedblade
        )
    }

    pub const fn is_bow(self) -> bool {
        matches!(self, Self::Bow | Self::Stormbow)
    }

    pub const fn is_physical_projectile(self) -> bool {
        self.is_bow() || matches!(self, Self::Pebble | Self::Enchantedblade)
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Moonblade => "Corte rápido de acero. Sin coste de maná.",
            Self::Watchblade => "Corte más amplio y pesado. Sin coste de maná.",
            Self::Emberstaff => "Dispara una brasa explosiva. Consume 20 de maná.",
            Self::Stormspear => "Lanza un rayo penetrante. Consume 28 de maná.",
            Self::Frostscepter => "El orbe de hielo ralentiza al impactar. Consume 20 de maná.",
            Self::Bow => "Dispara una flecha de la mochila por ataque.",
            Self::Pebble => "Lanza una piedra del grupo seleccionado.",
            Self::Wolftotem => "Invoca un lobo aliado durante 18 segundos. Consume 30 de maná.",
            Self::Enchantedblade => {
                "Corte de 10. Con 25 de maná lanza además una hoja de luz que causa 2 de daño."
            }
            Self::Rosestaff => "Hace brotar espinas luminosas donde apuntas. Consume 24 de maná.",
            Self::Fairycharm => {
                "Invoca un hada que te sigue y lanza destellos. Consume 30 de maná."
            }
            Self::Stormbow => {
                "Usa una flecha y 25 de maná. La descarga puede saltar a otro enemigo."
            }
        }
    }

    pub const STARTING: [Self; 3] = [Self::Moonblade, Self::Emberstaff, Self::Stormspear];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Moonblade => "Espada lunar",
            Self::Emberstaff => "Bastón de brasas",
            Self::Stormspear => "Lanza de tormenta",
            Self::Watchblade => "Mandoble del Vigía",
            Self::Frostscepter => "Cetro de escarcha",
            Self::Bow => "Arco de fresno",
            Self::Pebble => "Piedras arrojables",
            Self::Wolftotem => "Invocador de lobo",
            Self::Enchantedblade => "Espada encantada",
            Self::Rosestaff => "Báculo de rosas",
            Self::Fairycharm => "Invocador de hada",
            Self::Stormbow => "Arco de tormenta",
        }
    }

    pub const fn cost(self) -> u8 {
        match self {
            Self::Moonblade | Self::Watchblade | Self::Bow | Self::Pebble => 0,
            Self::Emberstaff => 20,
            Self::Stormspear => 28,
            Self::Frostscepter => 20,
            Self::Wolftotem => 30,
            Self::Enchantedblade => 25,
            Self::Rosestaff => 24,
            Self::Fairycharm => 30,
            Self::Stormbow => 25,
        }
    }

    pub const fn damage(self) -> u16 {
        match self {
            Self::Pebble => 3,
            Self::Moonblade | Self::Bow => 5,
            Self::Emberstaff | Self::Frostscepter | Self::Wolftotem => 6,
            Self::Watchblade | Self::Rosestaff | Self::Fairycharm => 7,
            Self::Stormspear | Self::Stormbow => 8,
            Self::Enchantedblade => 10,
        }
    }

    pub const fn tint(self) -> usize {
        match self {
            Self::Moonblade | Self::Watchblade | Self::Bow | Self::Pebble => 6,
            Self::Frostscepter => 5,
            Self::Emberstaff => 0,
            Self::Stormspear => 2,
            Self::Wolftotem => 4,
            Self::Enchantedblade | Self::Fairycharm => 5,
            Self::Rosestaff => 7,
            Self::Stormbow => 2,
        }
    }
}

catalogued_enum! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    Potion { Health, Mana }
}

impl Potion {
    pub const fn price(self) -> u32 {
        match self {
            Self::Health => 5,
            Self::Mana => 7,
        }
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Health => "Recupera 50 de salud en 5 segundos.",
            Self::Mana => "Recupera 50 de maná al instante.",
        }
    }
}

#[derive(Default)]
pub struct Restoration {
    remaining: f32,
}

impl Restoration {
    pub fn active(&self) -> bool {
        self.remaining > 0.0
    }

    pub fn fraction(&self) -> f32 {
        self.remaining / POTION_DURATION
    }

    pub fn start(&mut self) {
        self.remaining = POTION_DURATION;
    }

    pub fn tick(&mut self, dt: f32) -> f32 {
        let time = dt.min(self.remaining);
        self.remaining -= time;
        time * (POTION_AMOUNT / POTION_DURATION)
    }
}
