import ImageIO
import RelayKit
import UIKit
import UniformTypeIdentifiers

/// Une image jointe au prochain message. Elle part vers le serveur dès son arrivée.
struct Picture: Identifiable {
  let id = UUID()
  var thumb: UIImage
  /// Le nom que lui donne le serveur ; absent tant que l'envoi dure.
  var saved: String?

  static let most = 10
}

nonisolated enum PictureFile {
  /// Au-delà, les modèles réduisent l'image eux-mêmes : autant ne pas l'envoyer plus grande.
  private static let edge = 2000
  /// Une capture reste nette en PNG. Plus lourde, c'est une photo : le JPEG suffit.
  private static let heavy = 3 << 20

  struct Ready: Sendable {
    var thumb: UIImage
    var data: Data
  }

  /// L'image est recopiée : ni lieu de prise de vue ni autre renseignement caché ne part avec elle.
  @concurrent static func prepare(_ data: Data) async throws -> Ready {
    guard let source = CGImageSourceCreateWithData(data as CFData, nil), let large = shrink(source, to: edge), let small = shrink(source, to: 256) else { throw Failure("invalid_image") }
    let type = CGImageSourceGetType(source).flatMap { UTType($0 as String) }
    let isPhoto = type == .jpeg || type == .heic || type == .heif
    if !isPhoto, let sharp = encode(large, as: .png), sharp.count <= heavy { return Ready(thumb: UIImage(cgImage: small), data: sharp) }
    guard let light = encode(opaque(large), as: .jpeg) else { throw Failure("invalid_image") }
    return Ready(thumb: UIImage(cgImage: small), data: light)
  }

  @concurrent static func data(of image: UIImage) async throws -> Data {
    guard let data = image.jpegData(compressionQuality: 0.95) else { throw Failure("invalid_image") }
    return data
  }

  private static func shrink(_ source: CGImageSource, to edge: Int) -> CGImage? {
    CGImageSourceCreateThumbnailAtIndex(source, 0, [
      kCGImageSourceCreateThumbnailFromImageAlways: true,
      kCGImageSourceCreateThumbnailWithTransform: true,
      kCGImageSourceThumbnailMaxPixelSize: edge,
    ] as CFDictionary)
  }

  private static func encode(_ image: CGImage, as type: UTType) -> Data? {
    let data = NSMutableData()
    guard let file = CGImageDestinationCreateWithData(data, type.identifier as CFString, 1, nil) else { return nil }
    CGImageDestinationAddImage(file, image, [kCGImageDestinationLossyCompressionQuality: 0.88] as CFDictionary)
    return CGImageDestinationFinalize(file) ? data as Data : nil
  }

  /// Le JPEG n'a pas de transparence : sans fond blanc, un schéma détouré devient noir.
  private static func opaque(_ image: CGImage) -> CGImage {
    guard ![.none, .noneSkipFirst, .noneSkipLast].contains(image.alphaInfo),
      let page = CGContext(data: nil, width: image.width, height: image.height, bitsPerComponent: 8, bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
    else { return image }
    let whole = CGRect(x: 0, y: 0, width: image.width, height: image.height)
    page.setFillColor(gray: 1, alpha: 1)
    page.fill(whole)
    page.draw(image, in: whole)
    return page.makeImage() ?? image
  }
}
