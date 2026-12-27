import Foundation

struct AuthMethods: Decodable, Equatable, Sendable {
    var appHandoff: Bool
    // Nobody has an account yet.
    var isNew: Bool

    private enum CodingKeys: String, CodingKey {
        case appHandoff = "app_handoff"
        case setUp = "set_up"
    }

    init(appHandoff: Bool, isNew: Bool = false) {
        self.appHandoff = appHandoff
        self.isNew = isNew
    }

    // Installs from before the handoff don't send the field; they sign in inside the app as they always did.
    init(from decoder: any Decoder) throws {
        let fields = try decoder.container(keyedBy: CodingKeys.self)
        appHandoff = try fields.decodeIfPresent(Bool.self, forKey: .appHandoff) ?? false
        isNew = try fields.decodeIfPresent(Bool.self, forKey: .setUp) == false
    }

    static func decode(_ data: Data, response: URLResponse) -> AuthMethods? {
        guard let http = response as? HTTPURLResponse, http.statusCode == 200 else { return nil }
        return try? JSONDecoder().decode(AuthMethods.self, from: data)
    }
}

struct AuthMethodsReader: Sendable {
    static let timeout: TimeInterval = 5

    // The methods are public: a session of its own keeps the web view's cookies out of the request and nothing of the answer stays behind.
    static let session: URLSession = {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.httpCookieStorage = nil
        configuration.httpCookieAcceptPolicy = .never
        configuration.httpShouldSetCookies = false
        configuration.urlCache = nil
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.timeoutIntervalForRequest = timeout
        configuration.timeoutIntervalForResource = timeout
        configuration.waitsForConnectivity = false
        return URLSession(configuration: configuration)
    }()

    var fetch: @Sendable (URLRequest) async throws -> (Data, URLResponse)

    init(fetch: @escaping @Sendable (URLRequest) async throws -> (Data, URLResponse)) {
        self.fetch = fetch
    }

    init(session: URLSession = AuthMethodsReader.session) {
        self.init { try await session.data(for: $0) }
    }

    static func request(for origin: URL) -> URLRequest {
        var request = URLRequest(url: origin.appending(path: "platform/v1/auth/methods"), cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: timeout)
        request.httpShouldHandleCookies = false
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        return request
    }

    func read(_ origin: URL) async -> AuthMethods? {
        guard let (data, response) = try? await fetch(Self.request(for: origin)) else { return nil }
        return AuthMethods.decode(data, response: response)
    }
}
