use super::*;
use reasonbraid_core::fixture::Fixture;
use std::fs;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::Path;

fn relative(path: &Path) -> String {
    path.strip_prefix(reasonbraid_core::repository_root().unwrap())
        .unwrap()
        .to_str()
        .unwrap()
        .into()
}
fn write(path: &Path, data: &Value) {
    fs::write(path, serde_json::to_vec(data).unwrap()).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o644)).unwrap();
}

#[test]
fn optional_policy_reopens_protected_local_data_and_refuses_untrusted_sources() {
    let fixture = Fixture::create("mailbox-policy-files", "protected").unwrap();
    let path = fixture.join("policy.json");
    let name = relative(&path);
    assert!(MailboxPolicy::load_optional(&name).unwrap().is_none());
    let mut data = configuration();
    let unopened = relative(&fixture.join("unopened"));
    data["runtime_profile"] = json!(format!("{unopened}/runtime.json"));
    data["provider_profile"] = json!(format!("{unopened}/provider.json"));
    write(&path, &data);
    let first = MailboxPolicy::load_optional(&name).unwrap().unwrap();
    assert!(first.matches_input_data(&input()));
    assert_eq!(first.runtime_profile(), format!("{unopened}/runtime.json"));
    assert!(!fixture.join("unopened").exists());
    assert_eq!(fs::read_dir(fixture.path()).unwrap().count(), 1);
    assert_eq!(MailboxPolicy::load_optional(&name).unwrap().unwrap(), first);
    data["disclose_full_input"] = json!(false);
    write(&path, &data);
    let second = MailboxPolicy::load_optional(&name).unwrap().unwrap();
    assert!(!second.matches_input_data(&input()));
    assert_ne!(first.digest(), second.digest());
    assert!(
        first.matches_input_data(&input()),
        "a copied old value is DATA, not continuing file truth"
    );
    fs::remove_file(&path).unwrap();
    assert!(MailboxPolicy::load_optional(&name).unwrap().is_none());
    data["disclose_full_input"] = json!(true);
    write(&path, &data);
    for invalid in [
        "",
        "/outside-policy.json",
        "../policy.json",
        "target//policy.json",
        "target/./policy.json",
        "target/.git/policy.json",
        "target/policy name.json",
    ] {
        assert!(MailboxPolicy::load_optional(invalid).is_err(), "{invalid}");
    }
    for bytes in [
        vec![],
        vec![b' '; MAX_MAILBOX_POLICY_JSON_BYTES + 1],
        b"{}".to_vec(),
    ] {
        fs::write(&path, bytes).unwrap();
        assert!(MailboxPolicy::load_optional(&name).is_err());
    }
    write(&path, &data);
    let mut invalid = data.clone();
    invalid["participant-controlled-secret"] = json!(true);
    write(&path, &invalid);
    let error = MailboxPolicy::load_optional(&name).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
    assert!(!error.to_string().contains("secret"));
    write(&path, &data);
    symlink(&path, fixture.join("alias.json")).unwrap();
    assert!(MailboxPolicy::load_optional(&relative(&fixture.join("alias.json"))).is_err());
    fs::hard_link(&path, fixture.join("hardlink.json")).unwrap();
    assert!(MailboxPolicy::load_optional(&name).is_err());
    fs::remove_file(fixture.join("hardlink.json")).unwrap();
    let child = fixture.join("child");
    fs::create_dir(&child).unwrap();
    let child_file = child.join("policy.json");
    write(&child_file, &data);
    assert!(MailboxPolicy::load_optional(&relative(&child)).is_err());
    symlink(&child, fixture.join("alias-dir")).unwrap();
    assert!(
        MailboxPolicy::load_optional(&relative(&fixture.join("alias-dir/policy.json"))).is_err()
    );
    fs::set_permissions(&path, fs::Permissions::from_mode(0o666)).unwrap();
    assert!(MailboxPolicy::load_optional(&name).is_err());
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    fs::set_permissions(&child, fs::Permissions::from_mode(0o777)).unwrap();
    let writable_parent = MailboxPolicy::load_optional(&relative(&child_file));
    fs::set_permissions(&child, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(writable_parent.is_err());
    assert!(MailboxPolicy::load_optional(&relative(&child_file))
        .unwrap()
        .is_some());
    let fifo = fixture.join("fifo");
    assert!(std::process::Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .unwrap()
        .success());
    assert!(MailboxPolicy::load_optional(&relative(&fifo)).is_err());
    #[cfg(target_os = "macos")]
    {
        // Read-only OS executable dependency; change only this owned fixture ACL.
        assert!(std::process::Command::new("/bin/chmod")
            .args(["+a", "everyone allow read"])
            .arg(&path)
            .status()
            .unwrap()
            .success());
        let acl = MailboxPolicy::load_optional(&name);
        assert!(std::process::Command::new("/bin/chmod")
            .arg("-N")
            .arg(&path)
            .status()
            .unwrap()
            .success());
        assert!(acl.is_err());
    }
    assert_eq!(MailboxPolicy::load_optional(&name).unwrap().unwrap(), first);
    // This is only an owned test marker, never an initialized nested Git repo.
    // The loader refuses before entering it; no implementation is inspected.
    fs::write(child.join(".git"), b"owned boundary-refusal test marker").unwrap();
    assert!(MailboxPolicy::load_optional(&relative(&child_file)).is_err());
    println!("mailbox policy file DATA witness: native protected optional read, missing then present/changed/deleted/reloaded bytes, stale clone supplies no current file truth; lexical/extent/parser/symlink/hardlink/directory/FIFO/writable/nested-marker refusals and native macOS ACL control; shared bounded descriptors retain same-volume/owner/before-after named identity rules; no referenced profile/key/journal/worker/owner/current permission or provider");
}
