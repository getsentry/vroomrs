use serde::{Deserialize, Serialize};

pub mod v1;
pub mod v2;

#[derive(Debug)]
pub enum SampleError {
    InvalidStackId,
    InvalidFrameId,
}

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct ThreadMetadata {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    priority: Option<i32>,
}

#[cfg(test)]
mod tests {
    use super::{v1::SampleProfile, v2::SampleChunk};
    use crate::frame::Frame;
    use crate::types::{ChunkInterface, ClientSDK, ProfileInterface};

    fn cocoa_frame(package: &str, function: &str) -> Frame {
        Frame {
            platform: Some("cocoa".into()),
            package: Some(package.into()),
            function: Some(function.into()),
            ..Default::default()
        }
    }

    #[test]
    fn flutter_app_framework_rules_require_the_flutter_cocoa_sdk() {
        // The engine is always system code. Only Flutter Cocoa profiles use the Dart rules.
        for (platform, name, stub_in_app) in [
            ("cocoa", Some("sentry.cocoa"), true),
            ("cocoa", Some("sentry.cocoa.react-native"), true),
            ("cocoa", None, true),
            ("javascript", Some("sentry.cocoa.flutter"), true),
            ("cocoa", Some("sentry.cocoa.flutter"), false),
        ] {
            let sdk = || {
                name.map(|name| ClientSDK {
                    name: name.to_owned(),
                    version: "1.0".to_owned(),
                })
            };
            let mut profile = SampleProfile {
                platform: platform.into(),
                client_sdk: sdk(),
                ..Default::default()
            };
            profile.profile.frames = vec![
                cocoa_frame(
                    "/Demo.app/Frameworks/Flutter.framework/Flutter",
                    "FlutterMain",
                ),
                cocoa_frame(
                    "/Demo.app/Frameworks/App.framework/App",
                    "stub CallToRuntime",
                ),
            ];
            let mut chunk = SampleChunk {
                platform: platform.into(),
                client_sdk: sdk(),
                ..Default::default()
            };
            chunk.profile.frames = profile.profile.frames.clone();
            profile.normalize();
            chunk.normalize();
            for frames in [&profile.profile.frames, &chunk.profile.frames] {
                assert_eq!(
                    frames.iter().map(|frame| frame.in_app).collect::<Vec<_>>(),
                    [Some(false), Some(stub_in_app)],
                    "{platform} {name:?}"
                );
            }
        }
    }
}
