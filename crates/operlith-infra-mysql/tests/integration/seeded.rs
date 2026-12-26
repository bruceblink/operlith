use super::*;

#[tokio::test(flavor = "multi_thread")]
async fn seeded_dataset_handles_bulk_large_and_spatial_values() {
    let config = require_env!();
    if !seeded_dataset_enabled() {
        eprintln!("[SKIP] seeded dataset test skipped: OPERLITH_TEST_DATASET != full");
        return;
    }
    let driver = MysqlDriver::new();

    let matrix = driver
        .execute(
            &config,
            &Query::new("SELECT * FROM type_matrix ORDER BY id"),
        )
        .await
        .expect("type_matrix 查询失败");
    assert_eq!(matrix.rows.len(), 3);

    let page = driver
        .execute(
            &config,
            &Query::new(
                "SELECT id, group_id, status, amount, title, payload, binary_token, created_at \
                 FROM bulk_records ORDER BY id LIMIT 5000",
            ),
        )
        .await
        .expect("bulk_records 大分页查询失败");
    assert_eq!(page.rows.len(), 5000);

    let large = driver
        .execute(
            &config,
            &Query::new("SELECT text_value, blob_value FROM large_values WHERE id = 1"),
        )
        .await
        .expect("large_values 查询失败");
    assert!(matches!(&large.rows[0].values[0], Value::Text(value) if value.len() > 1_000_000));
    assert!(matches!(&large.rows[0].values[1], Value::Bytes(value) if value.len() == 1_048_576));

    let spatial = driver
        .execute(
            &config,
            &Query::new("SELECT location, area FROM spatial_samples WHERE id = 1"),
        )
        .await
        .expect("spatial_samples 查询失败");
    assert_eq!(spatial.rows.len(), 1);
    assert!(
        spatial.rows[0]
            .values
            .iter()
            .all(|value| matches!(value, Value::Bytes(bytes) if !bytes.is_empty()))
    );
}
