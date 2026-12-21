use super::error_code::refusal_code;

#[test]
fn a_missing_bucket_is_named_by_its_storage_code() {
    let body = br#"{"statusCode":"404","error":"Bucket not found","message":"Bucket not found","code":"NoSuchBucket"}"#;
    assert_eq!(refusal_code(body), "NoSuchBucket");
}

#[test]
fn a_rejected_key_is_named_by_its_storage_code() {
    let body = br#"{"statusCode":"403","error":"Unauthorized","message":"invalid signature","code":"InvalidJWT"}"#;
    assert_eq!(refusal_code(body), "InvalidJWT");
}

#[test]
fn a_code_outside_the_storage_list_never_reaches_the_log() {
    let body = br#"{"code":"user 1b4e28ba/scan.jpg"}"#;
    assert_eq!(refusal_code(body), "storage_unrecognised_code");
}

#[test]
fn an_answer_without_a_code_is_named_as_such() {
    assert_eq!(refusal_code(br#"{"message":"Bucket not found"}"#), "storage_unrecognised_code");
    assert_eq!(refusal_code(b"<html>Bad gateway</html>"), "storage_unreadable_answer");
    assert_eq!(refusal_code(b""), "storage_unreadable_answer");
}
