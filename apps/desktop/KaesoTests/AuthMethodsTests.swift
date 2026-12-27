import XCTest
@testable import Kaeso

final class AuthMethodsTests: XCTestCase {
    private let origin = URL(string: "https://kaeso.example.com")!

    private func response(_ status: Int) -> URLResponse {
        HTTPURLResponse(url: origin, statusCode: status, httpVersion: "HTTP/1.1", headerFields: ["Content-Type": "application/json"])!
    }

    private let current = Data("""
    {"password":true,"magic_link":true,"sso_required":false,"sign_up":false,"set_up":true,"demo":false,"legal":{"imprint_url":null,"privacy_url":null},"app_handoff":true}
    """.utf8)

    private let older = Data("""
    {"password":true,"magic_link":true,"sso_required":false,"sign_up":false,"set_up":true,"demo":false,"legal":{"imprint_url":null,"privacy_url":null}}
    """.utf8)

    func testAnInstallThatHandsOffSaysSo() {
        XCTAssertEqual(AuthMethods.decode(current, response: response(200)), AuthMethods(appHandoff: true))
    }

    func testAnOlderInstallWithoutTheFieldSignsInInsideTheApp() {
        XCTAssertEqual(AuthMethods.decode(older, response: response(200)), AuthMethods(appHandoff: false))
    }

    func testAnInstallThatTurnsTheHandoffOffSignsInInsideTheApp() {
        XCTAssertEqual(AuthMethods.decode(Data(#"{"app_handoff":false}"#.utf8), response: response(200)), AuthMethods(appHandoff: false))
    }

    func testOnlyAnInstallThatSaysSoHasNoAccountYet() {
        XCTAssertEqual(AuthMethods.decode(Data(#"{"set_up":false}"#.utf8), response: response(200))?.isNew, true)
        XCTAssertEqual(AuthMethods.decode(current, response: response(200))?.isNew, false)
        XCTAssertEqual(AuthMethods.decode(Data("{}".utf8), response: response(200))?.isNew, false)
    }

    func testAnythingElseIsNoAnswer() {
        XCTAssertNil(AuthMethods.decode(current, response: response(503)))
        XCTAssertNil(AuthMethods.decode(Data("<html></html>".utf8), response: response(200)))
        XCTAssertNil(AuthMethods.decode(Data(#"{"app_handoff":"yes"}"#.utf8), response: response(200)))
        XCTAssertNil(AuthMethods.decode(Data("[]".utf8), response: response(200)))
        XCTAssertNil(AuthMethods.decode(current, response: URLResponse(url: origin, mimeType: nil, expectedContentLength: 0, textEncodingName: nil)))
    }

    func testTheRequestAsksThePublicMethodsWithoutCookiesAndWithAShortTimeout() {
        let request = AuthMethodsReader.request(for: origin)
        XCTAssertEqual(request.url?.absoluteString, "https://kaeso.example.com/platform/v1/auth/methods")
        XCTAssertEqual(request.httpMethod, "GET")
        XCTAssertFalse(request.httpShouldHandleCookies)
        XCTAssertLessThanOrEqual(request.timeoutInterval, 5)
        XCTAssertEqual(request.value(forHTTPHeaderField: "Accept"), "application/json")
        XCTAssertNil(request.value(forHTTPHeaderField: "Cookie"))
        XCTAssertEqual(AuthMethodsReader.request(for: URL(string: "http://localhost:3000")!).url?.absoluteString, "http://localhost:3000/platform/v1/auth/methods")
    }

    func testTheSessionKeepsNoCookiesAndNoCache() {
        let configuration = AuthMethodsReader.session.configuration
        XCTAssertNil(configuration.httpCookieStorage)
        XCTAssertFalse(configuration.httpShouldSetCookies)
        XCTAssertEqual(configuration.httpCookieAcceptPolicy, .never)
        XCTAssertNil(configuration.urlCache)
        XCTAssertLessThanOrEqual(configuration.timeoutIntervalForRequest, 5)
        XCTAssertLessThanOrEqual(configuration.timeoutIntervalForResource, 5)
    }

    func testTheReaderReturnsTheAnswerOrNothing() async {
        let answer = (current, response(200))
        let asked = AuthMethodsReader { request in
            XCTAssertEqual(request.url?.path(), "/platform/v1/auth/methods")
            return answer
        }
        let methods = await asked.read(origin)
        XCTAssertEqual(methods, AuthMethods(appHandoff: true))
        let failing = AuthMethodsReader { _ in throw URLError(.timedOut) }
        let nothing = await failing.read(origin)
        XCTAssertNil(nothing)
    }
}
