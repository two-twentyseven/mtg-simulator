//! Print every fixture card and sticker sheet as JSON, for check_oracle.py.
fn main() {
    let cards: Vec<_> = mtg_cards::CardDb::fixtures().iter().collect();
    let sheets: Vec<_> = mtg_cards::sticker_sheets().values().collect();
    let identity = |c: &std::sync::Arc<mtg_engine::card::CardDef>| {
        mtg_engine::commanders::color_identity(c).iter().collect::<Vec<_>>()
    };
    let identities: Vec<_> = mtg_cards::CardDb::fixtures().iter().map(identity).collect();
    println!("{}", serde_json::to_string(&(cards, sheets, identities)).unwrap());
}
