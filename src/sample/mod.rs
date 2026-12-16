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

    #[test]
    fn flutter_frames_do_not_require_a_flutter_sdk_name() {
        let stub = Frame {
            package: Some("/Demo.app/Frameworks/App.framework/App".into()),
            function: Some("stub CallToRuntime".into()),
            ..Default::default()
        };

        let mut profile = SampleProfile {
            platform: "cocoa".into(),
            ..Default::default()
        };
        profile.profile.frames.push(stub.clone());
        profile.normalize();
        assert_eq!(profile.profile.frames[0].in_app, Some(false));

        let mut chunk = SampleChunk {
            platform: "cocoa".into(),
            client_sdk: Some(ClientSDK {
                name: "sentry.cocoa".into(),
                version: "1.0".into(),
            }),
            ..Default::default()
        };
        chunk.profile.frames.push(stub);
        chunk.normalize();
        assert_eq!(chunk.profile.frames[0].in_app, Some(false));
    }
}
