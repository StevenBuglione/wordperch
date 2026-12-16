import 'conversation.dart';

extension SpokenStatus on Conversation {
  String get status => switch (phase) {
    TalkPhase.connecting => 'Connecting to $account.',
    TalkPhase.ready when lines.isEmpty =>
      canSpeak
          ? 'Ready. Choose Speak to ask about this passage.'
          : 'Ready. Type a question about this passage.',
    TalkPhase.ready =>
      canSpeak
          ? 'Ready for a follow-up. Choose Speak when you are.'
          : 'Ready for a follow-up. Type it when you are.',
    TalkPhase.listening => 'Listening.',
    TalkPhase.thinking => 'Thinking about this passage.',
    TalkPhase.answering =>
      playing ? 'Answering aloud. Stop interrupts.' : 'Answering.',
    TalkPhase.timedOut =>
      noAnswer
          ? "No answer came back. Ask again when you're ready."
          : 'Nothing was heard. Speak again or type instead.',
    TalkPhase.dropped =>
      'Connection lost. Nothing will play until you reconnect.',
    TalkPhase.paused => 'Paused while WordPerch was in the background.',
    TalkPhase.denied =>
      microphoneDenied
          ? 'Microphone access was denied. You can keep going by typing.'
          : "$account can't hold a voice conversation now.",
    TalkPhase.ended => 'Conversation ended.',
  };
}
