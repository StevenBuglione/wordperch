import Foundation
import Vision

let url = URL(fileURLWithPath: CommandLine.arguments.last!)
let request = VNRecognizeTextRequest()
request.recognitionLevel = .accurate
request.recognitionLanguages = ["en-US"]
try VNImageRequestHandler(url: url, options: [:]).perform([request])
let words = (request.results ?? []).compactMap { $0.topCandidates(1).first?.string }.joined(separator: " ")
if !words.localizedCaseInsensitiveContains("Kavita") || !words.localizedCaseInsensitiveContains("sign in") {
    print("Expected the rendered Kavita sign-in controls")
    exit(1)
}
