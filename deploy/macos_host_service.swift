import Darwin
import Foundation
import Security
import ServiceManagement

private let bundleID = "org.reasonbraid.host-service"

private enum HostService: String {
    case pressure
    case dispatcher

    var agent: SMAppService {
        let label = self == .pressure ? "pressure" : "mailbox.named"
        return SMAppService.agent(plistName: "org.reasonbraid.host-coordinator.\(label).plist")
    }
}

private struct HostConfiguration: Decodable {
    let queue: String
    let queueFingerprint: String
    let checkoutInode: UInt64
    let checkoutVolume: String
    let maximumUsedPercent: Int
    let python: String
    let pythonInCheckout: Bool
    let dispatcherArguments: [String]?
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

private func readConfiguration() -> HostConfiguration {
    guard let resource = Bundle.main.url(forResource: "pressure", withExtension: "json"),
          let data = try? Data(contentsOf: resource),
          let config = try? JSONDecoder().decode(HostConfiguration.self, from: data) else {
        fail("The ReasonBraid Host configuration is missing or invalid.")
    }
    return config
}

private func hostCommand(_ service: HostService, operation: String) -> [String] {
    let config = readConfiguration()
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
    let interpreter = [python, "-E", "-s", "-B"]
    let queue = ["--state-dir", config.queue, "--if-queue", config.queueFingerprint]
    let cap = ["--max-used-percent", String(config.maximumUsedPercent)]
    switch service {
    case .pressure:
        return interpreter + ["deploy/coordinate_host.py", "--state-dir", config.queue, "pressure",
                              "--if-queue", config.queueFingerprint, operation] + cap
    case .dispatcher:
        guard let options = config.dispatcherArguments else {
            fail("This ReasonBraid Host bundle has no configured dispatcher.")
        }
        let command = interpreter + ["deploy/coordinate_host_mailbox.py", operation] + queue
        return operation == "--status" ? command : command + options + (operation == "--watch" ? cap : [])
    }
}

private func runService(_ service: HostService) -> Never {
    if service == .dispatcher {
        verifyBundleSignature()
        _ = inspectService(.dispatcher, option: "--verify-scope")
    }
    let arguments = hostCommand(service, operation: "--watch")
    var argv = arguments.map { strdup($0) }
    guard argv.allSatisfy({ $0 != nil }) else {
        fail("ReasonBraid could not prepare the \(service.rawValue) command.")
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

private func inspectService(_ service: HostService, option: String) -> Data {
    let arguments = hostCommand(service, operation: option)
    let check = Process()
    let output = Pipe()
    check.executableURL = URL(fileURLWithPath: arguments[0])
    check.arguments = Array(arguments.dropFirst())
    check.standardInput = FileHandle.nullDevice
    check.standardOutput = output
    do {
        try check.run()
    } catch {
        fail("The ReasonBraid \(service.rawValue) inspection could not start.")
    }
    let data = output.fileHandleForReading.readDataToEndOfFile()
    check.waitUntilExit()
    guard check.terminationReason == .exit, check.terminationStatus == 0 else {
        fail("ReasonBraid could not verify the prepared \(service.rawValue) scope.")
    }
    return data
}

private func reportHealth(_ service: HostService) {
    verifyBundleSignature()
    let data = inspectService(service, option: service == .pressure ? "--health" : "--status")
    guard let sample = try? JSONSerialization.jsonObject(with: data),
          let output = try? JSONSerialization.data(withJSONObject: [
              "state": registrationState(service.agent.status),
              service.rawValue: sample,
          ], options: [.sortedKeys]) else {
        fail("The ReasonBraid service health report is invalid.")
    }
    print(String(decoding: output, as: UTF8.self))
}

private func reconcile(_ change: ApprovalChange, for kind: HostService) {
    verifyBundleSignature()
    _ = inspectService(.pressure, option: "--verify-queue")
    if change == .register && kind == .dispatcher {
        _ = inspectService(.dispatcher, option: "--verify-scope")
        guard HostService.pressure.agent.status == .enabled else {
            fail("Enable this bundle's pressure service before registering its dispatcher.")
        }
    } else if change == .unregister && kind == .pressure && readConfiguration().dispatcherArguments != nil {
        guard ApprovalChange.unregister.isComplete(HostService.dispatcher.agent.status) else {
            fail("Unregister this bundle's dispatcher before removing its pressure service.")
        }
    }
    let service = kind.agent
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

private func runControl(_ verb: String, for service: HostService) {
    if service == .dispatcher && readConfiguration().dispatcherArguments == nil {
        fail("This ReasonBraid Host bundle has no configured dispatcher.")
    }
    switch verb {
    case "status": reportRegistration(service.agent.status)
    case "health": reportHealth(service)
    case "register": reconcile(.register, for: service)
    case "unregister": reconcile(.unregister, for: service)
    default: fail("Use status, health, register, or unregister with an optional dispatcher argument.")
    }
}

guard Bundle.main.bundleIdentifier == bundleID else {
    fail("Run the helper from its ReasonBraid Host app bundle.")
}
let arguments = Array(CommandLine.arguments.dropFirst())
switch arguments {
case ["run-pressure"]: runService(.pressure)
case ["run-dispatcher"]: runService(.dispatcher)
default:
    guard let verb = arguments.first else {
        fail("Use status, health, register, or unregister with an optional dispatcher argument.")
    }
    switch Array(arguments.dropFirst()) {
    case []: runControl(verb, for: .pressure)
    case ["dispatcher"]: runControl(verb, for: .dispatcher)
    default: fail("Use status, health, register, or unregister with an optional dispatcher argument.")
    }
}
