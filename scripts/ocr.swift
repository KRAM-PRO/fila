// macOS helper. Read a single attachment on stdin and return text for human review.
import Foundation
import Vision
import PDFKit
import ImageIO

func read(_ image: CGImage) throws -> String {
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    request.recognitionLanguages = ["es-ES", "en-US"]
    request.usesLanguageCorrection = true
    try VNImageRequestHandler(cgImage: image).perform([request])
    return (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(separator: "\n")
}

alarm(90)
do {
let data = FileHandle.standardInput.readDataToEndOfFile()
guard data.count <= 1_400_000 else { exit(2) }
var text = ""
if data.starts(with: Data("%PDF-".utf8)), let pdf = PDFDocument(data: data), !pdf.isLocked {
    for index in 0..<min(10, pdf.pageCount) {
        guard let page = pdf.page(at: index) else { continue }
        if let layer = page.string, !layer.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            text += layer + "\n"
        } else {
            let image = page.thumbnail(of: CGSize(width: 1600, height: 2100), for: .mediaBox)
            if let cg = image.cgImage(forProposedRect: nil, context: nil, hints: nil) {
                text += try read(cg) + "\n"
            }
        }
        if text.count > 10_000 { break }
    }
} else if let source = CGImageSourceCreateWithData(data as CFData, nil) {
    let options = [kCGImageSourceCreateThumbnailFromImageAlways: true,
                   kCGImageSourceThumbnailMaxPixelSize: 2400,
                   kCGImageSourceCreateThumbnailWithTransform: true] as CFDictionary
    if let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options) {
        text = try read(image)
    }
}
guard !text.isEmpty else { exit(3) }
print(text.prefix(10_000))
} catch { exit(4) }
