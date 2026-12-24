const readingRest = Duration(minutes: 10);

enum ScreenNeed { whileTouched, throughout }

bool screenStaysOn({
  required bool front,
  required bool touchedLately,
  required Iterable<ScreenNeed> needs,
}) =>
    front &&
    needs.any((need) => need == ScreenNeed.throughout || touchedLately);
