        use super::*;
        use operlith_domain::entities::{
            MqttMessageSink, MqttQos, MqttSubscribeRequest, MqttSubscription, MqttProfile,
        };

        #[test]
        fn dynamic_security_commands_keep_secrets_out_of_debug_and_preserve_optional_fields() {
            let client = MosquittoClient {
                username: "operator".into(),
                client_id: None,
                password_configured: false,
                password: Some("secret-password".into()),
                disabled: false,
                text_name: Some("Operator".into()),
                text_description: None,
                groups: Vec::new(),
                roles: Vec::new(),
            };

            let command = client_command(&client, true);
            assert_eq!(command["command"], "modifyClient");
            assert_eq!(command["username"], "operator");
            assert_eq!(command["password"], "secret-password");
            assert!(command.get("clientid").is_none());
            assert!(command.get("textdescription").is_none());
            assert!(!format!("{client:?}").contains("secret-password"));
        }

        #[test]
        fn role_commands_send_the_broker_wildcard_flag_and_supported_acl_types() {
            let role = MosquittoRole {
                role_name: "operator".into(),
                text_name: None,
                text_description: None,
                allow_wildcards_subscriptions: true,
                acls: vec![operlith_domain::entities::MosquittoAcl {
                    acl_type: operlith_domain::entities::MosquittoAclType::SubscribePattern,
                    topic: "devices/%u/#".into(),
                    decision: operlith_domain::entities::MosquittoAclDecision::Allow,
                    priority: 10,
                }],
            };

            let command = role_command(&role, false);
            assert_eq!(command["command"], "createRole");
            assert_eq!(command["allowwildcardsubs"], true);
            assert_eq!(command["acls"][0]["acltype"], "subscribePattern");
        }

        #[test]
        fn dynamic_security_response_errors_are_classified_by_broker_reason() {
            let not_found = match decode_dynamic_security_response(
                br#"{"responses":[{"error":"Client not found"}]}"#,
            ) {
                Err(DomainError::Mqtt(error)) => Some(error.category),
                _ => None,
            };
            assert_eq!(not_found, Some(MqttErrorCategory::NotFound));

            let permission = match decode_dynamic_security_response(
                br#"{"responses":[{"error":"Not authorised"}]}"#,
            ) {
                Err(DomainError::Mqtt(error)) => Some(error.category),
                _ => None,
            };
            assert_eq!(permission, Some(MqttErrorCategory::PermissionDenied));
        }

        #[test]
        fn role_parser_rejects_unsupported_acl_aliases_and_reads_wildcard_flag() {
            let response = serde_json::json!({
                "data": {
                    "roles": [{
                        "rolename": "operator",
                        "allowwildcardsubs": true,
                        "acls": [{
                            "acltype": "subscribePattern",
                            "topic": "devices/%u/#",
                            "allow": true,
                            "priority": 1
                        }]
                    }]
                }
            });
            let allows_wildcards = parse_roles(&response)
                .ok()
                .and_then(|roles| roles.first().map(|role| role.allow_wildcards_subscriptions));
            assert_eq!(allows_wildcards, Some(true));

            let unsupported = serde_json::json!({
                "data": {
                    "roles": [{
                        "rolename": "operator",
                        "acls": [{
                            "acltype": "subscribe",
                            "topic": "devices/#",
                            "allow": true
                        }]
                    }]
                }
            });
            assert!(parse_roles(&unsupported).is_err());
        }

        #[test]
        fn mqtt311_rejects_no_local_before_opening_a_connection() {
            let profile = MqttProfile::new("mqtt311-no-local", "127.0.0.1", 1883);
            let request = MqttSubscribeRequest {
                subscriptions: vec![MqttSubscription {
                    filter: "devices/#".into(),
                    qos: MqttQos::AtLeastOnce,
                    no_local: true,
                }],
            };
            let cancelled = Arc::new(AtomicBool::new(false));
            let sink: MqttMessageSink = Arc::new(|_| {
                operlith_domain::entities::MqttMessageSinkResult::Closed
            });
            let result = smol::block_on(subscribe_v311(
                &profile,
                &request,
                sink,
                Arc::new(|_| {}),
                async_channel::bounded(1).1,
                cancelled,
            ));
            let category = match result {
                Err(DomainError::Mqtt(error)) => Some(error.category),
                _ => None,
            };
            assert_eq!(category, Some(MqttErrorCategory::Unsupported));
        }

        #[tokio::test(flavor = "current_thread")]
        async fn backpressured_subscription_message_is_retried_until_accepted()
        -> std::result::Result<(), String> {
            use std::sync::atomic::{AtomicUsize, Ordering};

            use async_channel::TrySendError;
            use operlith_domain::entities::{MqttMessage, MqttMessageSinkResult, MqttQos};

            let message = MqttMessage {
                topic: "devices/state".into(),
                payload: b"second".to_vec(),
                qos: MqttQos::AtLeastOnce,
                retain: false,
                duplicate: false,
                received_at: chrono::Utc::now(),
                user_properties: Vec::new(),
            };
            let placeholder = MqttMessage {
                payload: b"first".to_vec(),
                ..message.clone()
            };
            let (sender, receiver) = async_channel::bounded(1);
            sender
                .try_send(placeholder)
                .map_err(|error| format!("测试应先填满消息队列：{error}"))?;
            let first_backpressure = Arc::new(tokio::sync::Notify::new());
            let backpressure_signal = first_backpressure.clone();
            let attempts = Arc::new(AtomicUsize::new(0));
            let attempt_counter = attempts.clone();
            let sink: MqttMessageSink = Arc::new(move |message| {
                attempt_counter.fetch_add(1, Ordering::Relaxed);
                match sender.try_send(message) {
                    Ok(()) => MqttMessageSinkResult::Accepted,
                    Err(TrySendError::Full(_)) => {
                        backpressure_signal.notify_one();
                        MqttMessageSinkResult::Backpressured
                    }
                    Err(TrySendError::Closed(_)) => MqttMessageSinkResult::Closed,
                }
            });
            let cancelled = AtomicBool::new(false);
            let delivery = deliver_subscription_message(
                &sink,
                message.clone(),
                &cancelled,
            );
            let release = async {
                first_backpressure.notified().await;
                receiver
                    .recv()
                    .await
                    .map_err(|error| format!("应取出占位消息：{error}"))
            };
            let (accepted, received_placeholder) = tokio::join!(delivery, release);
            let received_placeholder = received_placeholder?;
            assert_eq!(received_placeholder.payload, b"first");
            if !accepted {
                return Err("消息在背压解除前被取消或接收方关闭".into());
            }
            let received_message = receiver
                .recv()
                .await
                .map_err(|error| format!("背压解除后应收到原消息：{error}"))?;
            assert_eq!(received_message.payload, message.payload);
            assert!(attempts.load(Ordering::Relaxed) >= 2);
            Ok(())
        }
