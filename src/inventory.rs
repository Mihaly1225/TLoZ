use crate::arsenal::{Potion, Weapon};

pub const BAG_SIZE: usize = 24;
pub const HOTBAR_SIZE: usize = 6;
pub const SUPPLY_SIZE: usize = 1000;
pub const CHEST_SIZE: usize = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BonePart {
    Bone,
    Spine,
    Skull,
}

impl BonePart {
    const ALL: [Self; 3] = [Self::Bone, Self::Spine, Self::Skull];

    pub fn roll(seed: u64) -> Self {
        match seed % 100 {
            0..=74 => Self::Bone,
            75..=94 => Self::Spine,
            _ => Self::Skull,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Bone => "Hueso",
            Self::Spine => "Columna vertebral",
            Self::Skull => "Cráneo",
        }
    }

    pub fn pickup_hint(self) -> &'static str {
        match self {
            Self::Bone => "E · Recoger hueso",
            Self::Spine => "E · Recoger columna vertebral",
            Self::Skull => "E · Recoger cráneo",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Bone => "Hueso de un esqueleto de las ruinas.",
            Self::Spine => "Una hilera de vértebras de un esqueleto de las ruinas.",
            Self::Skull => "Cráneo de un esqueleto de las ruinas. Botín poco común.",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    Potion(Potion),
    Weapon(Weapon),
    Arrows,
    Stones,
    Driftwood,
    Shell,
    Remains(BonePart),
}

impl Item {
    pub fn spawn_supplies() -> impl Iterator<Item = Stack> {
        std::iter::once(Stack::new(Self::Arrows, 99))
            .chain(Weapon::ALL.iter().copied().map(|weapon| match weapon {
                Weapon::Pebble => Stack::new(Self::Stones, 99),
                _ => Stack::new(Self::Weapon(weapon), 1),
            }))
            .chain(
                Potion::ALL
                    .iter()
                    .copied()
                    .map(|potion| Stack::new(Self::Potion(potion), 99)),
            )
            .chain([Stack::new(Self::Driftwood, 1), Stack::new(Self::Shell, 1)])
            .chain(
                BonePart::ALL
                    .into_iter()
                    .map(|part| Stack::new(Self::Remains(part), 1)),
            )
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Weapon(weapon) => weapon.name(),
            Self::Arrows => "Flechas",
            Self::Stones => "Piedras arrojables",
            Self::Driftwood => "Palitos de playa",
            Self::Shell => "Conchas marinas",
            Self::Remains(part) => part.name(),
            Self::Potion(Potion::Health) => "Poción de salud",
            Self::Potion(Potion::Mana) => "Poción de maná",
        }
    }

    pub fn weapon(self) -> Option<Weapon> {
        match self {
            Self::Weapon(weapon) => Some(weapon),
            Self::Stones => Some(Weapon::Pebble),
            _ => None,
        }
    }

    const fn capacity(self) -> u8 {
        match self {
            Self::Weapon(_) => 1,
            Self::Potion(_) => 9,
            Self::Arrows | Self::Stones | Self::Driftwood | Self::Shell | Self::Remains(_) => 32,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stack {
    pub item: Item,
    pub count: u8,
}

impl Stack {
    pub const fn new(item: Item, count: u8) -> Self {
        Self { item, count }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Inventory<const N: usize> {
    pub slots: [Option<Stack>; N],
}

impl<const N: usize> Default for Inventory<N> {
    fn default() -> Self {
        Self { slots: [None; N] }
    }
}

impl<const N: usize> Inventory<N> {
    pub fn count(&self, item: Item) -> u16 {
        self.slots
            .iter()
            .flatten()
            .filter(|stack| stack.item == item)
            .map(|stack| u16::from(stack.count))
            .sum()
    }

    pub fn first(&self, item: Item) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.is_some_and(|stack| stack.item == item))
    }

    pub fn remove_one(&mut self, index: usize) {
        let Some(stack) = self.slots.get_mut(index).and_then(Option::as_mut) else {
            return;
        };
        stack.count -= 1;
        if stack.count == 0 {
            self.slots[index] = None;
        }
    }
}

pub fn insert(slots: &mut [Option<Stack>], stack: Stack) -> bool {
    let capacity = stack.item.capacity();
    let room: usize = slots
        .iter()
        .map(|slot| match slot {
            None => usize::from(capacity),
            Some(current) if current.item == stack.item => usize::from(capacity - current.count),
            _ => 0,
        })
        .sum();
    if room < usize::from(stack.count) {
        return false;
    }
    let mut left = stack.count;
    for current in slots
        .iter_mut()
        .flatten()
        .filter(|current| current.item == stack.item)
    {
        let added = left.min(capacity - current.count);
        current.count += added;
        left -= added;
    }
    for slot in slots.iter_mut().filter(|slot| slot.is_none()) {
        if left == 0 {
            break;
        }
        let added = left.min(capacity);
        *slot = Some(Stack::new(stack.item, added));
        left -= added;
    }
    true
}

pub fn transfer(index: usize, source: &mut [Option<Stack>], target: &mut [Option<Stack>]) -> bool {
    let Some(slot) = source.get_mut(index) else {
        return false;
    };
    if slot.is_some_and(|stack| insert(target, stack)) {
        *slot = None;
        true
    } else {
        false
    }
}

pub fn drop_stack(source: &mut Option<Stack>, target: &mut Option<Stack>) {
    let Some(stack) = *source else { return };
    if let Some(dest) = target
        .as_mut()
        .filter(|dest| dest.item == stack.item && stack.item.capacity() > 1)
    {
        let moved = stack.count.min(stack.item.capacity() - dest.count);
        dest.count += moved;
        *source = (moved < stack.count).then(|| Stack::new(stack.item, stack.count - moved));
    } else {
        std::mem::swap(source, target);
    }
}

pub fn rearrange(slots: &mut [Option<Stack>], from: usize, to: usize) {
    if from < to {
        let (left, right) = slots.split_at_mut(to);
        drop_stack(&mut left[from], &mut right[0]);
    } else if to < from {
        let (left, right) = slots.split_at_mut(from);
        drop_stack(&mut right[0], &mut left[to]);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Slot {
    Bag(usize),
    Chest(usize),
}

pub struct ChestState {
    pub slots: Box<[Option<Stack>]>,
    pub coins: u32,
    pub opened: bool,
}

impl ChestState {
    pub fn has_loot(&self) -> bool {
        self.coins > 0 || self.slots.iter().any(Option::is_some)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestContents {
    pub items: Inventory<CHEST_SIZE>,
    pub coins: u32,
}

impl ChestContents {
    pub fn has_loot(&self) -> bool {
        self.coins > 0 || self.items.slots.iter().any(Option::is_some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transferring_to_a_full_inventory_is_atomic_and_stacks_when_there_is_room() {
        let potion = Item::Potion(Potion::Mana);
        let mut bag = Inventory::<BAG_SIZE> {
            slots: [Some(Stack::new(potion, 9)); BAG_SIZE],
        };
        bag.slots[0] = Some(Stack::new(potion, 8));
        let mut chest = Inventory::<CHEST_SIZE>::default();
        chest.slots[2] = Some(Stack::new(potion, 2));
        let (before_bag, before_chest) = (bag, chest);
        assert!(!transfer(2, &mut chest.slots, &mut bag.slots));
        assert_eq!((bag, chest), (before_bag, before_chest));
        bag.slots[1] = None;
        assert!(transfer(2, &mut chest.slots, &mut bag.slots));
        assert_eq!(bag.slots[0].unwrap().count, 9);
        assert_eq!(bag.slots[1].unwrap().count, 1);
        assert!(chest.slots[2].is_none());
        assert!(transfer(1, &mut bag.slots, &mut chest.slots));
        assert_eq!(chest.count(potion), 1);
    }
}
