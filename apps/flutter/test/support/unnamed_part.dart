import 'package:wordperch_playground/reader/reading_session.dart';

void unnamePart(ReadingSession r) => r
  ..contents = []
  ..sections = [
    for (final part in r.sections) {...part, 'title': '', 'chapter': null},
  ]
  ..refresh();
