import 'package:flutter/widgets.dart';

import '../../domain/read_share.dart';
import '../../kit.dart';
import '../chapter_reading.dart';
import '../i18n/language.dart';
import '../reading_session.dart';

String chapterClock(ReaderStrings words, ReadingSession r, {double? preview}) {
  final fraction = preview ?? r.chapterShare;
  final percent = readPercent(fraction);
  final remaining = fraction >= 1
      ? Duration.zero
      : r.focusLeft(preview: preview);
  final seconds = (remaining.inMilliseconds + 999) ~/ 1000;
  String digits(int value) => value.toString().padLeft(2, '0');
  final minutes = seconds ~/ 60;
  final time = minutes < 60
      ? '$minutes:${digits(seconds % 60)}'
      : '${minutes ~/ 60}:${digits(minutes % 60)}:${digits(seconds % 60)}';
  return words.clientChapterClock(percent, time);
}

class ChapterClock extends StatelessWidget {
  const ChapterClock(this.label, this.ink, {super.key});
  final String label;
  final Color ink;

  @override
  Widget build(BuildContext context) => FittedBox(
    fit: BoxFit.scaleDown,
    child: Text(
      label,
      maxLines: 1,
      style: type(
        13,
        weight: FontWeight.w500,
        color: ink,
      ).copyWith(fontFeatures: const [FontFeature.tabularFigures()]),
    ),
  );
}
