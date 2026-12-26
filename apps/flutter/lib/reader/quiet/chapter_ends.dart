import '../reading_session.dart';

extension ChapterEnds on ReadingSession {
  bool endsChapter(int section) {
    final files = edition.chapters;
    if (section < 0 || section + 1 >= files.length) return false;
    final printed = this.printed;
    if (printed == null) return chapter(files[section]) != null;
    final next = printed.at(section + 1, 0);
    return !printed.runsInto(section + 1) &&
        printed.all.any((one) => one.number != null && one.to == next?.from);
  }

  int? endedBy(int section) {
    final files = edition.chapters, printed = this.printed;
    if (printed == null) return chapter(files[section]);
    final next = printed.at(section + 1, 0)?.from;
    return printed.all.where((one) => one.to == next).firstOrNull?.number;
  }
}
