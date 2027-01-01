use super::{
    ItemType, categories, category_of_item, item_number, item_of, items, spawns, structure_of_key,
    structure_of_object, structures,
};

#[test]
fn every_number_in_the_tables_names_something() {
    for (number, item) in items().iter().enumerate() {
        assert_eq!(usize::from(item.number), number);
        assert!(
            item.recipe
                .iter()
                .all(|&(part, count)| { item_number(part).is_some() && count > 0 })
        );
    }

    for structure in structures() {
        assert!(
            structure
                .items
                .iter()
                .all(|&item| item_number(item).is_some())
        );
    }

    for category in categories() {
        for &number in category.items {
            let item = item_number(number).unwrap();

            assert_eq!(item.kind, ItemType::Gear);
            assert_eq!(category_of_item(item), Some(category));
        }
    }

    assert_eq!(items().len(), 319);
    assert_eq!(structures().len(), 92);
    assert_eq!(categories().len(), 41);
    assert_eq!(spawns().len(), 48);
}

#[test]
fn saves_spell_names_without_punctuation_and_tell_duplicates_apart() {
    for key in [
        "Forager.nomadsshovel",
        "Forager.krakenseye",
        "Forager.anasdelight",
        "Forager.merchantsmedallion",
        "Forager.coal_5",
        "Forager.steel_29",
    ] {
        assert!(item_of(key).is_some(), "{key}");
    }

    assert!(item_of("Forager.nomad'sshovel").is_none());
}

#[test]
fn a_structure_is_saved_by_an_items_spelling_and_the_later_of_two_wins() {
    assert_eq!(
        structure_of_object("objFurnace").unwrap().key,
        "Forager.stone"
    );
    assert_eq!(structure_of_key("Forager.coal").unwrap().number, 5);
    assert_eq!(structure_of_key("Forager.steel").unwrap().number, 29);
    assert!(structure_of_key("Forager.nothing").is_none());
}
