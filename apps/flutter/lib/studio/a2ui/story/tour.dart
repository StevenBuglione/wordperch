import 'package:material_ui/material_ui.dart';

import '../../../domain/story_book.dart';
import '../../../ui/story/look.dart';
import '../../../ui/story/rise.dart';
import '../../../ui/tones.dart';
import 'home.dart';
import 'stage.dart';

class StoryTour extends StatefulWidget {
  const StoryTour({
    required this.data,
    required this.cover,
    required this.tones,
    super.key,
  });
  final StoryData data;
  final StoryCover cover;
  final Tones tones;

  @override
  State<StoryTour> createState() => _StoryTourState();
}

class _StoryTourState extends State<StoryTour> {
  final card = GlobalKey();
  late final home = StoryStage('LivingCard', widget.data, act: _act);
  StoryStage? quiz;
  int number = 1;

  @override
  void dispose() {
    home.dispose();
    super.dispose();
  }

  Rect _from() {
    final box = card.currentContext?.findRenderObject();
    if (box is! RenderBox || !box.attached) return Rect.zero;
    return box.localToGlobal(Offset.zero) & box.size;
  }

  void _open(String kind, [StoryData more = const {}]) {
    final stage = StoryStage(kind, {...widget.data, ...more}, act: _act);
    if (kind == 'Question') quiz = stage;
    final still = MediaQuery.disableAnimationsOf(context);
    Navigator.of(context).push(
      kind == 'Recap'
          ? StoryRise<void>(
              from: _from,
              shade: StoryLook.of(card.currentContext!).card,
              still: still,
              page: (_) => _room(stage.view),
            )
          : MaterialPageRoute<void>(
              fullscreenDialog: true,
              builder: (_) => _room(stage.view),
            ),
    );
  }

  Widget _room(Widget child) => StoryRoom(
    cover: widget.cover,
    tones: widget.tones,
    data: widget.data,
    child: child,
  );

  void _home() => Navigator.of(context).popUntil((route) => route.isFirst);

  void _act(String name, Object? touched) {
    switch (name) {
      case 'onOpen':
        _open('Recap', {'start': touched});
      case 'onPeople':
        _open('People', {if (touched is String) 'focus': touched});
      case 'onQuiz':
        number = 1;
        _open('Question', {'number': 1, 'missed': <Object?>[]});
      case 'onNext':
        if (number < storyRows(widget.data['questions']).length) {
          quiz?.put('number', ++number);
        } else {
          _open('RoundEnd', {'missed': quiz?.read('missed')});
        }
      case 'onClose':
        Navigator.of(context).pop();
      case 'onRead' || 'onRemind':
        _home();
    }
  }

  @override
  Widget build(BuildContext context) => _room(
    StoryHome(
      widget.data,
      widget.cover,
      KeyedSubtree(key: card, child: home.view),
    ),
  );
}
