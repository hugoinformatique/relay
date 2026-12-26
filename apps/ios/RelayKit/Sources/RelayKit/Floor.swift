/// Un seul micro : la conversation qui le prend arrête celle qui le tenait, sur l'iPhone ou dans la voiture.
@MainActor public final class Floor {
  public static let shared = Floor()

  private var holder: (owner: ObjectIdentifier, stop: () -> Void)?

  public init() {}

  public func take(_ owner: AnyObject, stop: @escaping () -> Void) {
    let previous = holder
    holder = (ObjectIdentifier(owner), stop)
    if let previous, previous.owner != ObjectIdentifier(owner) { previous.stop() }
  }

  public func holds(_ owner: AnyObject) -> Bool { holder?.owner == ObjectIdentifier(owner) }

  /// Faux : un autre le tient déjà, ne pas toucher à ce qui lui sert.
  @discardableResult public func leave(_ owner: AnyObject) -> Bool {
    guard holds(owner) else { return false }
    holder = nil
    return true
  }
}
