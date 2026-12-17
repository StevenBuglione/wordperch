import 'dictation_host.dart'
    if (dart.library.js_interop) 'dictation_web.dart'
    as platform;

/// One system speech prompt, independent of live provider conversations.
abstract interface class Dictation {
  factory Dictation() => platform.create();
  Future<bool> available();
  Future<String?> listen();
  void cancel();
}
