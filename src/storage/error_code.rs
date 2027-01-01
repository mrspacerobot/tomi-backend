//! Why Supabase Storage refused a request, as a word that is safe to log.
//!
//! Supabase answers a refusal with a JSON body whose `code` names the reason, and it sends `NoSuchBucket` with HTTP
//! 400, so the status alone cannot tell a missing bucket from a bad request. The body itself is never logged: its
//! message can name a stored path, which holds the cook's account id. Only a code from Supabase's own fixed list
//! reaches the log.

/// Supabase Storage's error codes (`src/internal/errors/codes.ts` in `supabase/storage`).
const STORAGE_CODES: [&str; 32] = [
    "AccessDenied",
    "BucketAlreadyExists",
    "DatabaseError",
    "DatabaseTimeout",
    "EntityTooLarge",
    "InternalError",
    "InvalidBucketName",
    "InvalidChecksum",
    "InvalidJWT",
    "InvalidKey",
    "InvalidMimeType",
    "InvalidRange",
    "InvalidRequest",
    "InvalidSignature",
    "InvalidUploadId",
    "InvalidUploadSignature",
    "KeyAlreadyExists",
    "LockTimeout",
    "MissingContentLength",
    "MissingParameter",
    "MissingPart",
    "NoSuchBucket",
    "NoSuchKey",
    "NoSuchUpload",
    "ResourceAlreadyExists",
    "ResourceLocked",
    "S3Error",
    "S3InvalidAccessKeyId",
    "S3MaximumCredentialsLimit",
    "SignatureDoesNotMatch",
    "SlowDown",
    "TenantNotFound",
];

/// The storage code of a refusal's body, or a word saying the body had none that may be logged.
pub(super) fn refusal_code(body: &[u8]) -> &'static str {
    let Ok(answer) = serde_json::from_slice::<serde_json::Value>(body) else {
        return "storage_unreadable_answer";
    };
    let code = answer.get("code").and_then(serde_json::Value::as_str);
    STORAGE_CODES.into_iter().find(|known| Some(*known) == code).unwrap_or("storage_unrecognised_code")
}
