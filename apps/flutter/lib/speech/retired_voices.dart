import 'speaker.dart';

const _retired = {
  'com.apple.speech.synthesis.voice.Fred',
  'com.apple.speech.synthesis.voice.Junior',
  'com.apple.speech.synthesis.voice.Kathy',
  'com.apple.speech.synthesis.voice.Ralph',
};

List<SpeechVoice> offeredVoices(
  Iterable<SpeechVoice> installed, {
  required String? chosen,
}) => [
  for (final voice in installed)
    if (voice.id == chosen || !_retired.contains(voice.id)) voice,
];
