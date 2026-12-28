import 'speaker.dart';

enum OnlineUse { voice, dictation }

enum OnlineAnswer { yes, no, private }

typedef MayGoOnline = Future<OnlineAnswer> Function();

abstract interface class OnlineSpeaker implements Speaker {
  set mayGoOnline(MayGoOnline asks);
  bool online(String voice);
}

abstract final class OnlineSpeech {
  static Future<bool> Function(OnlineUse use)? asks;
  static final _asking = <OnlineUse, Future<bool>>{};

  static Future<OnlineAnswer> voice({Future<bool> Function()? private}) async {
    if (private != null && await private()) return OnlineAnswer.private;
    return await _allowed(OnlineUse.voice) ? OnlineAnswer.yes : OnlineAnswer.no;
  }

  static Future<bool> dictation() => _allowed(OnlineUse.dictation);

  static Future<bool> _allowed(OnlineUse use) async {
    final question = asks;
    if (question == null) return false;
    try {
      return await (_asking[use] ??= question(use));
    } finally {
      _asking.remove(use)?.ignore();
    }
  }
}
