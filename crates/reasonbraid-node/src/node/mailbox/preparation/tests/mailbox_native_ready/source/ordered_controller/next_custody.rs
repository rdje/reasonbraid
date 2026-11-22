//! Real original next-frame native wait and after-read canceled observer.
use super::*;

pub(super) async fn receive(
    next: &mut crate::MailboxHostNextController,
    ready: &crate::PreparedMailboxHostReady,
    expected: crate::MailboxHostNextKind,
    pause: bool,
) {
    assert!(next.result().is_none());
    if pause {
        let (mut arrived, release) = next.pause_after_read_for_test();
        let mut observer = Box::pin(next.receive());
        tokio::time::timeout(Duration::from_secs(5),async {
            tokio::select! {
                result=&mut arrived=>result.unwrap(),
                result=&mut observer=>panic!("actual next frame must pause after original read: {result:?}"),
            }
        }).await.unwrap();
        drop(observer);
        assert!(next.result().is_none());
        // Bytes are physically retained, but this Node read has not completed.
        // A separate Call reader cannot consume or recreate the claimed read.
        assert!(matches!(
            ready.receive_call().await,
            Err(MailboxHostError::CallReceiveClaimed | MailboxHostError::CallCapacity)
        ));
        if expected == crate::MailboxHostNextKind::Terminal {
            let previous = ready.retained_received_call(2).unwrap();
            assert!(matches!(
                previous.receive_worker_terminal().await,
                Err(MailboxHostError::WorkerTerminalClaimed)
            ));
        }
        release.send(()).unwrap();
    }
    let first = next.receive().await.unwrap() as *const _ as usize;
    assert_eq!(next.result().unwrap().unwrap().kind(), expected);
    assert_eq!(next.receive().await.unwrap() as *const _ as usize, first);
    assert_eq!(next.result().unwrap().unwrap() as *const _ as usize, first);
    println!("retained next-step witness: actual family={expected:?}, after-read canceled observer={pause}, same original Ready/native job/first bytes/cut and cached result; kind is routing DATA only, original Call or final worker validators still required");
}
