import SwiftUI
import WebKit

/// WKWebView wrapper. The first request can land before the Rust thread is
/// listening, so failed provisional navigations are retried a few times.
struct RushWebView: UIViewRepresentable {
    let url: URL

    func makeCoordinator() -> Coordinator {
        Coordinator(url: url)
    }

    func makeUIView(context: Context) -> WKWebView {
        let configuration = WKWebViewConfiguration()
        configuration.allowsInlineMediaPlayback = true
        configuration.mediaTypesRequiringUserActionForPlayback = []

        let webView = WKWebView(frame: .zero, configuration: configuration)
        webView.navigationDelegate = context.coordinator
        webView.isOpaque = false
        webView.backgroundColor = UIColor(red: 0.957, green: 0.937, blue: 0.890, alpha: 1)
        webView.scrollView.backgroundColor = webView.backgroundColor
        context.coordinator.load(into: webView)
        return webView
    }

    func updateUIView(_ uiView: WKWebView, context: Context) {}

    final class Coordinator: NSObject, WKNavigationDelegate {
        private let url: URL
        private var attempts = 0
        private let maxAttempts = 12

        init(url: URL) {
            self.url = url
        }

        func load(into webView: WKWebView) {
            webView.load(URLRequest(url: url, timeoutInterval: 10))
        }

        func webView(
            _ webView: WKWebView,
            didFailProvisionalNavigation navigation: WKNavigation!,
            withError error: Error
        ) {
            guard attempts < maxAttempts else { return }
            attempts += 1
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) { [weak self, weak webView] in
                guard let self, let webView else { return }
                self.load(into: webView)
            }
        }
    }
}
