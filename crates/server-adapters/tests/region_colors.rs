//! The colours of regions by the start of their name: read by everybody, replaced by those
//! who manage recordings, announced to the clients.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use support::{TestClient, secured_server, start_server, store_with_recording};
use veltrunox_client_adapters::HttpServerLink;
use veltrunox_client_app::{
    ChannelEvent, Credentials, LinkError, NewUser, RegionColorLink, ServerEvent, ServerLink,
};
use veltrunox_core::{RegionColor, RegionColors, Role};
use veltrunox_protocol::REGION_COLORS_PATH;
use veltrunox_server_adapters::RandomTokens;
use veltrunox_server_app::SessionTokens;

#[tokio::test(flavor = "multi_thread")]
async fn the_list_starts_as_the_standard_and_changes_for_every_client() {
    let url = start_server(store_with_recording()).await;
    let link = HttpServerLink::new(&url);
    assert_eq!(
        link.fetch_region_colors().await.unwrap(),
        RegionColors::standard()
    );

    let mut client = TestClient::connect(&url);
    let own = RegionColors::new(vec![
        RegionColor::new("Riff", 0x12_34_56).unwrap(),
        RegionColor::new("Verse", 0x00_FF_00).unwrap(),
    ])
    .unwrap();
    link.store_region_colors(&own).await.unwrap();
    client.next_matching(|event| {
        matches!(
            event,
            ChannelEvent::Server(ServerEvent::RegionColorsChanged)
        )
        .then_some(())
    });
    assert_eq!(link.fetch_region_colors().await.unwrap(), own);
}

#[tokio::test]
async fn an_invalid_list_is_refused_and_changes_nothing() {
    let url = start_server(store_with_recording()).await;
    let answer = reqwest::Client::new()
        .put(format!("{url}{REGION_COLORS_PATH}"))
        .json(&serde_json::json!({
            "colors": [
                { "term": "Verse", "color": "#00FF00" },
                { "term": "verse", "color": "#FF0000" }
            ]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(answer.status(), reqwest::StatusCode::BAD_REQUEST);
    let reason: serde_json::Value = answer.json().await.unwrap();
    assert_eq!(reason["code"], "region_colors_invalid");
    assert_eq!(
        HttpServerLink::new(&url)
            .fetch_region_colors()
            .await
            .unwrap(),
        RegionColors::standard()
    );
}

#[tokio::test]
async fn a_user_reads_the_list_but_may_not_replace_it() {
    let url = secured_server().await;
    let password = RandomTokens.issue();
    let nobody = HttpServerLink::with_token(&url, None);
    let admin = nobody
        .setup_first_admin(&Credentials {
            user_name: "root".to_owned(),
            password: password.clone(),
        })
        .await
        .unwrap();
    let admin = HttpServerLink::with_token(&url, Some(admin.token));
    admin
        .create_user(&NewUser {
            user_name: "ann".to_owned(),
            password: password.clone(),
            role: Role::User,
        })
        .await
        .unwrap();
    let user = nobody
        .sign_in(&Credentials {
            user_name: "ann".to_owned(),
            password,
        })
        .await
        .unwrap();
    let user = HttpServerLink::with_token(&url, Some(user.token));

    assert!(user.fetch_region_colors().await.is_ok());
    assert!(matches!(
        user.store_region_colors(&RegionColors::standard()).await,
        Err(LinkError::Forbidden)
    ));
    assert!(
        admin
            .store_region_colors(&RegionColors::standard())
            .await
            .is_ok()
    );
}
