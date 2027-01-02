use vrcx_0_application_core::Result;
use vrcx_0_contracts::vrchat_api::VrchatRequest;

use super::MediaUploadPreprocessor;

pub fn prepare_media_upload_request(
    preprocessor: &dyn MediaUploadPreprocessor,
    input: VrchatRequest,
) -> Result<VrchatRequest> {
    preprocessor.prepare(input)
}
