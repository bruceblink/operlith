//! 执行单次查询的语句批次，并管理自动提交连接的生命周期。

use std::time::Instant;

use operlith_domain::entities::{ConnectionConfig, Query, QueryResult, Warning};
use operlith_domain::error::{DomainError, READ_ONLY_MESSAGE, Result};
use operlith_domain::traits::CancelHandle;
use sqlx::pool::PoolConnection;
use sqlx::{Acquire as _, Database, Executor, IntoArguments, Pool};
use tracing::{debug, info, warn};

use super::MAX_QUERY_RESULT_BYTES;
use super::{
    SqlBackend, append_warnings_bounded, get_pool, is_transaction_control_statement, map_err,
    map_query_err, run_dml, run_select,
};
use crate::sql::{
    MAX_SQL_STATEMENTS, first_keyword, inject_limit_if_needed, is_query_returning_rows,
    is_write_statement, split_statements_bounded, sql_has_no_limit_marker,
};

/// 收集批量语句结果，并记录执行结束后是否应关闭当前连接。
pub(super) struct BatchResults {
    pub(super) last_result: QueryResult,
    pub(super) warnings: Vec<Warning>,
    pub(super) affected_rows: u64,
    discard_connection: bool,
}

impl BatchResults {
    pub(super) fn new() -> Self {
        Self {
            last_result: QueryResult {
                columns: Vec::new(),
                column_types: Vec::new(),
                rows: Vec::new(),
                affected_rows: 0,
                elapsed_ms: 0,
                warnings: Vec::new(),
                truncated: false,
            },
            warnings: Vec::new(),
            affected_rows: 0,
            discard_connection: false,
        }
    }
}

pub async fn execute_impl<B>(
    b: &B,
    config: &ConnectionConfig,
    query: &Query,
    handle: Option<CancelHandle>,
) -> Result<QueryResult>
where
    B: SqlBackend,
    for<'q> <B::Db as Database>::Arguments<'q>: IntoArguments<'q, B::Db>,
    for<'c> &'c Pool<B::Db>: Executor<'c, Database = B::Db>,
    for<'c> &'c mut <B::Db as Database>::Connection: Executor<'c, Database = B::Db>,
{
    query.validate()?;
    let start = Instant::now();
    let pool = get_pool(b, config).await?;
    let mut conn: PoolConnection<B::Db> = pool.acquire().await.map_err(|e| map_err(b, e))?;

    b.prepare_for_auto_commit(&mut conn)
        .await
        .map_err(|e| map_err(b, e))?;
    if let Some(h) = &handle {
        b.record_backend_id(&mut conn, h).await;
    }

    if let Some(schema) = query.default_schema.as_deref().filter(|s| !s.is_empty())
        && let Some(use_sql) = b.use_database_sql(schema)
    {
        debug!(
            operation = "sql_query_switch_schema",
            schema, "switching default schema before query"
        );
        // MySQL 的 USE 不支持 prepared statement，需走简单查询。
        conn.execute(use_sql.as_str())
            .await
            .map_err(|e| map_err(b, e))?;
    }

    let statements = split_statements_bounded(&query.sql, b.split_options(), MAX_SQL_STATEMENTS)?;
    if statements.is_empty() {
        return Ok(QueryResult {
            elapsed_ms: start.elapsed().as_millis() as u64,
            ..BatchResults::new().last_result
        });
    }
    validate_statements(config, &statements)?;
    let mut batch = BatchResults::new();
    let result = execute_batch(b, &mut conn, query, &statements, &mut batch).await;
    if batch.discard_connection {
        // 不重放查询。下次请求可取得新连接。
        conn.close_on_drop();
        warn!(operation = "sql_connection_discard", connection_id = %config.id, "discarding connection after query error");
    }
    result?;

    if batch.last_result.rows.is_empty() && batch.last_result.columns.is_empty() {
        batch.last_result.affected_rows = batch.affected_rows;
    }
    let elapsed_ms = start.elapsed().as_millis() as u64;
    info!(
        operation = "sql_query",
        elapsed_ms,
        rows = batch.last_result.rows.len(),
        affected = batch.last_result.affected_rows,
        statements = statements.len(),
        "query completed"
    );
    Ok(QueryResult {
        elapsed_ms,
        warnings: batch.warnings,
        ..batch.last_result
    })
}

fn validate_statements(config: &ConnectionConfig, statements: &[String]) -> Result<()> {
    // 事务控制必须使用专用入口，以便持续持有同一连接。
    if statements
        .iter()
        .any(|statement| is_transaction_control_statement(statement))
    {
        return Err(DomainError::InvalidConfig(
            "请使用事务控制按钮管理事务，不要直接执行 BEGIN、COMMIT、ROLLBACK、SAVEPOINT 或 RELEASE"
                .into(),
        ));
    }

    // 生产模式中任一写语句都会拒绝整批执行；细节仅记日志。
    if config.production
        && let Some(stmt) = statements.iter().find(|s| is_write_statement(s))
    {
        warn!(
            operation = "sql_query_read_only_guard",
            conn = %config.name,
            keyword = first_keyword(stmt).as_deref().unwrap_or("?"),
            "read-only write blocked"
        );
        return Err(DomainError::Forbidden(READ_ONLY_MESSAGE.into()));
    }
    Ok(())
}

async fn execute_batch<B>(
    b: &B,
    conn: &mut PoolConnection<B::Db>,
    query: &Query,
    statements: &[String],
    batch: &mut BatchResults,
) -> Result<()>
where
    B: SqlBackend,
    for<'q> <B::Db as Database>::Arguments<'q>: IntoArguments<'q, B::Db>,
    for<'c> &'c Pool<B::Db>: Executor<'c, Database = B::Db>,
    for<'c> &'c mut <B::Db as Database>::Connection: Executor<'c, Database = B::Db>,
{
    if query.transactional {
        let mut transaction = conn
            .begin()
            .await
            .map_err(|error| map_query_err(b, error, &mut batch.discard_connection))?;
        execute_statements(b, &mut transaction, query, statements, batch).await?;
        transaction
            .commit()
            .await
            .map_err(|error| map_query_err(b, error, &mut batch.discard_connection))
    } else {
        execute_statements(b, conn, query, statements, batch).await
    }
}

pub(super) async fn execute_statements<B>(
    b: &B,
    conn: &mut <B::Db as Database>::Connection,
    query: &Query,
    statements: &[String],
    batch: &mut BatchResults,
) -> Result<()>
where
    B: SqlBackend,
    for<'q> <B::Db as Database>::Arguments<'q>: IntoArguments<'q, B::Db>,
    for<'c> &'c Pool<B::Db>: Executor<'c, Database = B::Db>,
    for<'c> &'c mut <B::Db as Database>::Connection: Executor<'c, Database = B::Db>,
{
    let user_disabled_limit = sql_has_no_limit_marker(&query.sql);
    for (i, stmt) in statements.iter().enumerate() {
        let trimmed = stmt.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        let is_select = is_query_returning_rows(trimmed);
        let injected = if is_select && !user_disabled_limit {
            inject_limit_if_needed(trimmed, query.auto_limit)
        } else {
            None
        };
        let effective_sql: &str = injected.as_deref().unwrap_or(stmt.as_str());
        let mut result = if is_select {
            let max_result_bytes = query
                .result_byte_limit
                .map_or(MAX_QUERY_RESULT_BYTES, |limit| {
                    u64::try_from(limit).unwrap_or(MAX_QUERY_RESULT_BYTES)
                });
            run_select::<B>(
                b,
                conn,
                effective_sql,
                max_result_bytes,
                &mut batch.discard_connection,
            )
            .await?
        } else {
            run_dml::<B>(b, conn, effective_sql, &mut batch.discard_connection).await?
        };
        if !is_select {
            batch.affected_rows = batch.affected_rows.saturating_add(result.affected_rows);
        }
        append_warnings_bounded(&mut batch.warnings, std::mem::take(&mut result.warnings));
        append_warnings_bounded(&mut batch.warnings, b.fetch_warnings(conn).await);
        if i + 1 == statements.len() {
            batch.last_result = result;
        }
    }
    Ok(())
}
