typedef SpeechVoice = ({String id, String name, String language});
typedef Boundary = void Function(int start, int end);

abstract interface class Speaker {
  Future<List<SpeechVoice>> voices();
  Future<bool> speak(
    String text,
    double rate,
    String? voice,
    Boundary onWord, {
    bool deviceOnly = false,
  });
  void stop();
  void dispose();
}
