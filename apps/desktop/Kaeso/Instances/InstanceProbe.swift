import Foundation

enum ProbeResult: Equatable, Sendable {
    case kaeso
    case notKaeso
    case unreachable(String)
}

struct InstanceProbe: Sendable {
    var session: URLSession = .shared
    var timeout: TimeInterval = 10

    private struct Methods: Decodable {
        let password: Bool
        let magic_link: Bool
    }

    // Asks the install's public sign-in methods: every Kaeso install answers them without a session.
    func check(_ origin: URL) async -> ProbeResult {
        var request = URLRequest(url: origin.appending(path: "platform/v1/auth/methods"), timeoutInterval: timeout)
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        do {
            let (data, response) = try await session.data(for: request)
            guard let http = response as? HTTPURLResponse, http.statusCode == 200 else { return .notKaeso }
            return (try? JSONDecoder().decode(Methods.self, from: data)) == nil ? .notKaeso : .kaeso
        } catch {
            return .unreachable(error.localizedDescription)
        }
    }
}
