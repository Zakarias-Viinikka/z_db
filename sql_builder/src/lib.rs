use protocol::error::DbError;
use protocol::new_table::ColumnDef;
use protocol::new_table::ForeignKeyDef;
use protocol::payload::JoinType;
use protocol::payload::{SelectArgument, SelectArguments};
use protocol::row_col;

// Builds CREATE TABLE SQL from a caller-supplied column list (replaces the old Table/Column version).
pub fn generate_create_table_sql(table_name: &str, columns: &[ColumnDef]) -> String {
    generate_create_table_sql_with_unique_groups(table_name, columns, &[], &[])
}

// Same as generate_create_table_sql, but also takes:
// - groups of column names that should become composite UNIQUE(...) table constraints
// - a composite primary key column list, for PRIMARY KEY(...) spanning multiple columns
//   (a single-column PK still goes through each ColumnDef's `primary_key` flag)
pub fn generate_create_table_sql_with_unique_groups(
    table_name: &str,
    columns: &[ColumnDef],
    unique_groups: &[Vec<String>],
    primary_key_group: &[String],
) -> String {
    let mut col_defs = Vec::new();
    for col in columns {
        let mut def = format!("{} {}", quote_ident(&col.name), col.column_type);
        if col.primary_key {
            def.push_str(" PRIMARY KEY");
        }
        if col.autoincrement {
            def.push_str(" AUTOINCREMENT");
        }
        if col.not_null {
            def.push_str(" NOT NULL");
        }
        if col.unique {
            def.push_str(" UNIQUE");
        }
        if !col.default_value.is_empty() {
            def.push_str(&format!(" DEFAULT {}", col.default_value));
        }
        col_defs.push(def);
    }

    if !primary_key_group.is_empty() {
        let cols = primary_key_group
            .iter()
            .map(|c| quote_ident(c))
            .collect::<Vec<_>>()
            .join(", ");
        col_defs.push(format!("PRIMARY KEY ({})", cols));
    }

    for group in unique_groups {
        let cols = group
            .iter()
            .map(|c| quote_ident(c))
            .collect::<Vec<_>>()
            .join(", ");
        col_defs.push(format!("UNIQUE ({})", cols));
    }

    format!(
        "CREATE TABLE IF NOT EXISTS {} ({});",
        quote_ident(table_name),
        col_defs.join(", ")
    )
}

pub fn generate_create_foreign_table_sql(
    table_name: &str,
    columns: &[ColumnDef],
    foreign_keys: &[ForeignKeyDef],
) -> String {
    let mut col_defs = Vec::new();
    for col in columns {
        let mut def = format!("{} {}", quote_ident(&col.name), col.column_type);
        if col.primary_key {
            def.push_str(" PRIMARY KEY");
        }
        if col.autoincrement {
            def.push_str(" AUTOINCREMENT");
        }
        if col.not_null {
            def.push_str(" NOT NULL");
        }
        if col.unique {
            def.push_str(" UNIQUE");
        }
        if !col.default_value.is_empty() {
            def.push_str(&format!(" DEFAULT {}", col.default_value));
        }
        col_defs.push(def);
    }

    let fk_defs: Vec<String> = foreign_keys
        .iter()
        .map(|fk| {
            format!(
                "FOREIGN KEY ({}) REFERENCES {}({})",
                quote_ident(&fk.column_name),
                quote_ident(&fk.referenced_table_name),
                quote_ident(&fk.referenced_column_name)
            )
        })
        .collect();

    let mut all_defs = col_defs;
    all_defs.extend(fk_defs);

    format!(
        "CREATE TABLE IF NOT EXISTS {} ({});",
        quote_ident(table_name),
        all_defs.join(", ")
    )
}

pub fn generate_add_column_sql(table_name: &str, column: &ColumnDef) -> String {
    let mut def = format!("{} {}", quote_ident(&column.name), column.column_type);
    if column.primary_key {
        def.push_str(" PRIMARY KEY");
    }
    if column.autoincrement {
        def.push_str(" AUTOINCREMENT");
    }
    if column.not_null {
        def.push_str(" NOT NULL");
    }
    if column.unique {
        def.push_str(" UNIQUE");
    }
    if !column.default_value.is_empty() {
        def.push_str(&format!(" DEFAULT {}", column.default_value));
    }

    format!(
        "ALTER TABLE {} ADD COLUMN {};",
        quote_ident(table_name),
        def
    )
}

pub fn generate_drop_column_sql(table_name: &str, column_name: &str) -> String {
    format!(
        "ALTER TABLE {} DROP COLUMN {};",
        quote_ident(table_name),
        quote_ident(column_name)
    )
}

// Builds INSERT SQL from (column, value) pairs - replaces the old positional
// Table/Vec<String> version. Order comes from the pairs themselves, not two
// separately-ordered lists, so columns and values can't drift apart.
pub fn generate_insert_sql(table_name: &str, values: Vec<(String, row_col::Col)>) -> String {
    let columns: Vec<String> = values.iter().map(|(col, _)| quote_ident(col)).collect();

    let quoted_values: Vec<String> = values
        .iter()
        .map(|(_, value)| col_to_sql_literal(value))
        .collect();

    format!(
        "INSERT INTO {} ({}) VALUES ({});",
        quote_ident(table_name),
        columns.join(", "),
        quoted_values.join(", ")
    )
}

// Same as generate_insert_sql, but appends RETURNING <col> so the caller can
// read back a value from the row that was just inserted, in one statement.
pub fn generate_insert_sql_returning(
    table_name: &str,
    values: Vec<(String, row_col::Col)>,
    column_to_return: &str,
) -> String {
    let columns: Vec<String> = values.iter().map(|(col, _)| quote_ident(col)).collect();

    let quoted_values: Vec<String> = values
        .iter()
        .map(|(_, value)| col_to_sql_literal(value))
        .collect();

    format!(
        "INSERT INTO {} ({}) VALUES ({}) RETURNING {};",
        quote_ident(table_name),
        columns.join(", "),
        quoted_values.join(", "),
        quote_ident(column_to_return)
    )
}

pub fn generate_delete_sql(table_name: &str, id: &str) -> String {
    format!("DELETE FROM {} WHERE id = {};", quote_ident(table_name), id)
}

pub fn generate_delete_where_sql(
    table_name: &str,
    arguments: &SelectArguments,
) -> Result<String, DbError> {
    if would_delete_everything(arguments) {
        return Err(DbError::SqlExecuteFail(
            "generate_delete_where_sql: refusing unbounded DELETE; use generate_delete_all_rows_sql instead"
                .to_string(),
        ));
    }

    Ok(format!(
        "DELETE FROM {}{};",
        quote_ident(table_name),
        to_sql_condition(arguments)
    ))
}

fn would_delete_everything(arguments: &SelectArguments) -> bool {
    match arguments {
        SelectArguments::Single(arg) => matches!(arg, SelectArgument::All),
        SelectArguments::Two { first, second, .. } => {
            matches!(first, SelectArgument::All) && matches!(second, SelectArgument::All)
        }
        SelectArguments::Three {
            first,
            second,
            third,
            ..
        } => {
            matches!(first, SelectArgument::All)
                && matches!(second, SelectArgument::All)
                && matches!(third, SelectArgument::All)
        }
    }
}

pub fn generate_update_sql_typed(
    table_name: &str,
    id: usize,
    column: &str,
    new_value: &row_col::Col,
) -> String {
    let quoted_table = quote_ident(table_name);
    let quoted_column = quote_ident(column);
    let value_literal = col_to_sql_literal(new_value);

    let col_and_val = format!("{} = {}", quoted_column, value_literal);

    format!(
        "UPDATE {table} SET {col_and_val} WHERE id = {id};",
        table = quoted_table,
        col_and_val = col_and_val,
        id = id
    )
}

pub fn generate_update_sql_where(
    table_name: &str,
    where_clause: &SelectArguments,
    column: &str,
    new_value: &row_col::Col,
) -> String {
    let value_literal = col_to_sql_literal(new_value);
    format!(
        "UPDATE {} SET {} = {}{};",
        quote_ident(table_name),
        quote_ident(column),
        value_literal,
        to_sql_condition(where_clause)
    )
}

pub fn generate_read_from_table_sql(
    table_name: impl AsRef<str>,
    where_clause: impl AsRef<str>,
    columns_to_read: &[impl AsRef<str>],
) -> String {
    let valid_columns: Vec<&str> = columns_to_read
        .iter()
        .filter(|c| !c.as_ref().is_empty())
        .map(|c| c.as_ref())
        .collect();

    let columns = if valid_columns.is_empty() {
        "*".to_string()
    } else {
        valid_columns
            .iter()
            .map(|c| quote_ident(c))
            .collect::<Vec<_>>()
            .join(", ")
    };

    format!(
        "SELECT {} FROM {}{};",
        columns,
        quote_ident(table_name.as_ref()),
        where_clause.as_ref()
    )
}

pub fn generate_get_data_by_order_sql(
    table_name: impl AsRef<str>,
    where_clause: impl AsRef<str>,
    columns_to_read: &[impl AsRef<str>],
    order_by: &str,
) -> String {
    let valid_columns: Vec<&str> = columns_to_read
        .iter()
        .filter(|c| !c.as_ref().is_empty())
        .map(|c| c.as_ref())
        .collect();

    let columns = if valid_columns.is_empty() {
        "*".to_string()
    } else {
        valid_columns
            .iter()
            .map(|c| quote_ident(c))
            .collect::<Vec<_>>()
            .join(", ")
    };

    format!(
        "SELECT {} FROM {}{} ORDER BY {};",
        columns,
        quote_ident(table_name.as_ref()),
        where_clause.as_ref(),
        order_by
    )
}

pub fn generate_get_data_by_order_and_skip_first_x_sql(
    table_name: impl AsRef<str>,
    where_clause: impl AsRef<str>,
    columns_to_read: &[impl AsRef<str>],
    order_by: &str,
    skip_first_x: u64,
) -> String {
    let valid_columns: Vec<&str> = columns_to_read
        .iter()
        .filter(|c| !c.as_ref().is_empty())
        .map(|c| c.as_ref())
        .collect();

    let columns = if valid_columns.is_empty() {
        "*".to_string()
    } else {
        valid_columns
            .iter()
            .map(|c| quote_ident(c))
            .collect::<Vec<_>>()
            .join(", ")
    };

    format!(
        "SELECT {} FROM {}{} ORDER BY {} LIMIT -1 OFFSET {};",
        columns,
        quote_ident(table_name.as_ref()),
        where_clause.as_ref(),
        order_by,
        skip_first_x
    )
}

fn col_to_sql_literal(value: &row_col::Col) -> String {
    match value {
        row_col::Col::Null(_) => "NULL".to_string(),
        row_col::Col::Integer(i) => i.to_string(),
        row_col::Col::Real(f) => f.to_string(),
        row_col::Col::Text(s) => format!("'{}'", sanitize(s)),
        row_col::Col::Blob(bytes) => {
            let hex: String = bytes.iter().map(|b| format!("{:02X}", b)).collect();
            format!("X'{}'", hex)
        }
    }
}

fn sanitize(input: &str) -> String {
    input.replace("'", "''")
}

pub fn quote_ident(ident: &str) -> String {
    format!("\"{}\"", ident.replace('"', "\"\""))
}

pub fn quote_sql_string(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn to_sql_condition(arguments: &SelectArguments) -> String {
    match arguments {
        SelectArguments::Single(arg) => match render_condition(arg) {
            Some(cond) => format!(" WHERE {}", cond),
            None => String::new(),
        },
        SelectArguments::Two {
            first,
            join,
            second,
        } => {
            let a = render_condition(first).unwrap_or_default();
            let b = render_condition(second).unwrap_or_default();
            if a.is_empty() {
                if b.is_empty() {
                    String::new()
                } else {
                    format!(" WHERE {}", b)
                }
            } else if b.is_empty() {
                format!(" WHERE {}", a)
            } else {
                let joiner = match join {
                    JoinType::And => "AND",
                    JoinType::Or => "OR",
                };
                format!(" WHERE {} {} {}", a, joiner, b)
            }
        }
        SelectArguments::Three {
            first,
            join,
            second,
            join2,
            third,
        } => {
            let j1 = match join {
                JoinType::And => "AND",
                JoinType::Or => "OR",
            };
            let j2 = match join2 {
                JoinType::And => "AND",
                JoinType::Or => "OR",
            };

            let slots = [
                (render_condition(first), None),
                (render_condition(second), Some(j1)),
                (render_condition(third), Some(j2)),
            ];

            let present: Vec<(String, &str)> = slots
                .into_iter()
                .filter_map(|(cond, joiner)| cond.map(|c| (c, joiner.unwrap_or(""))))
                .collect();

            if present.is_empty() {
                String::new()
            } else {
                let mut out = present[0].0.clone();
                for (cond, joiner) in &present[1..] {
                    out.push(' ');
                    out.push_str(joiner);
                    out.push(' ');
                    out.push_str(cond);
                }
                format!(" WHERE {}", out)
            }
        }
    }
}

fn render_condition(arg: &SelectArgument) -> Option<String> {
    match arg {
        SelectArgument::XEqualY { x, y } => {
            Some(format!("{} = {}", quote_ident(x), quote_sql_string(y)))
        }
        SelectArgument::XNotEqualY { x, y } => {
            Some(format!("{} != {}", quote_ident(x), quote_sql_string(y)))
        }
        SelectArgument::XGreaterThanY { x, y } => {
            Some(format!("{} > {}", quote_ident(x), quote_sql_string(y)))
        }
        SelectArgument::XLessThanY { x, y } => {
            Some(format!("{} < {}", quote_ident(x), quote_sql_string(y)))
        }
        SelectArgument::XGreaterThanOrEqualY { x, y } => {
            Some(format!("{} >= {}", quote_ident(x), quote_sql_string(y)))
        }
        SelectArgument::XLessThanOrEqualY { x, y } => {
            Some(format!("{} <= {}", quote_ident(x), quote_sql_string(y)))
        }
        SelectArgument::XLikeY { x, y } => {
            Some(format!("{} LIKE {}", quote_ident(x), quote_sql_string(y)))
        }
        SelectArgument::XInY { x, y } => {
            let values: Vec<String> = y.iter().map(|v| quote_sql_string(v)).collect();
            Some(format!("{} IN ({})", quote_ident(x), values.join(", ")))
        }
        SelectArgument::All => None,
    }
}

//---
// fts5
//---
//both are untested for now
pub fn create_fts5_sql_builder(source_table_name: &str, columns: &[String]) -> String {
    let fts_table_name = format!("fts5_{}", source_table_name);
    let quoted_table = quote_ident(&fts_table_name);
    let quoted_source = quote_ident(source_table_name);

    let quoted_columns: Vec<String> = columns.iter().map(|c| quote_ident(c)).collect();
    let columns_joined = quoted_columns.join(", ");

    format!(
        "CREATE VIRTUAL TABLE {table} USING fts5({columns}, content={source}, content_rowid='id', tokenize='trigram');",
        table = quoted_table,
        columns = columns_joined,
        source = quoted_source
    )
}

pub fn search_fts5_sql_builder(source_table_name: &str, text_to_lookup: &str) -> String {
    let fts_table_name = quote_ident(&format!("fts5_{}", source_table_name));
    let query = text_to_lookup
        .split_whitespace()
        .map(|word| {
            let escaped_word = word.replace('"', "\"\"");
            format!("\"{}\"", escaped_word)
        })
        .collect::<Vec<_>>()
        .join(" AND ");
    let quoted_query = quote_sql_string(&query);
    format!(
        "SELECT rowid, * FROM {table} WHERE {table} MATCH {query} ORDER BY rank;",
        table = fts_table_name,
        query = quoted_query
    )
}

pub fn generate_count_all_rows_sql(table_name: &str) -> String {
    format!("SELECT COUNT(*) FROM {};", quote_ident(table_name))
}

pub fn create_fts5_triggers_sql_builder(
    source_table_name: &str,
    fts_table_name: &str,
    column_name: &str,
) -> String {
    let source_table = quote_ident(source_table_name);
    let fts_table = quote_ident(fts_table_name);
    let column = quote_ident(column_name);
    let insert_trigger = quote_ident(&format!("{}_{}_insert", fts_table_name, column_name));
    let update_trigger = quote_ident(&format!("{}_{}_update", fts_table_name, column_name));
    let delete_trigger = quote_ident(&format!("{}_{}_delete", fts_table_name, column_name));

    format!(
        "CREATE TRIGGER IF NOT EXISTS {insert_trigger} AFTER INSERT ON {source_table} BEGIN INSERT INTO {fts_table}(rowid, {column}) VALUES (new.rowid, new.{column}); END;
CREATE TRIGGER IF NOT EXISTS {update_trigger} AFTER UPDATE ON {source_table} BEGIN INSERT INTO {fts_table}({fts_table}, rowid, {column}) VALUES ('delete', old.rowid, old.{column}); INSERT INTO {fts_table}(rowid, {column}) VALUES (new.rowid, new.{column}); END;
CREATE TRIGGER IF NOT EXISTS {delete_trigger} AFTER DELETE ON {source_table} BEGIN INSERT INTO {fts_table}({fts_table}, rowid, {column}) VALUES ('delete', old.rowid, old.{column}); END;",
        insert_trigger = insert_trigger,
        update_trigger = update_trigger,
        delete_trigger = delete_trigger,
        source_table = source_table,
        fts_table = fts_table,
        column = column,
    )
}

pub fn generate_delete_all_rows_sql(table_name: &str) -> String {
    format!("DELETE FROM {};", quote_ident(table_name))
}

pub fn generate_count_rows_sql(table_name: &str, arguments: &SelectArguments) -> String {
    format!(
        "SELECT COUNT(*) FROM {}{};",
        quote_ident(table_name),
        to_sql_condition(arguments)
    )
}
