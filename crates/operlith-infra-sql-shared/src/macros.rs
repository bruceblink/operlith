//! `impl_driver_for!` 宏：把 SqlBackend 实现展开成 Driver。orphan rule 不允许 blanket impl，所以走宏。
//! 调宏的类型须实现 SqlBackend + Clone + Send + Sync + 'static（Clone 用于跨 runtime 派发，O(1) Arc 计数）

#[macro_export]
macro_rules! impl_driver_for {
    ($ty:ty) => {
        #[::async_trait::async_trait]
        impl ::operlith_domain::traits::Driver for $ty {
            fn name(&self) -> &'static str {
                <$ty as $crate::SqlBackend>::name(self)
            }

            async fn test_connection(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
            ) -> ::operlith_domain::error::Result<()> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                $crate::run_in_tokio(async move {
                    $crate::test_connection_impl(&this, &config).await
                })
                .await
            }

            async fn server_version(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
            ) -> ::operlith_domain::error::Result<::std::string::String> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                $crate::run_in_tokio(async move {
                    $crate::server_version_impl(&this, &config).await
                })
                .await
            }

            async fn execute(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                query: &::operlith_domain::entities::Query,
            ) -> ::operlith_domain::error::Result<::operlith_domain::entities::QueryResult> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let query = query.clone();
                $crate::run_in_tokio(async move {
                    $crate::execute_impl(&this, &config, &query, None).await
                })
                .await
            }

            async fn execute_cancellable(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                query: &::operlith_domain::entities::Query,
                handle: ::operlith_domain::traits::CancelHandle,
            ) -> ::operlith_domain::error::Result<::operlith_domain::entities::QueryResult> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let query = query.clone();
                $crate::run_in_tokio(async move {
                    $crate::execute_impl(&this, &config, &query, ::std::option::Option::Some(handle))
                        .await
                })
                .await
            }

            async fn begin_transaction(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
            ) -> ::operlith_domain::error::Result<::operlith_domain::entities::TransactionId> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                $crate::run_in_tokio(async move {
                    $crate::begin_transaction_impl(&this, &config).await
                })
                .await
            }

            async fn execute_in_transaction(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                transaction: &::operlith_domain::entities::TransactionId,
                query: &::operlith_domain::entities::Query,
            ) -> ::operlith_domain::error::Result<::operlith_domain::entities::QueryResult> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let transaction = transaction.clone();
                let query = query.clone();
                $crate::run_in_tokio(async move {
                    $crate::execute_in_transaction_impl(&this, &config, &transaction, &query).await
                })
                .await
            }

            async fn commit_transaction(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                transaction: &::operlith_domain::entities::TransactionId,
            ) -> ::operlith_domain::error::Result<()> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let transaction = transaction.clone();
                $crate::run_in_tokio(async move {
                    $crate::commit_transaction_impl(&this, &config, &transaction).await
                })
                .await
            }

            async fn rollback_transaction(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                transaction: &::operlith_domain::entities::TransactionId,
            ) -> ::operlith_domain::error::Result<()> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let transaction = transaction.clone();
                $crate::run_in_tokio(async move {
                    $crate::rollback_transaction_impl(&this, &config, &transaction).await
                })
                .await
            }

            async fn create_savepoint(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                transaction: &::operlith_domain::entities::TransactionId,
                name: &str,
            ) -> ::operlith_domain::error::Result<()> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let transaction = transaction.clone();
                let name = name.to_owned();
                $crate::run_in_tokio(async move {
                    $crate::create_savepoint_impl(&this, &config, &transaction, &name).await
                })
                .await
            }

            async fn rollback_to_savepoint(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                transaction: &::operlith_domain::entities::TransactionId,
                name: &str,
            ) -> ::operlith_domain::error::Result<()> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let transaction = transaction.clone();
                let name = name.to_owned();
                $crate::run_in_tokio(async move {
                    $crate::rollback_to_savepoint_impl(&this, &config, &transaction, &name).await
                })
                .await
            }

            async fn release_savepoint(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                transaction: &::operlith_domain::entities::TransactionId,
                name: &str,
            ) -> ::operlith_domain::error::Result<()> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let transaction = transaction.clone();
                let name = name.to_owned();
                $crate::run_in_tokio(async move {
                    $crate::release_savepoint_impl(&this, &config, &transaction, &name).await
                })
                .await
            }

            async fn cancel_query(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                thread_id: u64,
            ) -> ::operlith_domain::error::Result<()> {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                $crate::run_in_tokio(async move {
                    $crate::cancel_query_impl(&this, &config, thread_id).await
                })
                .await
            }

            async fn list_schemas(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
            ) -> ::operlith_domain::error::Result<::std::vec::Vec<::operlith_domain::entities::Schema>>
            {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                $crate::run_in_tokio(async move {
                    $crate::list_schemas_impl(&this, &config).await
                })
                .await
            }

            async fn list_server_objects(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
            ) -> ::operlith_domain::error::Result<
                ::std::vec::Vec<::operlith_domain::entities::ServerObjectGroup>,
            > {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                $crate::run_in_tokio(async move {
                    $crate::list_server_objects_impl(&this, &config).await
                })
                .await
            }

            async fn list_virtual_views(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
            ) -> ::operlith_domain::error::Result<
                ::std::vec::Vec<::operlith_domain::entities::VirtualView>,
            > {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                $crate::run_in_tokio(async move {
                    $crate::list_virtual_views_impl(&this, &config).await
                })
                .await
            }

            fn virtual_view_query(&self, name: &str) -> Option<String> {
                <$ty as $crate::SqlBackend>::virtual_view_query(self, name)
            }

            async fn list_tables(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                schema: &str,
            ) -> ::operlith_domain::error::Result<::std::vec::Vec<::operlith_domain::entities::Table>>
            {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let schema = schema.to_string();
                $crate::run_in_tokio(async move {
                    $crate::list_tables_impl(&this, &config, &schema).await
                })
                .await
            }

            async fn list_columns(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                schema: &str,
                table: &str,
            ) -> ::operlith_domain::error::Result<::std::vec::Vec<::operlith_domain::entities::Column>>
            {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let schema = schema.to_string();
                let table = table.to_string();
                $crate::run_in_tokio(async move {
                    $crate::list_columns_impl(&this, &config, &schema, &table).await
                })
                .await
            }

            async fn list_indexes(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                schema: &str,
                table: &str,
            ) -> ::operlith_domain::error::Result<::std::vec::Vec<::operlith_domain::entities::Index>>
            {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let schema = schema.to_string();
                let table = table.to_string();
                $crate::run_in_tokio(async move {
                    $crate::list_indexes_impl(&this, &config, &schema, &table).await
                })
                .await
            }

            async fn list_foreign_keys(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                schema: &str,
                table: &str,
            ) -> ::operlith_domain::error::Result<
                ::std::vec::Vec<::operlith_domain::entities::ForeignKey>,
            > {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let schema = schema.to_string();
                let table = table.to_string();
                $crate::run_in_tokio(async move {
                    $crate::list_foreign_keys_impl(&this, &config, &schema, &table).await
                })
                .await
            }

            async fn list_triggers(
                &self,
                config: &::operlith_domain::entities::ConnectionConfig,
                schema: &str,
                table: &str,
            ) -> ::operlith_domain::error::Result<
                ::std::vec::Vec<::operlith_domain::entities::Trigger>,
            > {
                let this = <$ty as ::std::clone::Clone>::clone(self);
                let config = config.clone();
                let schema = schema.to_string();
                let table = table.to_string();
                $crate::run_in_tokio(async move {
                    $crate::list_triggers_impl(&this, &config, &schema, &table).await
                })
                .await
            }

            fn evict_pool(&self, id: &::operlith_domain::entities::ConnectionId) {
                let transactions = <$ty as $crate::SqlBackend>::transaction_store(self);
                if transactions.has_active(id) {
                    // The UI executor may call this method outside Tokio. Keep the
                    // transaction and its leased connection alive until commit or
                    // rollback instead of dropping a PoolConnection on that thread.
                    ::tracing::warn!(
                        operation = "sql_pool_evict_skipped",
                        connection_id = %id,
                        reason = "active_transaction",
                        "pool eviction skipped while a transaction is active"
                    );
                    return;
                }
                // PoolCache 内部 DashMap，同步操作，不走 tokio
                <$ty as $crate::SqlBackend>::cache(self).evict(id);
                transactions.clear_connection(id);
                // 该连接的 SSH 隧道一并关闭（编辑配置后下次建连按新参数重建）
                ::operlith_infra_tunnel::evict(id);
            }

            fn has_active_transaction(
                &self,
                id: &::operlith_domain::entities::ConnectionId,
            ) -> bool {
                <$ty as $crate::SqlBackend>::transaction_store(self).has_active(id)
            }
        }
    };
}
