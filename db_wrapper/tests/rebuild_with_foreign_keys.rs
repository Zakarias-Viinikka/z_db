#![cfg(feature = "testing")]

mod common;
use common::*;

use db_wrapper::testing_mascot::LiveForever;
use protocol::new_table::{ColumnType, ForeignKeyDef, id_column, not_null_unique_col};
use protocol::payload::*;
use protocol::row_col::Col;

// ============================================================
// TABLE MACROS
// ============================================================

// A parent with a unique key and a child that points at it. Real rows in
// both, because the bug only shows up when the child holds rows that
// reference the parent being rebuilt.
macro_rules! create_pages_and_blocks_tables {
    ($db:expr) => {
        create_table(
            "pages",
            vec![
                id_column(),
                not_null_unique_col(ColumnType::Text, "page_id"),
                not_null_text_col("page_status"),
            ],
            $db,
        );
        $db.create_foreign_table(CreateForeignTableIn {
            table_name: "blocks".to_string(),
            columns: vec![id_column(), not_null_text_col("page_ref")],
            foreign_keys: vec![ForeignKeyDef {
                column_name: "page_ref".to_string(),
                referenced_table_name: "pages".to_string(),
                referenced_column_name: "page_id".to_string(),
            }],
        })
        .unwrap();
    };
}

macro_rules! seed_pages_and_blocks {
    ($db:expr) => {
        insert_page("p1", "false", $db);
        insert_page("p2", "true", $db);
        insert_block("p1", $db).unwrap();
        insert_block("p1", $db).unwrap();
        insert_block("p2", $db).unwrap();
    };
}

// ============================================================
// TESTS
// ============================================================

#[test]
fn rebuilding_a_parent_table_keeps_the_child_rows() {
    let db = setup_empty_db();
    create_pages_and_blocks_tables!(&db);
    seed_pages_and_blocks!(&db);

    // Foreign keys are on in the bundled sqlite, so the DROP inside the
    // rebuild used to fail here.
    edit_column(EditColumn {
        table_name: "pages",
        column_name: "page_status",
        new_column: not_null_text_col("page_is_disabled"),
        source: ColumnSource::SameName,
        db: &db,
    })
    .unwrap();

    let result = string_values_in_col(StringValuesInCol {
        table_name: "pages",
        column_name: "page_is_disabled",
        db: &db,
    });
    let expected_result = vec!["false", "true"];
    assert_eq!(result, expected_result);

    let result = row_count(RowCount {
        table_name: "blocks",
        db: &db,
    });
    let expected_result = 3;
    assert_eq!(result, expected_result);
}

#[test]
fn foreign_key_still_enforced_after_the_parent_was_rebuilt() {
    let db = setup_empty_db();
    create_pages_and_blocks_tables!(&db);
    seed_pages_and_blocks!(&db);

    edit_column(EditColumn {
        table_name: "pages",
        column_name: "page_status",
        new_column: not_null_text_col("page_is_disabled"),
        source: ColumnSource::SameName,
        db: &db,
    })
    .unwrap();

    let result = insert_block("no_such_page", &db).is_err();
    let expected_result = true;
    assert_eq!(result, expected_result);
}

// ============================================================
// HELPERS
// ============================================================

fn insert_page(page_id: &str, status: &str, db: &LiveForever) {
    db.insert_data(InsertDataIn {
        table_name: "pages".to_string(),
        values: vec![
            ColumnValue {
                column_name: "page_id".to_string(),
                value: Col::Text(page_id.to_string()),
            },
            ColumnValue {
                column_name: "page_status".to_string(),
                value: Col::Text(status.to_string()),
            },
        ],
    })
    .unwrap();
}

fn insert_block(page_ref: &str, db: &LiveForever) -> Result<(), protocol::error::DbError> {
    db.insert_data(InsertDataIn {
        table_name: "blocks".to_string(),
        values: vec![ColumnValue {
            column_name: "page_ref".to_string(),
            value: Col::Text(page_ref.to_string()),
        }],
    })
}
