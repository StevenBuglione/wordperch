import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/note_page.dart';
import '../../kit.dart';
import '../../ui/worded_end.dart';
import '../chapter_name.dart' show chapterSpoken;
import '../i18n/language.dart';
import 'doors.dart';

class BookPlace extends StatefulWidget {
  const BookPlace(this.doors, this.card, {super.key});
  final NotesDoors doors;
  final PageCard card;

  @override
  State<BookPlace> createState() => _BookPlaceState();
}

class _BookPlaceState extends State<BookPlace> {
  static final _known = <String, String>{};
  String? title;

  @override
  void initState() {
    super.initState();
    unawaited(_find());
  }

  Future<void> _find() async {
    final id = widget.card.book;
    if (id == null) return;
    title = _known[id];
    if (title != null) return;
    final book = await widget.doors.book(id);
    if (book == null) return;
    _known[id] = book.title;
    if (mounted) setState(() => title = book.title);
  }

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    if (widget.card.book == null) return const SizedBox.shrink();
    return Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(
          title ?? '',
          maxLines: stacksRows(context) ? null : 2,
          overflow: stacksRows(context) ? null : TextOverflow.ellipsis,
          style: type(
            15,
            weight: FontWeight.w600,
            height: 1.25,
            color: tone.ink,
          ),
        ),
        if (chapterSpoken(
              context.words,
              widget.card.chapter,
              widget.card.chapterTitle,
            )
            case final place?)
          Text(place, style: type(15, height: 1.3, color: tone.coverCaption)),
      ],
    );
  }
}

String pageTitle(ReaderStrings w, PageCard card) {
  final title = card.title.trim();
  if (title.isNotEmpty) return title;
  final first = card.preview.trim();
  return first.isEmpty ? w.pagesUntitled : first;
}

String kindLabel(ReaderStrings w, PageKind kind) => switch (kind) {
  PageKind.idea => w.pagesIdea,
  PageKind.person => w.pagesPerson,
  PageKind.question => w.pagesKindQuestion,
  PageKind.story => w.pagesStory,
  PageKind.book || PageKind.page => w.pagesPage,
};

String sayDay(BuildContext context, int at) {
  final w = context.words;
  final now = DateTime.now();
  final then = DateTime.fromMillisecondsSinceEpoch(at);
  final days = DateTime(
    now.year,
    now.month,
    now.day,
  ).difference(DateTime(then.year, then.month, then.day)).inDays;
  if (days <= 0) return w.pagesToday;
  if (days == 1) return w.pagesYesterday;
  if (days < 7) {
    return MaterialLocalizations.of(
      context,
    ).formatMediumDate(then).split(',').first;
  }
  return MaterialLocalizations.of(context).formatShortMonthDay(then);
}
