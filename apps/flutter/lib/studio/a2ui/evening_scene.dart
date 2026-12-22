import 'agent.dart';
import 'read_scenes.dart';
import 'scenes.dart';
import 'story_data.dart';
import 'touch_scenes.dart';

Future<void> playEvening(MockAgent agent) async {
  void turn(String stage, String text, String label, String next) {
    agent.update(Scenes.page, [
      part('root', 'Layers', {
        'children': [stage],
        'dock': text.isEmpty ? const <String>[] : ['step'],
      }),
      part('step', 'StepBar', {
        'text': text,
        'label': label,
        'onNext': event(next),
      }),
    ]);
  }

  void put(String path, Object? value) => agent.put(Scenes.page, path, value);

  agent.onAction = (name, context) async {
    switch (name) {
      case 'enter':
        turn('land', 'Thirteen chapters, all in one place.', '', 'land');
        if (!await agent.wait(1500)) return;
        put('/chapter', 2);
        turn(
          'land',
          'This is the night Jonathan stopped feeling like a guest.',
          'Land on Chapter 2',
          'land',
        );
      case 'land':
        turn(
          'page',
          'Read this one slowly. Something is missing.',
          'Lift it off the page',
          'raise',
        );
      case 'raise':
        put('/lifted', true);
        turn('page', 'Watch the mirror.', '', 'raise');
        for (var line = 1; line < 5; line++) {
          if (!await agent.wait(1900)) return;
          put('/line', line);
        }
        if (!await agent.wait(1300)) return;
        turn(
          'page',
          'He’s in the room, but not in the glass. And he’s planning a trip.',
          'Where is he now?',
          'guess',
        );
      case 'guess':
        turn('board', '', '', '');
      case 'settle':
        if (!await agent.wait(4200)) return;
        turn(
          'board',
          'That’s a good place to stop.',
          'Close the book for tonight',
          'close',
        );
      case 'close':
        turn('night', '', '', '');
    }
  };
  agent.open(
    Scenes.page,
    [
      part('root', 'Layers', {
        'children': ['door'],
        'dock': const <String>[],
      }),
      part('door', 'CoverDoor', {
        'cover': draculaCover,
        'title': 'Dracula',
        'detail': 'You’re in Chapter 13. Tap to open it.',
        'onOpen': event('enter'),
      }),
      landPart(quiet: true),
      liftPart(quiet: true),
      part('board', 'Page', {
        'cover': draculaCover,
        'children': ['theory', 'room'],
      }),
      part('room', 'Stack', {'gap': 150, 'children': const <String>[]}),
      theoryPart(),
      part('night', 'NightClose', closingProps),
    ],
    {
      ...pageState,
      'chapter': 0,
      'thread': '',
      'pinned': ['house'],
      'sure': .4,
      'settled': false,
      'kept': -1,
    },
  );
}
