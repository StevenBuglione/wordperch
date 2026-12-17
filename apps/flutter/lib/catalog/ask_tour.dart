import '../app/navigation.dart';
import '../app/destination.dart';
import '../presets.dart';
import '../books.dart';
import '../features/ask/conversations.dart';

/// Seeking rebuilds the requested checkpoint with the same turns as the manual
/// controls. Never simulate a click on behalf of the reader or touch a provider.
void seekAsk(int i, AppNavigation nav) {
  final s = nav.data;
  final chats = nav.messages!;
  // The frozen Chats sample starts with the first conversation pinned.
  chats.current.pinned = true;
  final page = switch (i) {
    4 || 15 => Destination.page,
    7 => Destination.sceneSource,
    29 => Destination.books,
    32 => Destination.scenePair,
    33 || 34 || 37 => Destination.sceneRemote,
    35 || 38 => Destination.sceneVoice,
    36 => Destination.sceneListen,
    46 => Destination.sceneModels,
    47 => Destination.sceneAdd,
    0 || 5 || 16 || 17 || 18 || 31 || 42 || 43 || 44 => Destination.sceneAsk,
    _ => Destination.sceneChat,
  };
  final panel = switch (i) {
    17 || 43 => 'scope',
    27 => 'save',
    33 => 'consent',
    34 => 'preview',
    37 => 'passage',
    38 => 'end',
    44 => 'free',
    48 => 'passages',
    49 => 'retry',
    53 => 'history',
    _ => null,
  };
  nav.reset(Scene.home, target: page, sample: panel);
  void advance(Example kind) {
    chats.advance(kind, s.scope, s.model);
    final t = chats.latest!;
    s.prompt = t.prompt;
    s.answer = t.answer;
    s.scope = t.scope;
  }

  if (i >= 1 && i <= 3) {
    for (final step in Example.values.take(i)) {
      advance(step);
    }
  } else if (i >= 6 && i <= 14 || i >= 39 && i <= 41) {
    advance(Example.why);
    if (i >= 9 && i <= 14 || i >= 40) advance(Example.bond);
    if (i >= 10 && i <= 14) chats.latest!.event = 0;
    if (i >= 11 && i <= 14 || i == 41) advance(Example.time);
    if (i >= 12 && i <= 14) chats.latest!.event = 1;
    if (i == 13) advance(Example.whatIf);
  } else if (i >= 16 && i <= 30) {
    s.scope = i < 18 ? const ReadingScope.free() : const ReadingScope.all();
    if (i >= 19) advance(Example.discover);
    if (i >= 20) chats.latest!.event = 1;
    if (i >= 21) advance(Example.compare);
    if (i >= 22) chats.latest!.event = 1;
    if (i >= 23) advance(Example.quiz);
    if (i >= 24) chats.latest!.choice = i == 24 ? 0 : 1;
    if (i >= 26) advance(Example.guide);
    if (i >= 28) {
      final n = Note(
        'Reading the tide',
        'The tide gives Mara a deadline. The Moon’s pull explains why the water moves.',
        0,
        2,
        passage,
      )..comparison = true;
      s.notes.insert(0, n);
      s.selected = n;
      chats.link(n);
    }
  } else if (i >= 42) {
    s.scope = const ReadingScope.free();
    if (i >= 45) advance(Example.free);
    if (i >= 47) s.model = assistantModels[1].$1;
    if (i >= 49) {
      chats.attach('The River Gate · Ch. 7');
      chats.retrySample = true;
    }
    if (i >= 50) advance(Example.wait);
    if (i >= 51) advance(Example.offline);
    if (i >= 52) advance(Example.result);
  }
}
