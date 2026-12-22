use digital_asset_types::dao::name_contains_expr;
use sea_orm::sea_query::{Alias, PostgresQueryBuilder, Query, Value};

fn render(name: &str) -> (String, Vec<Value>) {
    let (sql, values) = Query::select()
        .column(Alias::new("id"))
        .from(Alias::new("t"))
        .and_where(name_contains_expr(name))
        .build(PostgresQueryBuilder);
    (sql, values.0)
}

#[test]
fn name_with_quotes_is_bound_as_a_parameter() {
    let input = "O'Brien's Cats";
    let (sql, values) = render(input);
    assert!(!sql.contains(input), "name inlined into SQL text: {sql}");
    assert!(sql.contains("LIKE $1"), "unexpected SQL: {sql}");
    assert_eq!(
        values,
        vec![Value::String(Some(Box::new(format!("%{input}%"))))]
    );
}

#[test]
fn placeholder_is_renumbered_after_earlier_parameters() {
    let (sql, values) = Query::select()
        .column(Alias::new("id"))
        .from(Alias::new("t"))
        .and_where(sea_orm::sea_query::Expr::col(Alias::new("a")).eq(7i64))
        .and_where(name_contains_expr("abc"))
        .build(PostgresQueryBuilder);
    assert!(sql.contains("LIKE $2"), "unexpected SQL: {sql}");
    assert_eq!(values.0.len(), 2);
}
