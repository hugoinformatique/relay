import MerjaKit
import SwiftUI

extension View {
  /// Le sens de lecture et les nombres de l'app, quand sa langue n'est pas celle de l'iPhone.
  func inTongue() -> some View {
    environment(\.layoutDirection, Tongue.current.isRightToLeft ? .rightToLeft : .leftToRight)
      .environment(\.locale, Tongue.current.locale)
  }
}
