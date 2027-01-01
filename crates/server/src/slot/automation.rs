//! What a save keeps for the automated world: markets, banks, the pet and the
//! upkeep of single things.

use forager_save::{Field, SaveFile, Value};
use forager_sim::{RESTOCK_TICKS, Upkeep, registry};

use super::{BANK, BANK_COINS, MARKET_RESTOCK, PET_TYPE, QUARRY, UNDYED, number, string};

/// What a save keeps about markets, banks and the pet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Economy {
    pub market_restock: f64,
    pub bank_coins: u64,
    pub pet_type: u8,
}

/// A save that lacks a value has that of a new game.
pub(crate) fn economy(game: &SaveFile, globals: &[Field]) -> Economy {
    Economy {
        market_restock: game
            .value(globals, MARKET_RESTOCK)
            .and_then(whole)
            .map_or(RESTOCK_TICKS, f64::from),
        bank_coins: game
            .value(globals, BANK_COINS)
            .and_then(number)
            .map_or(0, |coins| coins.max(0.0) as u64),
        pet_type: game
            .value(globals, PET_TYPE)
            .and_then(whole)
            .and_then(|kind| u8::try_from(kind).ok())
            .unwrap_or(0),
    }
}

/// A whole number of any of the save's types.
pub(crate) fn whole(value: &Value) -> Option<i32> {
    match *value {
        Value::U8(number) => Some(number.into()),
        Value::U16(number) => Some(number.into()),
        Value::I16(number) => Some(number.into()),
        Value::U32(number) => i32::try_from(number).ok(),
        Value::I32(number) => Some(number),
        _ => None,
    }
}

/// What only some kinds of thing keep in their record.
pub(crate) fn keeps(save: &SaveFile, record: &[Field], name: &str, upkeep: &mut Upkeep) {
    let number = |field| {
        save.value(record, field)
            .and_then(whole)
            .and_then(|number| u32::try_from(number).ok())
            .unwrap_or(0)
    };

    if name == BANK {
        upkeep.stored = save
            .value(record, "CraftCount")
            .and_then(self::number)
            .map_or(0, |coins| coins.max(0.0) as u32);
        upkeep.work = number("CraftTime");
    }

    if name == QUARRY {
        upkeep.work = number("Count");
    }

    upkeep.catch = save
        .value(record, "Catch")
        .and_then(string)
        .and_then(|key| registry::item_of(&key))
        .map(|item| item.number);
}

/// A count of ticks as a structure's record holds it.
pub(crate) fn ticks(save: &SaveFile, record: &[Field], name: &str) -> u32 {
    match save.value(record, name) {
        Some(&Value::U32(ticks)) => ticks,
        _ => 0,
    }
}

/// The droid, boost and rest of a structure.
pub(crate) fn upkeep(save: &SaveFile, record: &[Field]) -> Upkeep {
    Upkeep {
        droid: match save.value(record, "Droid") {
            Some(&Value::I16(skin)) => u16::try_from(skin).ok(),
            _ => None,
        },
        boost: ticks(save, record, "Scroll"),
        cooldown: ticks(save, record, "Cooldown"),
        offer: None,
        pet: ticks(save, record, "Pet"),
        dye: match save.value(record, "Dye") {
            Some(&Value::U32(colour)) if colour != UNDYED => Some(colour),
            _ => None,
        },
        rainbow: ticks(save, record, "Rainbow"),
        sitting: matches!(save.value(record, "Sitting"), Some(Value::Bool(1..))),
        stored: 0,
        work: 0,
        catch: None,
        nuclear: matches!(save.value(record, "IsNuclear"), Some(Value::Bool(1..))),
        fuel_cells: match save.value(record, "FuelCells") {
            Some(&Value::I32(cells)) => u16::try_from(cells).unwrap_or(0),
            Some(&Value::U16(cells)) => cells,
            _ => 0,
        },
        fuel_timer: match save.value(record, "FuelTimer") {
            Some(&Value::I32(timer)) => timer,
            Some(&Value::I16(timer)) => timer.into(),
            _ => 0,
        },
    }
}
