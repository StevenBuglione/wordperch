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
  late StoryStage quiz = _begin();
  StoryStage? end;
  int number = 1;

  StoryStage _begin() => StoryStage('Question', {
    ...widget.data,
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
    if (number < storyRows(widget.data['questions']).length) {
      return quiz.put('number', ++number);
    }
    setState(
      () => end = StoryStage('RoundEnd', {
        ...widget.data,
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
