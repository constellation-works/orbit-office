//! Privacy routing against two loopback servers: a hosted fake standing in
//! for `api.meta.ai` and a company private endpoint.

use office_common::Sensitivity;
use office_core::domain::endpoint::{Capability, EndpointKind};
use office_core::ports::{ExtractRequest, ImageRequest, Models, TranscribeRequest};
use serde_json::json;

use super::lib::{
    FIXTURE_TOKEN, FakeServer, PRIVATE_MODEL, bound_hosted_key, bound_token, chat_reply, client,
    client_as_stored, hosted_config, open_weights, open_weights_with,
};

fn extract(sensitivity: Sensitivity) -> ExtractRequest {
    ExtractRequest {
        tier: office_core::ports::ModelTier::Standard,
        text: "sensitive minutes".into(),
        schema: json!({"type": "object"}),
        sensitivity,
    }
}

fn image(sensitivity: Sensitivity) -> ImageRequest {
    ImageRequest {
        image: b"fake-png".to_vec(),
        mime: "image/png".into(),
        prompt: "Read the receipt total as JSON.".into(),
        sensitivity,
    }
}

fn audio(sensitivity: Sensitivity) -> TranscribeRequest {
    TranscribeRequest {
        audio: b"fake-audio".to_vec(),
        duration_seconds: 1,
        mime: "audio/wav".into(),
        sensitivity,
        language: None,
    }
}

/// Each private operation's route, model and the first request it sent.
fn every_private_operation(models: &dyn Models) -> Vec<(String, String)> {
    let extracted = models
        .extract(&extract(Sensitivity::Private))
        .expect("private extract");
    let read = models
        .read_image(&image(Sensitivity::Private))
        .expect("private image read");
    let transcribed = models
        .transcribe(&audio(Sensitivity::Private))
        .expect("private transcription");
    [
        extracted.derived_by,
        read.derived_by,
        transcribed.derived_by,
    ]
    .into_iter()
    .map(|derived| (derived.route.to_string(), derived.model))
    .collect()
}

#[test]
fn every_private_operation_reaches_the_configured_company_endpoint() {
    let meta = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let company = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let mut config = hosted_config(&meta.base_url);
    config.open_weights = Some(open_weights(&company.base_url));
    let models = client(config);

    let routes = every_private_operation(&models);

    let expected = ("private:company".to_string(), PRIVATE_MODEL.to_string());
    assert_eq!(routes, vec![expected.clone(), expected.clone(), expected]);
    let requests = company.requests();
    assert_eq!(requests.len(), 3);
    for request in &requests {
        assert_eq!(request.path, "/v1/chat/completions");
        assert_eq!(
            request.authorization.as_deref(),
            Some("Bearer test-open-weights-token")
        );
        assert!(request.body.contains(PRIVATE_MODEL));
    }
    assert!(requests[1].body.contains("image_url"));
    assert!(requests[2].body.contains("input_audio"));
    assert!(
        meta.requests().is_empty(),
        "private material reached the hosted API"
    );
}

#[test]
fn the_route_names_the_configured_endpoint_kind() {
    for (kind, route) in [
        (EndpointKind::Provider, "private:provider"),
        (EndpointKind::OwnHardware, "private:own_hardware"),
    ] {
        let company = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
        let mut config = hosted_config("http://127.0.0.1:1/v1");
        let mut block = open_weights(&company.base_url);
        block.kind = kind;
        config.open_weights = Some(block);
        let derived = client(config)
            .extract(&extract(Sensitivity::Private))
            .expect("extract")
            .derived_by;
        assert_eq!(derived.route.to_string(), route);
    }
}

#[test]
fn sends_normal_material_to_the_hosted_endpoint_and_records_hosted() {
    let meta = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let company = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let mut config = hosted_config(&meta.base_url);
    config.open_weights = Some(open_weights(&company.base_url));
    let models = client(config);

    let routed = models
        .extract(&extract(Sensitivity::Normal))
        .expect("extract");
    assert_eq!(routed.derived_by.route.to_string(), "hosted");
    assert_eq!(routed.derived_by.model, crate::DEFAULT_HOSTED_MODEL);
    assert_eq!(meta.requests().len(), 1);
    assert!(company.requests().is_empty());
}

#[test]
fn reaches_an_ipv6_loopback_private_endpoint() {
    let company = FakeServer::start_ipv6(200, chat_reply(r#"{"ok":true}"#));
    let meta = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let mut config = hosted_config(&meta.base_url);
    config.open_weights = Some(open_weights(&company.base_url));
    let models = client(config);

    let value = models
        .extract(&extract(Sensitivity::Private))
        .expect("extract")
        .value;
    assert_eq!(value, json!({"ok": true}));
    assert_eq!(company.requests().len(), 1);
    assert!(meta.requests().is_empty());
}

#[test]
fn every_private_operation_is_refused_without_an_endpoint_and_nothing_goes_hosted() {
    let meta = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let models = client(hosted_config(&meta.base_url));

    let errors = [
        models.extract(&extract(Sensitivity::Private)).map(|_| ()),
        models.read_image(&image(Sensitivity::Private)).map(|_| ()),
        models.transcribe(&audio(Sensitivity::Private)).map(|_| ()),
    ];
    for result in errors {
        let error = result.expect_err("private without an endpoint is refused");
        assert_eq!(error.code(), "private_endpoint_unconfigured");
        assert!(!error.retryable());
    }
    assert!(
        meta.requests().is_empty(),
        "refused private material must not fall back to the hosted endpoint"
    );
}

#[test]
fn an_endpoint_that_has_not_passed_the_text_check_is_never_routed_to() {
    for capabilities in [
        None,
        Some(&[][..]),
        Some(&[Capability::Image, Capability::Audio][..]),
    ] {
        let meta = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
        let company = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
        let mut config = hosted_config(&meta.base_url);
        config.open_weights = Some(open_weights_with(&company.base_url, capabilities));
        let models = client(config);

        for result in [
            models.extract(&extract(Sensitivity::Private)).map(|_| ()),
            models.read_image(&image(Sensitivity::Private)).map(|_| ()),
            models.transcribe(&audio(Sensitivity::Private)).map(|_| ()),
        ] {
            let error = result.expect_err("unverified endpoint");
            assert_eq!(
                error.code(),
                "private_endpoint_unverified",
                "{capabilities:?}"
            );
        }
        assert!(
            company.requests().is_empty(),
            "unverified endpoint was contacted"
        );
        assert!(meta.requests().is_empty());
    }
}

#[test]
fn a_missing_modality_is_refused_by_name_before_any_request() {
    let meta = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let company = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let mut config = hosted_config(&meta.base_url);
    config.open_weights = Some(open_weights_with(
        &company.base_url,
        Some(&[Capability::Text]),
    ));
    let models = client(config);

    let image_error = models
        .read_image(&image(Sensitivity::Private))
        .expect_err("no image capability");
    assert_eq!(image_error.code(), "private_media_unsupported");
    assert!(image_error.to_string().contains("needs: image"));
    let audio_error = models
        .transcribe(&audio(Sensitivity::Private))
        .expect_err("no audio capability");
    assert_eq!(audio_error.code(), "private_media_unsupported");
    assert!(audio_error.to_string().contains("needs: audio"));
    assert!(company.requests().is_empty());

    models
        .extract(&extract(Sensitivity::Private))
        .expect("text still routes");
    assert_eq!(company.requests().len(), 1);
    assert!(meta.requests().is_empty());
}

#[test]
fn refuses_private_material_aimed_at_the_hosted_meta_host() {
    let mut config = hosted_config("http://127.0.0.1:9/v1");
    config.open_weights = Some(open_weights("https://api.meta.ai/v1"));
    let models = client(config);

    let error = models
        .extract(&extract(Sensitivity::Private))
        .expect_err("meta is never the private endpoint");
    assert_eq!(error.code(), "model_host_not_allowed");
    assert!(!error.retryable());
    assert!(!error.to_string().contains("test-meta-key"));
}

#[test]
fn refuses_a_plain_http_private_endpoint_off_loopback() {
    let mut config = hosted_config("http://127.0.0.1:9/v1");
    config.open_weights = Some(open_weights("http://muse.internal.acme.example/v1"));
    let models = client(config);

    let error = models
        .extract(&extract(Sensitivity::Private))
        .expect_err("plain http off loopback");
    assert_eq!(error.code(), "model_host_not_allowed");
}

#[test]
fn careful_tier_routes_to_default_or_configured_hosted_model_and_never_overrides_private() {
    use office_core::ports::ModelTier;
    for model in ["muse-wonder", "custom-careful-model"] {
        let meta = FakeServer::start(200, chat_reply("{}"));
        let company = FakeServer::start(200, chat_reply("{}"));
        let mut config = hosted_config(&meta.base_url);
        if model != "muse-wonder" {
            config.careful_model = model.into();
        }
        config.open_weights = Some(open_weights(&company.base_url));
        let normal = crate::routing::route(
            Sensitivity::Normal,
            Capability::Text,
            ModelTier::Careful,
            &config,
        )
        .unwrap();
        assert_eq!(normal.model, model);
        let private = crate::routing::route(
            Sensitivity::Private,
            Capability::Text,
            ModelTier::Careful,
            &config,
        )
        .unwrap();
        assert_eq!(private.model, PRIVATE_MODEL);
        let adapter = client(config);
        for sensitivity in [Sensitivity::Normal, Sensitivity::Private] {
            let mut request = extract(sensitivity);
            request.tier = ModelTier::Careful;
            let reply = adapter.extract(&request).unwrap();
            assert_eq!(
                reply.derived_by.model,
                if sensitivity == Sensitivity::Normal {
                    model
                } else {
                    PRIVATE_MODEL
                }
            );
        }
        let hosted: serde_json::Value = serde_json::from_str(&meta.requests()[0].body).unwrap();
        assert_eq!(hosted["model"], model);
        assert_eq!(meta.requests().len(), 1);
        let private: serde_json::Value = serde_json::from_str(&company.requests()[0].body).unwrap();
        assert_eq!(private["model"], PRIVATE_MODEL);
        assert_eq!(company.requests().len(), 1);
    }
}

#[test]
fn careful_private_calls_refuse_missing_or_unverified_routes_without_hosted_fallback() {
    use office_core::ports::ModelTier;
    for configured in [false, true] {
        let meta = FakeServer::start(200, chat_reply("{}"));
        let private = FakeServer::start(200, chat_reply("{}"));
        let mut config = hosted_config(&meta.base_url);
        if configured {
            config.open_weights = Some(open_weights_with(&private.base_url, None));
        }
        let mut request = extract(Sensitivity::Private);
        request.tier = ModelTier::Careful;
        let error = client(config).extract(&request).unwrap_err();
        assert_eq!(
            error.code(),
            if configured {
                "private_endpoint_unverified"
            } else {
                "private_endpoint_unconfigured"
            }
        );
        assert!(meta.requests().is_empty());
        assert!(private.requests().is_empty());
    }
}

/// Every `Authorization` value `server` received.
fn authorizations(server: &FakeServer) -> Vec<Option<String>> {
    server
        .requests()
        .into_iter()
        .map(|request| request.authorization)
        .collect()
}

#[test]
fn a_token_saved_for_one_origin_is_never_sent_to_another() {
    let company_a = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let provider_b = FakeServer::start_replies(vec![
        (200, chat_reply("{}")),
        (200, chat_reply("{}")),
        (200, chat_reply("{}")),
        (200, chat_reply(r#"{"ok":true}"#)),
    ]);
    let mut config = hosted_config("http://127.0.0.1:1/v1");
    // The endpoint moved to B; the stored token is still A's.
    config.open_weights_token = Some(bound_token(&company_a.base_url, "company-a-secret"));
    config.open_weights = Some(open_weights(&provider_b.base_url));
    let models = client_as_stored(config);

    // The capability check sends to B before anything is known about it.
    let check = models.check_private_route().expect("check");
    assert_eq!(check.endpoint, provider_b.base_url);
    models
        .extract(&extract(Sensitivity::Private))
        .expect("an unauthenticated private extract");

    let requests = provider_b.requests();
    assert_eq!(requests.len(), 4);
    for request in &requests {
        assert_eq!(request.authorization, None);
        assert!(!request.body.contains("company-a-secret"));
    }
    assert!(company_a.requests().is_empty());
}

#[test]
fn a_token_saved_for_the_same_origin_is_reused_on_another_path() {
    let company = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let mut config = hosted_config("http://127.0.0.1:1/v1");
    config.open_weights_token = Some(bound_token(&company.base_url, "company-secret"));
    // Same scheme, host and port: the trusted origin is unchanged.
    config.open_weights = Some(open_weights(&format!("{}/", company.base_url)));
    client_as_stored(config)
        .extract(&extract(Sensitivity::Private))
        .expect("extract");

    assert_eq!(
        authorizations(&company),
        vec![Some("Bearer company-secret".to_string())]
    );
}

#[test]
fn a_token_stored_without_an_origin_is_never_sent() {
    let company = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let mut config = hosted_config("http://127.0.0.1:1/v1");
    config.open_weights = Some(open_weights(&company.base_url));
    // A bare token, as `orbit plugin secret set` stores one typed raw.
    assert_eq!(config.open_weights_token.as_deref(), Some(FIXTURE_TOKEN));
    client_as_stored(config)
        .extract(&extract(Sensitivity::Private))
        .expect("an unauthenticated private extract");

    assert_eq!(authorizations(&company), vec![None]);
}

#[test]
fn a_hosted_endpoint_from_settings_receives_its_configured_models_in_chat_shapes() {
    use office_core::domain::settings::Settings;
    let hosted = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let settings = Settings::default()
        .with_setting("models.endpoint", json!(hosted.base_url))
        .and_then(|s| s.with_setting("models.standard", json!("acme-chat-large")))
        .and_then(|s| s.with_setting("models.transcribe", json!("acme-whisper")))
        .expect("a loopback hosted endpoint is accepted");
    let config =
        crate::ModelConfig::with_models(Some("test-hosted-key".into()), None, &settings.models);
    assert!(!config.hosted_asr);
    let models = client(config);

    let routed = models
        .extract(&extract(Sensitivity::Normal))
        .expect("extract");
    assert_eq!(routed.derived_by.route.to_string(), "hosted");
    assert_eq!(routed.derived_by.model, "acme-chat-large");
    let transcript = models
        .transcribe(&TranscribeRequest {
            audio: b"fake-audio".to_vec(),
            duration_seconds: 1,
            mime: "audio/wav".into(),
            sensitivity: Sensitivity::Normal,
            language: None,
        })
        .expect("transcribe");
    assert_eq!(transcript.derived_by.model, "acme-whisper");

    let requests = hosted.requests();
    assert_eq!(requests.len(), 2);
    for request in &requests {
        // A non-Meta endpoint takes audio as Chat Completions `input_audio`,
        // not Meta's one-shot `/asr/transcribe`.
        assert_eq!(request.path, "/v1/chat/completions");
        assert_eq!(
            request.authorization.as_deref(),
            Some("Bearer test-hosted-key")
        );
    }
    let audio: serde_json::Value = serde_json::from_str(&requests[1].body).unwrap();
    assert_eq!(audio["model"], "acme-whisper");
    assert!(requests[1].body.contains("input_audio"));
}

#[test]
fn a_hosted_key_saved_for_one_origin_is_refused_on_another_and_nothing_is_sent() {
    let origin_a = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let origin_b = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let mut config = hosted_config(&origin_b.base_url);
    // The key was saved for A; the configured endpoint now points at B.
    config.hosted_api_key = Some(bound_hosted_key(&origin_a.base_url, "hosted-a-secret"));
    let models = client_as_stored(config);

    let error = models
        .extract(&extract(Sensitivity::Normal))
        .expect_err("a key bound to another origin is refused");
    assert_eq!(error.code(), "hosted_key_other_endpoint");
    assert!(!error.retryable());
    assert!(!error.to_string().contains("hosted-a-secret"));
    assert!(
        origin_b.requests().is_empty(),
        "no request may carry the key to another origin"
    );
    assert!(origin_a.requests().is_empty());
}

#[test]
fn a_hosted_key_saved_for_an_origin_is_still_sent_there_after_unrelated_settings_changes() {
    use office_core::domain::settings::Settings;
    let hosted = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let settings = Settings::default()
        .with_setting("models.endpoint", json!(hosted.base_url))
        .and_then(|s| s.with_setting("models.careful", json!("other-careful-model")))
        .and_then(|s| s.with_setting("models.standard", json!("other-standard-model")))
        .expect("unrelated hosted settings are accepted");
    let stored = bound_hosted_key(&hosted.base_url, "hosted-a-secret");
    let config = crate::ModelConfig::with_models(Some(stored), None, &settings.models);
    let models = client_as_stored(config);

    let routed = models
        .extract(&extract(Sensitivity::Normal))
        .expect("extract");
    assert_eq!(routed.derived_by.route.to_string(), "hosted");
    let requests = hosted.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].authorization,
        Some(format!("Bearer {}", "hosted-a-secret"))
    );
}

#[test]
fn a_hosted_key_stored_without_an_origin_is_never_sent() {
    let hosted = FakeServer::start(200, chat_reply(r#"{"ok":true}"#));
    let mut config = hosted_config(&hosted.base_url);
    config.hosted_api_key = Some("bare-hosted-secret".into());
    let models = client_as_stored(config);

    let error = models
        .extract(&extract(Sensitivity::Normal))
        .expect_err("an unbound hosted key is refused, not silently bound on read");
    assert_eq!(error.code(), "hosted_key_other_endpoint");
    assert!(!error.to_string().contains("bare-hosted-secret"));
    assert!(hosted.requests().is_empty());
}

#[test]
fn the_default_settings_keep_meta_and_the_muse_models() {
    let settings = office_core::domain::settings::Settings::default();
    let config = crate::ModelConfig::with_models(None, None, &settings.models);
    assert_eq!(config.hosted_base_url, "https://api.meta.ai/v1");
    assert!(config.hosted_asr);
    assert_eq!(config.hosted_model, "muse-spark-1.3");
    assert_eq!(config.careful_model, "muse-wonder");
    assert_eq!(config.transcribe_model, "muse-voice-transcribe-1.0");
}
