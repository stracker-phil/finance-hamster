//! Settings → Vendors: each vendor with its documents and item; set a default item, rename, merge into another,
//! delete one no document uses.

use rusqlite::Connection;
use serde::Serialize;
use ts_rs::TS;

use super::store::{self, VendorRow};
use crate::db::{Change, Db, Op, Source, Written};
use crate::error::{AppError, AppResult};
use crate::rules::{self, ItemOption};
use crate::{tr, tr_plural};

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct VendorView {
    pub id: String,
    pub name: String,
    /// `2 documents · Computer, phone & software`.
    pub detail: String,
    pub default_item_key: Option<String>,
    /// No document uses it.
    pub unused: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, export_to = "src/api/types.gen.ts")]
pub struct VendorsView {
    pub vendors: Vec<VendorView>,
    pub items: Vec<ItemOption>,
}

pub fn view(db: &Db) -> AppResult<VendorsView> {
    let documents = db.read(store::documents)?;
    let items = rules::items(db)?;
    let vendors = db
        .read(store::vendors)?
        .into_iter()
        .map(|v| {
            let own: Vec<_> = documents
                .iter()
                .filter(|d| d.vendor_id.as_deref() == Some(v.id.as_str()))
                .collect();
            let item = v
                .default_item_key
                .clone()
                .or_else(|| own.iter().rev().find_map(|d| d.item_key.clone()))
                .map(|key| {
                    items
                        .iter()
                        .find(|i| i.key == key)
                        .map_or(key, |i| i.label.clone())
                });
            let n = own.len();
            let count = tr_plural!(
                n,
                "{n} document",
                "{n} documents",
                "{n} Beleg",
                "{n} Belege"
            );
            VendorView {
                detail: std::iter::once(count)
                    .chain(item)
                    .collect::<Vec<_>>()
                    .join(" · "),
                unused: own.is_empty(),
                id: v.id,
                name: v.name,
                default_item_key: v.default_item_key,
            }
        })
        .collect();
    Ok(VendorsView { vendors, items })
}

fn vendor(db: &Db, id: &str) -> AppResult<VendorRow> {
    db.read(|conn| vendor_in(conn, id))
}

fn vendor_in(conn: &Connection, id: &str) -> AppResult<VendorRow> {
    store::vendors(conn)?
        .into_iter()
        .find(|v| v.id == id)
        .ok_or_else(|| AppError::NotFound(tr!("No vendor {id}", "Kein Händler {id}")))
}

fn invalid(message: String) -> AppError {
    AppError::InvalidField {
        field: "vendor.name".into(),
        message,
    }
}

fn checked_name(db: &Db, id: &str, name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(invalid(tr!(
            "The name can't be empty",
            "Der Name darf nicht leer sein"
        )));
    }
    if db
        .read(store::vendors)?
        .iter()
        .any(|v| v.id != id && v.name.eq_ignore_ascii_case(name))
    {
        return Err(invalid(tr!(
            "Another vendor has this name; merge them instead",
            "Ein anderer Händler hat diesen Namen; führe sie stattdessen zusammen"
        )));
    }
    Ok(name.to_string())
}

fn checked_item(db: &Db, item_key: &Option<String>) -> AppResult<()> {
    if let Some(key) = item_key
        && !rules::items(db)?.iter().any(|i| &i.key == key)
    {
        return Err(AppError::InvalidField {
            field: "vendor.item".into(),
            message: tr!(
                "Choose one of the year's items",
                "Wähle einen der Posten des Jahres"
            ),
        });
    }
    Ok(())
}

/// Renames a vendor and sets its default item as one undoable op; None when both stay as they are. Drafts'
/// files follow the new name on the next relocate, finished ones keep theirs.
pub fn save(
    db: &Db,
    id: &str,
    name: &str,
    item_key: Option<String>,
    source: Source,
) -> AppResult<Option<Written>> {
    let before = vendor(db, id)?;
    let name = checked_name(db, id, name)?;
    checked_item(db, &item_key)?;
    let renamed = name != before.name;
    let after = VendorRow {
        name,
        default_item_key: item_key,
        ..before.clone()
    };
    let label = match (renamed, after.default_item_key != before.default_item_key) {
        (false, false) => return Ok(None),
        (true, false) => tr!("Rename Vendor {}", "Händler umbenennen: {}", before.name),
        (false, true) => tr!(
            "Set Default Item of {}",
            "Standardposten festlegen: {}",
            before.name
        ),
        (true, true) => tr!("Change Vendor {}", "Händler ändern: {}", before.name),
    };
    let op = Op::new(
        label,
        vec![Change::update(store::VENDORS, &before, &after)?],
    );
    db.write(op, source).map(Some)
}

/// Renames a vendor, keeping its default item.
pub fn rename(db: &Db, id: &str, name: &str, source: Source) -> AppResult<Written> {
    let before = vendor(db, id)?;
    save(db, id, name, before.default_item_key.clone(), source)?
        .ok_or_else(|| invalid(tr!("The name is unchanged", "Der Name ist unverändert")))
}

/// Sets a vendor's default item, keeping its name.
pub fn set_default_item(
    db: &Db,
    id: &str,
    item_key: Option<String>,
    source: Source,
) -> AppResult<Written> {
    let before = vendor(db, id)?;
    save(db, id, &before.name, item_key, source)?.ok_or_else(|| AppError::InvalidField {
        field: "vendor.item".into(),
        message: tr!("The item is unchanged", "Der Posten ist unverändert"),
    })
}

/// Moves every document of `from` to `into` and removes `from`.
pub fn merge(db: &Db, from: &str, into: &str, source: Source) -> AppResult<Written> {
    if from == into {
        return Err(AppError::InvalidInput(tr!(
            "A vendor can't merge into itself",
            "Ein Händler kann nicht mit sich selbst zusammengeführt werden"
        )));
    }
    let gone = vendor(db, from)?;
    let kept = vendor(db, into)?;
    let mut changes = Vec::new();
    for doc in db.read(store::documents)? {
        if doc.vendor_id.as_deref() == Some(from) {
            let moved = super::store::DocumentRow {
                vendor_id: Some(kept.id.clone()),
                ..doc.clone()
            };
            changes.push(Change::update(store::DOCUMENTS, &doc, &moved)?);
        }
    }
    changes.push(Change::delete(store::VENDORS, &gone)?);
    let op = Op::new(
        tr!(
            "Merge {} into {}",
            "{} in {} zusammenführen",
            gone.name,
            kept.name
        ),
        changes,
    );
    db.write(op, source)
}

/// Checked and deleted with no write in between, so a document saved meanwhile never loses its vendor.
pub fn delete(db: &Db, id: &str, source: Source) -> AppResult<Written> {
    db.write_with(source, |conn| {
        let gone = vendor_in(conn, id)?;
        if store::documents(conn)?
            .iter()
            .any(|d| d.vendor_id.as_deref() == Some(id))
        {
            return Err(AppError::InvalidInput(tr!(
                "{} has documents; merge it into another vendor instead",
                "{} hat Belege; führe ihn stattdessen mit einem anderen Händler zusammen",
                gone.name
            )));
        }
        Ok(Op::new(
            tr!("Delete Vendor {}", "Händler löschen: {}", gone.name),
            vec![Change::delete(store::VENDORS, &gone)?],
        ))
    })
}
