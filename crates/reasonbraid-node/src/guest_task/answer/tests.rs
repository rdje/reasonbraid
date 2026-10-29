use super::*;
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn assemble(frames: &[Vec<u8>]) -> GuestTaskAnswer {
    let mut data = Vec::new();
    let mut total = None;
    for (index, frame) in frames.iter().enumerate() {
        let length = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
        assert_eq!(length, frame.len() - 4);
        assert!(length <= MAX_FRAME_BYTES);
        let (chunk, size) = GuestTaskAnswer::parse_chunk(
            "original_scope",
            7,
            index + 1,
            data.len(),
            total,
            &frame[4..],
        )
        .unwrap();
        data.extend(chunk);
        total = Some(size);
    }
    assert_eq!(Some(data.len()), total);
    GuestTaskAnswer::from_bytes(&data).unwrap()
}

#[test]
fn empty_opaque_split_utf8_and_maximum_answer_roundtrip_as_data() {
    #[cfg(unix)]
    assert_eq!(MAX_FRAME_BYTES, crate::HOST_CONTROL_FRAME_BYTES);
    for data in [
        Vec::new(),
        " \n雪\0$(literal) \n".as_bytes().to_vec(),
        ("a".repeat(1499) + "雪").into_bytes(),
        vec![b'x'; MAX_TASK_ANSWER_BYTES],
    ] {
        let answer = GuestTaskAnswer::from_bytes(&data).unwrap();
        let frames = answer.frames("original_scope", 7).unwrap();
        assert_eq!(frames.len(), data.len().div_ceil(CHUNK_BYTES).max(1));
        assert!(frames.len() <= 22);
        assert_eq!(assemble(&frames), answer);
        assert!(!format!("{answer:?}").contains("$(literal)"));
    }
    assert!(GuestTaskAnswer::from_bytes(&vec![b'x'; MAX_TASK_ANSWER_BYTES + 1]).is_err());
    assert!(GuestTaskAnswer::from_bytes(&[0xff]).is_err());
}

#[test]
fn changed_family_context_fields_order_and_lower_hex_refuse() {
    let answer = GuestTaskAnswer::from_bytes(b"answer").unwrap();
    let frame = answer.frames("original_scope", 7).unwrap().remove(0);
    let row: Value = serde_json::from_slice(&frame[4..]).unwrap();
    for (field, bad) in [
        ("protocol", json!(true)),
        ("protocol", json!(3)),
        ("kind", json!("guest_task_input")),
        ("scope_id", json!("foreign")),
        ("source_sequence", json!(true)),
        ("source_sequence", json!(8)),
        ("chunk_sequence", json!(true)),
        ("chunk_sequence", json!(2)),
        ("offset", json!(true)),
        ("offset", json!(1)),
        ("total_bytes", json!(true)),
        ("total_bytes", json!(32769)),
        ("data_hex", json!("A0")),
        ("data_hex", json!("0")),
        ("data_hex", json!("")),
        ("extra", json!(null)),
    ] {
        let mut changed = row.clone();
        changed[field] = bad;
        assert!(
            GuestTaskAnswer::parse_chunk(
                "original_scope",
                7,
                1,
                0,
                None,
                &serde_json::to_vec(&changed).unwrap()
            )
            .is_err(),
            "{field}"
        );
    }
    for key in row.as_object().unwrap().keys() {
        let mut changed = row.clone();
        changed.as_object_mut().unwrap().remove(key);
        assert!(GuestTaskAnswer::parse_chunk(
            "original_scope",
            7,
            1,
            0,
            None,
            &serde_json::to_vec(&changed).unwrap()
        )
        .is_err());
    }
    let mut duplicate = frame[4..frame.len() - 1].to_vec();
    duplicate.extend_from_slice(b",\"protocol\":4}");
    for bad in [
        duplicate,
        vec![],
        vec![b' '; 4097],
        b"[]".to_vec(),
        b"null".to_vec(),
    ] {
        assert!(GuestTaskAnswer::parse_chunk("original_scope", 7, 1, 0, None, &bad).is_err());
    }
    for (scope, source, sequence, offset, total) in [
        ("foreign", 7, 1, 0, None),
        ("original_scope", 8, 1, 0, None),
        ("original_scope", 7, 0, 0, None),
        ("original_scope", 7, 2, 0, None),
        ("original_scope", 7, 1, 0, Some(9)),
    ] {
        assert!(
            GuestTaskAnswer::parse_chunk(scope, source, sequence, offset, total, &frame[4..])
                .is_err()
        );
    }
    for (scope, source) in [
        ("", 7),
        ("bad scope", 7),
        ("original_scope", 0),
        ("original_scope", u64::MAX),
    ] {
        assert!(answer.frames(scope, source).is_err());
    }
}

#[test]
fn changed_total_missing_prefix_or_extra_empty_record_refuse() {
    let frames = GuestTaskAnswer::from_bytes(&vec![b'x'; 1501])
        .unwrap()
        .frames("original_scope", 7)
        .unwrap();
    assert!(
        GuestTaskAnswer::parse_chunk("original_scope", 7, 2, 1500, None, &frames[1][4..]).is_err()
    );
    assert!(GuestTaskAnswer::parse_chunk(
        "original_scope",
        7,
        2,
        1500,
        Some(1502),
        &frames[1][4..]
    )
    .is_err());
    let empty = GuestTaskAnswer::from_bytes(b"")
        .unwrap()
        .frames("original_scope", 7)
        .unwrap();
    let mut row: Value = serde_json::from_slice(&empty[0][4..]).unwrap();
    row["chunk_sequence"] = json!(2);
    row["offset"] = json!(1500);
    assert!(GuestTaskAnswer::parse_chunk(
        "original_scope",
        7,
        2,
        1500,
        Some(0),
        &serde_json::to_vec(&row).unwrap()
    )
    .is_err());
    // Chunk data may end mid-codepoint; only complete assembly is UTF-8 text.
    let split = GuestTaskAnswer::from_bytes(&("a".repeat(1499) + "雪").into_bytes())
        .unwrap()
        .frames("original_scope", 7)
        .unwrap();
    let (first, _) =
        GuestTaskAnswer::parse_chunk("original_scope", 7, 1, 0, None, &split[0][4..]).unwrap();
    assert!(GuestTaskAnswer::from_bytes(&first).is_err());
    assert_eq!(assemble(&split).bytes().len(), 1502);
}

#[test]
fn fixed_python_codec_agrees_on_frames_and_decodes_actual_rust_payloads() {
    let samples = [
        b"".to_vec(),
        ("a".repeat(1499) + "雪\n\0").into_bytes(),
        vec![b'x'; MAX_TASK_ANSWER_BYTES],
    ];
    let cases: Vec<_> = samples
        .iter()
        .map(|data| {
            let frames = GuestTaskAnswer::from_bytes(data)
                .unwrap()
                .frames("original_scope", 7)
                .unwrap();
            json!({"data":data,"frames":frames})
        })
        .collect();
    let script = r#"
import json,sys
sys.path.insert(0,sys.argv[1]+'/scripts')
import harness_guest_task_answer_wire as wire
result=[]
for case in json.load(sys.stdin):
    expected=bytes(case['data']); data=bytearray(); total=None
    for index,raw in enumerate(case['frames']):
        frame=bytes(raw); assert int.from_bytes(frame[:4],'big')==len(frame)-4
        chunk,total=wire.parse_chunk(frame[4:],'original_scope',7,index+1,len(data),total)
        data.extend(chunk)
    assert bytes(data)==expected and len(data)==total
    wire.validate_answer(bytes(data))
    frames=wire.frames('original_scope',7,expected)
    assert [list(frame) for frame in frames]==case['frames']
    result.append([list(frame) for frame in frames])
json.dump(result,sys.stdout)
"#;
    let root = reasonbraid_core::repository_root().unwrap();
    let mut child = Command::new("python3")
        .args(["-I", "-B", "-S", "-c", script])
        .arg(&root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(&serde_json::to_vec(&cases).unwrap())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let returned: Vec<Vec<Vec<u8>>> = serde_json::from_slice(&output.stdout).unwrap();
    for (frames, data) in returned.iter().zip(samples.iter()) {
        assert_eq!(assemble(frames).bytes(), data);
    }
}
