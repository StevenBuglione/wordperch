import Foundation
import Vision

let url = URL(fileURLWithPath: CommandLine.arguments.last!)
let request = VNRecognizeTextRequest()
request.recognitionLevel = .accurate
request.recognitionLanguages = ["en-US"]
try VNImageRequestHandler(url: url, options: [:]).perform([request])
let words = (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(separator: " ")
let expected = CommandLine.arguments.dropFirst().dropLast()
let labels = expected.isEmpty ? ["Username", "Password", "sign in"] : Array(expected)
for label in labels where !words.localizedCaseInsensitiveContains(label) {
    print("Missing rendered text: \(label)")
    exit(1)
}
