import Darwin
import Foundation
import Security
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

private func registrationState(_ status: SMAppService.Status) -> String {
    switch status {
    case .notRegistered: return "not_registered"
    case .enabled: return "enabled"
    case .requiresApproval: return "requires_approval"
    case .notFound: return "not_found"
    @unknown default: return "unknown"
    }
}

private func reportRegistration(_ status: SMAppService.Status, changed: Bool? = nil) {
    let change = changed.map { ",\"changed\":\($0)" } ?? ""
    print("{\"state\":\"\(registrationState(status))\"\(change)}")
}

private func pressureCommand() -> [String] {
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
    return [python, "-E", "-s", "-B", "deploy/coordinate_host.py", "--state-dir", config.queue,
            "pressure", "--max-used-percent", String(config.maximumUsedPercent),
            "--if-queue", config.queueFingerprint]
}

private func runPressure() -> Never {
    let arguments = pressureCommand() + ["--watch"]
    var argv = arguments.map { strdup($0) }
    guard argv.allSatisfy({ $0 != nil }) else {
        fail("ReasonBraid could not prepare the pressure command.")
    }
    argv.append(nil)
    execv(arguments[0], &argv)
    fail("The configured ReasonBraid Python runtime could not start.")
}

private enum ApprovalChange: String {
    case register
    case unregister

    func isComplete(_ state: SMAppService.Status) -> Bool {
        switch self {
        case .register: return state == .enabled || state == .requiresApproval
        case .unregister: return state == .notFound || state == .notRegistered
        }
    }

    static func allowsChange(from state: SMAppService.Status) -> Bool {
        switch state {
        case .enabled, .requiresApproval, .notFound, .notRegistered: return true
        @unknown default: return false
        }
    }
}

private func verifyBundleSignature() {
    var code: SecStaticCode?
    let create = SecStaticCodeCreateWithPath(Bundle.main.bundleURL as CFURL, [], &code)
    // Validate the sealed resources as well as the executable before asking macOS to change registration.
    guard create == errSecSuccess, let code,
          SecStaticCodeCheckValidity(code, SecCSFlags(rawValue: kSecCSStrictValidate), nil) == errSecSuccess else {
        fail("The prepared ReasonBraid Host bundle's signature does not verify.")
    }
}

private func inspectPressure(_ option: String) -> Data {
    let arguments = pressureCommand()
    let check = Process()
    let output = Pipe()
    check.executableURL = URL(fileURLWithPath: arguments[0])
    check.arguments = Array(arguments.dropFirst()) + [option]
    check.standardInput = FileHandle.nullDevice
    check.standardOutput = output
    do {
        try check.run()
    } catch {
        fail("The ReasonBraid queue inspection could not start.")
    }
    let data = output.fileHandleForReading.readDataToEndOfFile()
    check.waitUntilExit()
    guard check.terminationReason == .exit, check.terminationStatus == 0 else {
        fail("The prepared ReasonBraid Host queue could not be verified.")
    }
    return data
}

private func reportHealth(service: SMAppService) {
    verifyBundleSignature()
    let data = inspectPressure("--health")
    guard let sample = try? JSONSerialization.jsonObject(with: data),
          let output = try? JSONSerialization.data(withJSONObject: [
              "state": registrationState(service.status),
              "pressure": sample,
          ], options: [.sortedKeys]) else {
        fail("The ReasonBraid pressure health report is invalid.")
    }
    print(String(decoding: output, as: UTF8.self))
}

private func reconcile(_ change: ApprovalChange, service: SMAppService) {
    verifyBundleSignature()
    _ = inspectPressure("--verify-queue")
    let before = service.status
    if change.isComplete(before) {
        reportRegistration(before, changed: false)
        return
    }
    guard ApprovalChange.allowsChange(from: before) else {
        fail("macOS returned an unknown ReasonBraid Host registration state.")
    }
    do {
        switch change {
        case .register: try service.register()
        case .unregister: try service.unregister()
        }
    } catch {
        let current = service.status
        if change.isComplete(current) {
            reportRegistration(current, changed: false)
            return
        }
        fail("macOS could not \(change.rawValue) the ReasonBraid Host service: \(error.localizedDescription)")
    }
    let current = service.status
    guard change.isComplete(current) else {
        fail("macOS did not confirm the requested ReasonBraid Host registration state.")
    }
    reportRegistration(current, changed: true)
}

guard Bundle.main.bundleIdentifier == bundleID else {
    fail("Run the helper from its ReasonBraid Host app bundle.")
}
switch Array(CommandLine.arguments.dropFirst()) {
case ["status"]: reportRegistration(SMAppService.agent(plistName: pressurePlist).status)
case ["health"]: reportHealth(service: SMAppService.agent(plistName: pressurePlist))
case ["run-pressure"]: runPressure()
case ["register"]: reconcile(.register, service: SMAppService.agent(plistName: pressurePlist))
case ["unregister"]: reconcile(.unregister, service: SMAppService.agent(plistName: pressurePlist))
default: fail("Use status, health, register, unregister, or run-pressure.")
}
