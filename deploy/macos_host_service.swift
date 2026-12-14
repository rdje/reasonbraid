import Darwin
import Dispatch
import Foundation
import Security
import ServiceManagement

private let bundleIDPrefix = "org.reasonbraid.host-service"
private let controlUsage = "Use status, health, register, unregister, or local-services."

private enum HostService: String, CaseIterable {
    case pressure
    case dispatcher
    case watcher
    case fleet

    var launchdLabel: String {
        let label: String
        switch self {
        case .pressure: label = "org.reasonbraid.host-coordinator.pressure"
        case .dispatcher: label = "org.reasonbraid.host-coordinator.mailbox.named"
        case .watcher: label = "org.reasonbraid.mailbox-host"
        case .fleet: label = "org.reasonbraid.mailbox-fleet"
        }
        return "\(label).\(configuration.instance)"
    }

    var agent: SMAppService {
        return SMAppService.agent(plistName: "\(launchdLabel).plist")
    }

    var configured: Bool {
        switch self {
        case .pressure: return configuration.queue != nil
        case .dispatcher: return configuration.dispatcherArguments != nil
        case .watcher: return configuration.watcherArguments != nil
        case .fleet: return configuration.fleetArguments != nil
        }
    }

    func requireConfiguration() {
        guard configured else {
            fail("This ReasonBraid Host bundle has no configured \(rawValue) service.")
        }
    }
}

private struct HostConfiguration: Decodable {
    let instance: String
    let bundleInode: UInt64
    let queue: String?
    let queueFingerprint: String?
    let checkoutInode: UInt64
    let checkoutVolume: String
    let maximumUsedPercent: Int
    let python: String
    let pythonInCheckout: Bool
    let dispatcherArguments: [String]?
    let watcherArguments: [String]?
    let fleetArguments: [String]?

    var primaryService: HostService {
        if queue != nil {
            return .pressure
        }
        return fleetArguments != nil ? .fleet : .watcher
    }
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
    var metadata = stat()
    guard Bundle.main.bundleIdentifier == "\(bundleIDPrefix).\(config.instance)",
          lstat(Bundle.main.bundleURL.path, &metadata) == 0,
          metadata.st_mode & mode_t(S_IFMT) == mode_t(S_IFDIR), metadata.st_ino == config.bundleInode else {
        fail("Run the helper from its original prepared ReasonBraid Host app bundle.")
    }
    return config
}

private func hostCommand(_ service: HostService, operation: String) -> [String] {
    let config = configuration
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
    if service == .fleet {
        guard let options = config.fleetArguments else {
            fail("This ReasonBraid Host bundle has no configured fleet service.")
        }
        let mode = operation == "--watch" ? [] : [operation]
        return interpreter + ["deploy/supervise_mailbox_fleet.py"] + mode + options
    }
    if service == .watcher {
        guard let options = config.watcherArguments else {
            fail("This ReasonBraid Host bundle has no configured watcher service.")
        }
        return interpreter + ["deploy/run_named_mailbox_watcher.py", operation] + options
    }
    guard let queuePath = config.queue, let fingerprint = config.queueFingerprint else {
        fail("This ReasonBraid Host bundle has no configured coordinator queue.")
    }
    let queue = ["--state-dir", queuePath, "--if-queue", fingerprint]
    let cap = ["--max-used-percent", String(config.maximumUsedPercent)]
    if service == .pressure {
        return interpreter + ["deploy/coordinate_host.py", "--state-dir", queuePath, "pressure",
                              "--if-queue", fingerprint, operation] + cap
    }
    guard let options = config.dispatcherArguments else {
        fail("This ReasonBraid Host bundle has no configured dispatcher.")
    }
    let command = interpreter + ["deploy/coordinate_host_mailbox.py", operation] + queue
    return operation == "--status" ? command : command + options + (operation == "--watch" ? cap : [])
}

private func runService(_ service: HostService) -> Never {
    service.requireConfiguration()
    if service == .dispatcher {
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
    let data = inspectService(service, option: service == .dispatcher ? "--status" : "--health")
    guard let sample = try? JSONSerialization.jsonObject(with: data),
          let output = try? JSONSerialization.data(withJSONObject: [
              "state": registrationState(service.agent.status),
              service.rawValue: sample,
          ], options: [.sortedKeys]) else {
        fail("The ReasonBraid service health report is invalid.")
    }
    print(String(decoding: output, as: UTF8.self))
}

private func waitForDeparture(_ service: HostService) {
    let target = "gui/\(geteuid())/\(service.launchdLabel)"
    let deadline = DispatchTime.now() + .seconds(15)
    while DispatchTime.now() < deadline {
        let inspection = Process()
        let finished = DispatchSemaphore(value: 0)
        inspection.executableURL = URL(fileURLWithPath: "/bin/launchctl")
        inspection.arguments = ["print", target]
        inspection.standardInput = FileHandle.nullDevice
        inspection.standardOutput = FileHandle.nullDevice
        inspection.standardError = FileHandle.nullDevice
        inspection.terminationHandler = { _ in finished.signal() }
        do {
            try inspection.run()
        } catch {
            fail("ReasonBraid could not inspect the exact launchd job \(target).")
        }
        guard finished.wait(timeout: deadline) == .success else {
            if inspection.isRunning {
                inspection.terminate()
            }
            break
        }
        guard inspection.terminationReason == .exit else {
            fail("The launchd inspection did not exit normally for \(target).")
        }
        switch inspection.terminationStatus {
        case 113: return  // launchctl reports the exact job absent.
        case 0: Thread.sleep(forTimeInterval: 0.1)
        case let code: fail("The launchd inspection exited \(code) for \(target).")
        }
    }
    fail("ReasonBraid could not confirm departure of \(target) within 15 seconds. Retry removal from the original app.")
}

private func reconcile(_ change: ApprovalChange, for kind: HostService) {
    func complete(_ state: SMAppService.Status, changed: Bool) {
        if change == .unregister {
            waitForDeparture(kind)
        }
        reportRegistration(state, changed: changed)
    }

    if kind == .watcher || kind == .fleet {
        if change == .register {
            _ = inspectService(kind, option: "--verify-scope")
        }
    } else {
        _ = inspectService(.pressure, option: "--verify-queue")
    }
    if change == .register && kind == .dispatcher {
        _ = inspectService(.dispatcher, option: "--verify-scope")
        guard HostService.pressure.agent.status == .enabled else {
            fail("Enable this bundle's pressure service before registering its dispatcher.")
        }
    } else if change == .unregister && kind == .pressure && configuration.dispatcherArguments != nil {
        guard ApprovalChange.unregister.isComplete(HostService.dispatcher.agent.status) else {
            fail("Unregister this bundle's dispatcher before removing its pressure service.")
        }
        waitForDeparture(.dispatcher)
    }
    let service = kind.agent
    let before = service.status
    if change.isComplete(before) {
        complete(before, changed: false)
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
            complete(current, changed: false)
            return
        }
        fail("macOS could not \(change.rawValue) the ReasonBraid Host service: \(error.localizedDescription)")
    }
    let current = service.status
    guard change.isComplete(current) else {
        fail("macOS did not confirm the requested ReasonBraid Host registration state.")
    }
    complete(current, changed: true)
}

private func runControl(_ verb: String, for service: HostService) {
    service.requireConfiguration()
    switch verb {
    case "status": reportRegistration(service.agent.status)
    case "health": reportHealth(service)
    case "register": reconcile(.register, for: service)
    case "unregister": reconcile(.unregister, for: service)
    default: fail(controlUsage)
    }
}

private func reportLocalServices() {
    let services = HostService.allCases.filter { $0.configured }
    for service in services {
        guard ApprovalChange.unregister.isComplete(service.agent.status) else {
            fail("Unregister the prepared \(service.rawValue) login job before starting it under the local launcher.")
        }
        waitForDeparture(service)
        switch service {
        case .pressure: _ = inspectService(.pressure, option: "--verify-queue")
        case .dispatcher, .watcher, .fleet: _ = inspectService(service, option: "--verify-scope")
        }
    }
    let data = try? JSONEncoder().encode(services.map(\.rawValue))
    guard let data else { fail("ReasonBraid could not encode its configured local services.") }
    print(String(decoding: data, as: UTF8.self))
}

private let configuration = readConfiguration()
verifyBundleSignature()
let arguments = Array(CommandLine.arguments.dropFirst())
switch arguments {
case ["run-pressure"]: runService(.pressure)
case ["run-dispatcher"]: runService(.dispatcher)
case ["run-watcher"]: runService(.watcher)
case ["run-fleet"]: runService(.fleet)
case ["local-services"]: reportLocalServices()
default:
    guard let verb = arguments.first else {
        fail(controlUsage)
    }
    switch Array(arguments.dropFirst()) {
    case []: runControl(verb, for: configuration.primaryService)
    case ["pressure"]: runControl(verb, for: .pressure)
    case ["dispatcher"]: runControl(verb, for: .dispatcher)
    case ["watcher"]: runControl(verb, for: .watcher)
    case ["fleet"]: runControl(verb, for: .fleet)
    default: fail(controlUsage)
    }
}
