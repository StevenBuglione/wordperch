import 'catch_up.dart';
import 'returning.dart';

enum EveningChoice { catchUp, testMe, notes }

class Evening {
  const Evening({
    this.back = CatchUpSize.nothing,
    this.chapterDone = false,
    this.canCatchUp = false,
    this.canTest = false,
    this.hasNotes = false,
  });
  final CatchUpSize back;
  final bool chapterDone, canCatchUp, canTest, hasNotes;

  List<EveningChoice> get choices => [
    if (canCatchUp && back != CatchUpSize.nothing)
      EveningChoice.catchUp
    else if (canTest && chapterDone)
      EveningChoice.testMe,
    if (hasNotes) EveningChoice.notes,
  ];
}

bool atChapterStart(StoppedAt? stopped, {int within = 200}) {
  final chapter = stopped?.chapter;
  return chapter != null && chapter > 1 && stopped!.offset < within;
}

final _middle = RegExp(r'^\p{Ll}', unicode: true);

String linesRead(String words) {
  final lines = words.replaceAll(RegExp(r'\s+'), ' ').trim();
  return _middle.hasMatch(lines) ? '… $lines' : lines;
}
