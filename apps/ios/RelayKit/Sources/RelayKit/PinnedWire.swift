// La montre n'a pas de réseau à elle : tout passe par l'iPhone.
#if canImport(Security) && !os(watchOS)
import CryptoKit
import Foundation
import os
import Security

/// Le vrai serveur : HTTPS et WebSocket, avec un seul certificat accepté, celui de l'empreinte lue à
/// l'appairage. L'autorité publique ne compte pas : ce certificat est signé par l'agent lui-même.
public final class PinnedWire: Wire {
  private let base: URLComponents
  private let token: String?
  private let session: URLSession
  private let guardian: Guardian

  /// `connections` : une page en ouvre plusieurs à la fois, et chacune est un WebSocket.
  public init(host: String, port: Int, fingerprint: String, token: String?, connections: Int = 6) {
    var base = URLComponents()
    (base.scheme, base.host, base.port) = ("https", host, port)
    self.base = base
    self.token = token
    guardian = Guardian(fingerprint: fingerprint, host: host)
    let settings = URLSessionConfiguration.ephemeral
    settings.urlCache = nil
    settings.httpCookieStorage = nil
    settings.urlCredentialStorage = nil
    settings.waitsForConnectivity = false
    settings.httpMaximumConnectionsPerHost = connections
    settings.tlsMinimumSupportedProtocolVersion = .TLSv13
    session = URLSession(configuration: settings, delegate: guardian, delegateQueue: nil)
  }

  deinit { session.invalidateAndCancel() }

  private func prepared(_ request: WireRequest, scheme: String) throws -> URLRequest {
    var parts = base
    parts.scheme = scheme
    guard let origin = parts.string, let url = URL(string: origin + request.target) else {
      throw Failure("invalid_response", detail: "adresse impossible")
    }
    var prepared = URLRequest(url: url, timeoutInterval: request.timeout)
    prepared.httpMethod = request.method
    if let token { prepared.setValue("Bearer \(token)", forHTTPHeaderField: "Authorization") }
    if let body = request.body {
      prepared.httpBody = body
      prepared.setValue(request.type, forHTTPHeaderField: "Content-Type")
    }
    return prepared
  }

  public func send(_ request: WireRequest) async throws -> Data {
    let (data, response): (Data, URLResponse)
    do { (data, response) = try await session.data(for: prepared(request, scheme: "https")) } catch { throw guardian.explain(error) }
    guard let status = (response as? HTTPURLResponse)?.statusCode else { throw Failure("invalid_response") }
    guard (200..<300).contains(status) else { throw Self.refusal(status, data) }
    return data
  }

  static func refusal(_ status: Int, _ data: Data) -> Failure {
    if let error = try? RelayAPI.decode(ErrorBody.self, from: data).error { return Failure(error.code, detail: error.message) }
    return status == 401 ? Failure("unauthorized") : Failure("invalid_response", detail: "HTTP \(status)")
  }

  public func open(_ request: WireRequest) async throws -> any WireSocket {
    let task = session.webSocketTask(with: try prepared(request, scheme: "wss"))
    // Un instantané de terminal dépasse vite le mégaoctet accepté par défaut.
    task.maximumMessageSize = 32 << 20
    task.resume()
    return Socket(task: task, guardian: guardian)
  }

  private struct Socket: WireSocket {
    let task: URLSessionWebSocketTask
    let guardian: Guardian

    func receive() async throws -> WireMessage {
      do {
        switch try await task.receive() {
        case .data(let data): return .data(data)
        case .string(let text): return .text(text)
        @unknown default: throw Failure("invalid_response")
        }
      } catch {
        if (task.response as? HTTPURLResponse)?.statusCode == 401 { throw Failure("unauthorized") }
        throw guardian.explain(error)
      }
    }

    func send(_ message: WireMessage) async throws {
      do {
        switch message {
        case .text(let text): try await task.send(.string(text))
        case .data(let data): try await task.send(.data(data))
        }
      } catch { throw guardian.explain(error) }
    }

    func ping() async throws {
      try await withCheckedThrowingContinuation { (waiting: CheckedContinuation<Void, any Error>) in
        // Annulée, la tâche peut rappeler deux fois : seule la première compte.
        let once = Once()
        task.sendPing { error in
          guard once.first() else { return }
          if let error { waiting.resume(throwing: guardian.explain(error)) } else { waiting.resume() }
        }
      }
    }

    func close() { task.cancel(with: .goingAway, reason: nil) }
  }

  private final class Once: Sendable {
    private let done = OSAllocatedUnfairLock(initialState: false)
    func first() -> Bool { done.withLock { done in defer { done = true }; return !done } }
  }

  private final class Guardian: NSObject, URLSessionTaskDelegate, @unchecked Sendable {
    private let fingerprint: String
    private let host: String
    private let lock = NSLock()
    private var mismatch = false

    init(fingerprint: String, host: String) { (self.fingerprint, self.host) = (fingerprint, host) }

    // Avec un bloc plutôt qu'en `async` : Swift 6.3 s'arrête en compilant ces deux méthodes sinon.
    func urlSession(_ session: URLSession, didReceive challenge: URLAuthenticationChallenge, completionHandler: @escaping @Sendable (URLSession.AuthChallengeDisposition, URLCredential?) -> Void) {
      let space = challenge.protectionSpace
      guard space.authenticationMethod == NSURLAuthenticationMethodServerTrust, space.host == host,
        let trust = space.serverTrust,
        let chain = SecTrustCopyCertificateChain(trust) as? [SecCertificate], let leaf = chain.first
      else { return completionHandler(.cancelAuthenticationChallenge, nil) }
      let digest = SHA256.hash(data: SecCertificateCopyData(leaf) as Data)
      let matches = digest.map { String(format: "%02x", $0) }.joined() == fingerprint
      lock.withLock { mismatch = !matches }
      completionHandler(matches ? .useCredential : .cancelAuthenticationChallenge, matches ? URLCredential(trust: trust) : nil)
    }

    /// Aucune redirection : le jeton ne doit partir vers aucune autre adresse.
    func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest, completionHandler: @escaping @Sendable (URLRequest?) -> Void) {
      completionHandler(nil)
    }

    func explain(_ error: any Error) -> any Error {
      if error is Failure || error is CancellationError { return error }
      guard let error = error as? URLError else { return Failure("offline", detail: error.localizedDescription) }
      if lock.withLock({ mismatch }) { return Failure("certificate_changed") }
      switch error.code {
      case .cancelled: return CancellationError()
      case .timedOut: return Failure("timeout", detail: error.localizedDescription)
      default: return Failure("offline", detail: "\(error.localizedDescription) (\(error.errorCode))")
      }
    }
  }
}
#endif
