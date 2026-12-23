use fontdb::{Database, Family, Query, Weight};
use spoke_core::render::font::FontEngine;

const FAMILIES: [Family; 6] = [
    Family::Name("Inter"),
    Family::Name("Noto Sans"),
    Family::Name("Cantarell"),
    Family::Name("DejaVu Sans"),
    Family::Name("Liberation Sans"),
    Family::SansSerif,
];

fn load_face(db: &Database, weight: Weight) -> Option<(Vec<u8>, usize)> {
    let id = db
        .query(&Query { families: &FAMILIES, weight, ..Query::default() })
        .or_else(|| db.faces().next().map(|face| face.id))?;
    db.with_face_data(id, |data, index| (data.to_vec(), index as usize))
}

pub fn load() -> Result<FontEngine, &'static str> {
    let mut db = Database::new();
    db.load_system_fonts();
    let regular = load_face(&db, Weight::NORMAL).ok_or("no fonts found. Install one, such as DejaVu Sans or Noto Sans.")?;
    let semibold = load_face(&db, Weight::SEMIBOLD).unwrap_or_else(|| regular.clone());
    Ok(FontEngine::from_faces(regular, semibold))
}
