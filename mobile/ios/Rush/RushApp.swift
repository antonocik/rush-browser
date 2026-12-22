import SwiftUI

@main
struct RushApp: App {
    init() {
        RushServer.start()
    }

    var body: some Scene {
        WindowGroup {
            RushWebView(url: RushServer.baseURL)
                .ignoresSafeArea(.container, edges: .bottom)
        }
    }
}
