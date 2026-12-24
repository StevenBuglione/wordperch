import 'package:material_ui/material_ui.dart';

import '../../../domain/story_book.dart';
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
  static const _minute = ['order', 'voice', 'place', 'explain'];
  late final StoryData round = {
    ...widget.data,
    'questions': [
      for (final row in storyRows(widget.data['questions']))
        if (_minute.contains(row['id'])) row,
    ],
  };
  late StoryStage quiz = _begin();
  StoryStage? end;
  int number = 1;

  StoryStage _begin() => StoryStage('Question', {
    ...round,
    'number': 1,
    'missed': <Object?>[],
  }, act: _act);

  @override
  void dispose() {
    quiz.dispose();
    end?.dispose();
    super.dispose();
  }

  void _act(String name, Object? touched) {
    if (name != 'onNext') return;
    if (number < storyRows(round['questions']).length) {
      return quiz.put('number', ++number);
    }
    setState(
      () => end = StoryStage('RoundEnd', {
        ...round,
        'missed': quiz.read('missed'),
      }, act: _act),
    );
  }

  @override
  Widget build(BuildContext context) => StoryRoom(
    cover: widget.cover,
    tones: widget.tones,
    data: widget.data,
    child: (end ?? quiz).view,
  );
}
