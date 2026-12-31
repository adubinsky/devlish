// Publisher-only bridge linked into devlish-core. Preserve the Mini's Keychain
// record and HKDF inputs so an enrolled identity never needs to be exported.
import AppKit
import CryptoKit
import LocalAuthentication
import Security

private struct Box: Codable {
    let wrapped, peer, sealed, pub: Data
}

private struct Failure: LocalizedError {
    let message: String
    init(_ message: String) { self.message = message }
    var errorDescription: String? { message }
}

private struct Identity {
    let service: String
    let name: String

    var item: [String: Any] {
        [kSecClass as String: kSecClassGenericPassword,
         kSecAttrService as String: service, kSecAttrAccount as String: name]
    }

    func read() throws -> Box? {
        var query = item
        query[kSecReturnData as String] = true
        var result: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &result)
        if status == errSecItemNotFound { return nil }
        guard status == errSecSuccess, let data = result as? Data else {
            throw Failure("Cannot read Keychain item (OSStatus \(status)).")
        }
        return try JSONDecoder().decode(Box.self, from: data)
    }

    func derive(_ secret: SharedSecret) -> SymmetricKey {
        secret.hkdfDerivedSymmetricKey(using: SHA256.self, salt: Data(service.utf8),
            sharedInfo: Data(name.utf8), outputByteCount: 32)
    }

    var builder: Bool { service == "io.dealstar.devlish.checklist.builder" }
    func enroll() throws -> Data {
        if let existing = try read() { return existing.pub }
        guard SecureEnclave.isAvailable,
              let acl = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
                  [.privateKeyUsage, .userPresence], nil) else {
            throw Failure("Enrollment requires a Mac with an available Secure Enclave.")
        }
        try approve(builder ? "Create the dedicated checklist builder key?" : "Create a Devlish signing key?", "Create key")
        let wrap = try SecureEnclave.P256.KeyAgreement.PrivateKey(accessControl: acl)
        let peer = P256.KeyAgreement.PrivateKey()
        let secret = try peer.sharedSecretFromKeyAgreement(with: wrap.publicKey)
        let key = Curve25519.Signing.PrivateKey()
        let pub = key.publicKey.rawRepresentation
        let sealed = try AES.GCM.seal(key.rawRepresentation, using: derive(secret), authenticating: pub)
        guard let bytes = sealed.combined else { throw Failure("Key protection failed.") }
        let box = Box(wrapped: wrap.dataRepresentation, peer: peer.publicKey.x963Representation,
                      sealed: bytes, pub: pub)
        var query = item
        query[kSecAttrLabel as String] = "Devlish release signing · \(name)"
        query[kSecValueData as String] = try JSONEncoder().encode(box)
        let status = SecItemAdd(query as CFDictionary, nil)
        guard status == errSecSuccess, try read()?.pub == pub else {
            throw Failure("Keychain enrollment failed (OSStatus \(status)).")
        }
        return pub
    }

    func approve(_ summary: String, _ action: String) throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.activate(ignoringOtherApps: true)
        let alert = NSAlert()
        alert.messageText = action + " · " + name
        alert.informativeText = service + "\n\n" + summary
        alert.addButton(withTitle: action).keyEquivalent = ""
        alert.addButton(withTitle: "Cancel").keyEquivalent = "\r"
        guard alert.runModal() == .alertFirstButtonReturn else { throw Failure("Cancelled.") }
    }

    func sign(_ message: Data, expected: Data, summary: String) throws -> Data {
        guard let box = try read(), box.pub == expected else {
            throw Failure("Keychain identity missing or different from the trusted key.")
        }
        try approve(summary, builder ? "Sign build record" : "Sign release")
        let context = LAContext()
        defer { context.invalidate() }
        context.localizedReason = builder ? "Sign the checklist build record" : "Authorize the Devlish release with \(name)"
        let wrap = try SecureEnclave.P256.KeyAgreement.PrivateKey(
            dataRepresentation: box.wrapped, authenticationContext: context)
        let peer = try P256.KeyAgreement.PublicKey(x963Representation: box.peer)
        let secret = try wrap.sharedSecretFromKeyAgreement(with: peer)
        let seed = try AES.GCM.open(AES.GCM.SealedBox(combined: box.sealed),
                                    using: derive(secret), authenticating: box.pub)
        let key = try Curve25519.Signing.PrivateKey(rawRepresentation: seed)
        guard key.publicKey.rawRepresentation == expected else { throw Failure("Key mismatch.") }
        return try key.signature(for: message)
    }
}

// The caller supplies a 64-byte buffer. Return 32 for a public key, 64 for
// a signature, or zero with a diagnostic. All secret material stays in Swift.
@_cdecl("devlish_release_key")
public func releaseKey(_ service: UnsafePointer<CChar>, _ name: UnsafePointer<CChar>,
                       _ summary: UnsafePointer<CChar>, _ message: UnsafePointer<UInt8>?,
                       _ count: Int, _ expected: UnsafePointer<UInt8>?,
                       _ output: UnsafeMutablePointer<UInt8>) -> Int {
    autoreleasepool {
        do {
            let identity = Identity(service: String(cString: service), name: String(cString: name))
            let result: Data
            if let expected {
                let pin = Data(bytes: expected, count: 32)
                if let message {
                    result = try identity.sign(Data(bytes: message, count: count),
                        expected: pin, summary: String(cString: summary))
                } else {
                    guard let box = try identity.read(), box.pub == pin else {
                        throw Failure("Keychain identity missing or different from the trusted key.")
                    }
                    result = pin
                }
            } else {
                result = try identity.enroll()
            }
            guard result.count == (message == nil ? 32 : 64) else { throw Failure("Invalid key or signature.") }
            result.copyBytes(to: output, count: result.count)
            return result.count
        } catch {
            fputs("Devlish Keychain: \(error.localizedDescription)\n", stderr)
            return 0
        }
    }
}
