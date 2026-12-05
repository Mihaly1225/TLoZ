pub const MAX_RESOURCE: f32 = 100.0;
pub const POTION_AMOUNT: f32 = 50.0;
pub const POTION_DURATION: f32 = 5.0;
pub const MANA_RECHARGE: f32 = 12.0;
pub const MANA_DELAY: f32 = 1.1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Weapon {
    #[default]
    Moonblade,
    Emberstaff,
    Stormspear,
    Watchblade,
    Frostscepter,
    Bow,
    Pebble,
    Wolftotem,
}

impl Weapon {
    pub const fn is_blade(self) -> bool {
        matches!(self, Self::Moonblade | Self::Watchblade)
    }

    pub const fn is_physical_projectile(self) -> bool {
        matches!(self, Self::Bow | Self::Pebble)
    }

    pub const fn description(self) -> &'static str {
        match self {
            Self::Moonblade => "Corte rápido de acero. Sin coste de maná.",
            Self::Watchblade => "Corte más amplio y pesado. Sin coste de maná.",
            Self::Emberstaff => "Dispara una brasa explosiva. Consume 18 de maná.",
            Self::Stormspear => "Lanza un rayo penetrante. Consume 28 de maná.",
            Self::Frostscepter => "El orbe de hielo ralentiza al impactar. Consume 21 de maná.",
            Self::Bow => "Dispara una flecha de la mochila por ataque.",
            Self::Pebble => "Lanza una piedra del grupo seleccionado.",
            Self::Wolftotem => "Invoca un lobo aliado durante 18 segundos. Consume 24 de maná.",
        }
    }

    pub const STARTING: [Self; 3] = [Self::Moonblade, Self::Emberstaff, Self::Stormspear];
    #[cfg(test)]
    pub const ALL: [Self; 6] = [
        Self::Moonblade,
        Self::Emberstaff,
        Self::Stormspear,
        Self::Watchblade,
        Self::Frostscepter,
        Self::Bow,
    ];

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
        }
    }

    pub const fn cost(self) -> u8 {
        match self {
            Self::Moonblade | Self::Watchblade | Self::Bow | Self::Pebble => 0,
            Self::Emberstaff => 18,
            Self::Stormspear => 28,
            Self::Frostscepter => 21,
            Self::Wolftotem => 24,
        }
    }

    pub const fn damage(self) -> u8 {
        match self {
            Self::Moonblade | Self::Pebble | Self::Wolftotem => 1,
            Self::Emberstaff | Self::Watchblade | Self::Frostscepter | Self::Bow => 2,
            Self::Stormspear => 3,
        }
    }

    pub const fn tint(self) -> usize {
        match self {
            Self::Moonblade | Self::Watchblade | Self::Bow | Self::Pebble => 6,
            Self::Frostscepter => 5,
            Self::Emberstaff => 0,
            Self::Stormspear => 2,
            Self::Wolftotem => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Potion {
    Health,
    Mana,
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
