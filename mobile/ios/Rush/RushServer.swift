import Foundation

/// Boots the embedded Rust engine on the loopback interface.
enum RushServer {
    static let port: UInt16 = 12000
    private static var started = false

    static var baseURL: URL {
        URL(string: "http://127.0.0.1:\(port)/")!
    }

    static func start() {
        guard !started else { return }
        let manager = FileManager.default
        guard let base = manager.urls(for: .applicationSupportDirectory, in: .userDomainMask).first else {
            return
        }
        let dataDir = base.appendingPathComponent("rush-data", isDirectory: true)
        try? manager.createDirectory(at: dataDir, withIntermediateDirectories: true)
        let code = dataDir.path.withCString { rush_start_server(port, $0) }
        started = code == 0
    }
}
