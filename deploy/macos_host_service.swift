import Darwin
import Foundation
import ServiceManagement

private let bundleID = "org.reasonbraid.host-service"
private let pressurePlist = "org.reasonbraid.host-coordinator.pressure.plist"

private struct PressureConfiguration: Decodable {
    let queue: String
    let queueFingerprint: String
    let checkoutInode: UInt64
    let checkoutVolume: String
    let maximumUsedPercent: Int
    let python: String
    let pythonInCheckout: Bool
}

private func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(2)
}

private func reportRegistration() {
    let state: String
    switch SMAppService.agent(plistName: pressurePlist).status {
    case .notRegistered: state = "not_registered"
    case .enabled: state = "enabled"
    case .requiresApproval: state = "requires_approval"
    case .notFound: state = "not_found"
    @unknown default: state = "unknown"
    }
    print("{\"state\":\"\(state)\"}")
}

private func runPressure() -> Never {
    guard let resource = Bundle.main.url(forResource: "pressure", withExtension: "json"),
          let data = try? Data(contentsOf: resource),
          let config = try? JSONDecoder().decode(PressureConfiguration.self, from: data) else {
        fail("The ReasonBraid pressure configuration is missing or invalid.")
    }
    // The builder places the bundle one directory below the checkout's target directory.
    let root = Bundle.main.bundleURL.deletingLastPathComponent()
        .deletingLastPathComponent().deletingLastPathComponent()
    let python = config.pythonInCheckout ? root.appendingPathComponent(config.python).path : config.python
    let directory = open(root.path, O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC)
    var metadata = stat()
    guard directory >= 0,
          fstat(directory, &metadata) == 0, metadata.st_ino == config.checkoutInode,
          let volume = try? root.resourceValues(forKeys: [.volumeUUIDStringKey]).volumeUUIDString,
          volume.lowercased() == config.checkoutVolume,
          fchdir(directory) == 0 else {
        fail("The ReasonBraid checkout does not match the prepared app bundle.")
    }
    close(directory)
    let arguments = [python, "-B", "deploy/coordinate_host.py", "--state-dir", config.queue,
                     "pressure", "--watch", "--max-used-percent", String(config.maximumUsedPercent),
                     "--if-queue", config.queueFingerprint]
    var argv = arguments.map { strdup($0) }
    guard argv.allSatisfy({ $0 != nil }) else {
        fail("ReasonBraid could not prepare the pressure command.")
    }
    argv.append(nil)
    execv(python, &argv)
    fail("The configured ReasonBraid Python runtime could not start.")
}

guard Bundle.main.bundleIdentifier == bundleID else {
    fail("Run the helper from its ReasonBraid Host app bundle.")
}
switch Array(CommandLine.arguments.dropFirst()) {
case ["status"]: reportRegistration()
case ["run-pressure"]: runPressure()
default: fail("Use status to inspect the service or run-pressure for a foreground check.")
}
